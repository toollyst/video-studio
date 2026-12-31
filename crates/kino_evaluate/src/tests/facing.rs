//! Which way things look: along a path that turns back, and at each other.

use std::f64::consts::PI;

use kino_document::{Along, Facing, LookAt, Placement, PlacementId, Point, Turn, Value};
use kino_math::{
    FLICKS_PER_SECOND, Quat, Time, atan2, cos, cross, dot, length, sin, subtract, unit,
};

use crate::tests::{BALL, BOX, CAMERA, Dice, World, at, bits};
use crate::way::facing::{Still, on_path, way};
use crate::way::path::Path;
use crate::whereabouts;

const FRONT: [f64; 3] = [0.0, 0.0, 1.0];

/// In degrees, also when it is very small.
fn between(a: [f64; 3], b: [f64; 3]) -> f64 {
    atan2(length(cross(a, b)), dot(a, b)).to_degrees()
}

fn reach(reach: f64) -> Along {
    Along {
        reach,
        ..Along::default()
    }
}

fn through(places: &[[f64; 3]], shape: &str) -> Path {
    let points = places.iter().map(|p| Point {
        p: *p,
        shape: shape.into(),
        ..Point::default()
    });
    Path::through(&points.collect::<Vec<_>>())
}

/// Points around a circle, from its lowest one on, to the left.
fn round(middle: [f64; 3], radius: f64, turns: usize) -> Vec<[f64; 3]> {
    let point = |i: usize| {
        let angle = i as f64 * PI / 8.0;
        let [x, y, z] = middle;
        [x + radius * sin(angle), y, z - radius * cos(angle)]
    };
    (0..=16 * turns).map(point).collect()
}

/// The most that it turns to the side within a millimetre, in degrees, and where.
fn sharpest(path: &Path, along: &Along) -> (f64, f64) {
    let half = along.reach / 2.0;
    let side = |s: f64| {
        let is = way(2, path, s, along, FRONT).unwrap();
        atan2(is[0], is[2]).to_degrees()
    };
    let apart = |a: f64, b: f64| ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs();
    let near = |s: f64| {
        let [x, _, z] = subtract(path.place(s + half), path.place(s - half));
        x.hypot(z) < 0.4 * along.reach
    };
    let (mut most, mut s, mut last) = ((0.0, 0.0), 0.0, side(0.0));
    while s < path.length() {
        // Where the path does not come near to itself, longer steps say as much.
        let mut step = if near(s) || near(s + 0.02) {
            0.001
        } else {
            0.02
        };
        let mut next = side(s + step);
        if apart(next, last) > 2.0 && step > 0.001 {
            (step, next) = (0.001, side(s + 0.001));
        }
        s += step;
        if apart(next, last) > most.0 {
            most = (apart(next, last), s);
        }
        last = next;
    }
    most
}

#[test]
fn around_a_right_angle_it_is_what_one_measures() {
    for along in [0.5, 2.5, 6.0].map(reach) {
        let half = along.reach / 2.0;
        // Straight along x for ten metres and then along z, and straight on at both ends.
        let place = |s: f64| {
            if s < 10.0 {
                [s, 0.0, 0.0]
            } else {
                [10.0, 0.0, s - 10.0]
            }
        };
        let mut world = World::new();
        let ends = [([0.0; 3], Some(0.0)), ([10.0, 0.0, 0.0], None)];
        let points = [ends[0], ends[1], ([10.0, 0.0, 10.0], Some(4.0))];
        world.moves(BOX, &points, Some(along.clone()));
        let motion = world.0.motions.values_mut().next().unwrap();
        let path = motion.takes[0].layers[0].position.as_mut().unwrap();
        path.path.as_mut().unwrap().points[1].shape = "corner".into();
        let mut old = World(world.0.clone());
        old.0.settings.calc = old.0.settings.calc.with("facing", 1);
        for fps in [24, 60] {
            let looks = |frame: i64| {
                let time = Time::from_flicks(frame * FLICKS_PER_SECOND / fps);
                let is = whereabouts(&world.0, world.id(BOX), time).unwrap();
                assert_eq!(whereabouts(&old.0, world.id(BOX), time).unwrap(), is);
                let s = is.p[0] + is.p[2];
                let way = unit(subtract(place(s + half), place(s - half))).unwrap();
                (is.facing, way)
            };
            let mut last = looks(0);
            for frame in 1..=4 * fps {
                let now = looks(frame);
                let (is, expected) = (between(now.0, last.0), between(now.1, last.1));
                assert!((is - expected).abs() < 0.1 && is < 90.0, "{is} {expected}");
                last = now;
            }
        }
    }
}

#[test]
fn where_a_path_comes_back_it_never_turns_at_once() {
    let usual = Along::default();
    let there_and_back = through(&[[0.0; 3], [10.0, 0.0, 0.0], [0.0; 3]], "auto");
    let (most, s) = sharpest(&there_and_back, &usual);
    assert!(most < 2.0, "{most} at {s}");
    // The first formula did.
    let old = |s| way(1, &there_and_back, s, &usual, FRONT).unwrap()[0].round();
    assert_eq!([old(9.999), old(10.001)], [1.0, -1.0]);
    // To the left: past -z on the way from +x to -x.
    let middle = way(2, &there_and_back, 10.0, &usual, FRONT).unwrap();
    assert!(between(middle, [0.0, 0.0, -1.0]) < 0.1, "{middle:?}");

    // A small circle, over and over.
    let circle = through(&round([0.0; 3], 0.5, 3), "auto");
    let (most, s) = sharpest(&circle, &usual);
    assert!(most < 2.0, "{most} at {s}");
    let steps = (circle.length() / 0.01) as i64;
    for s in (250..steps - 250).map(|i| i as f64 * 0.01) {
        let off = between(way(2, &circle, s, &usual, FRONT).unwrap(), circle.way(s));
        assert!(off < 1.0, "{off} at {s}");
    }

    // A loop in the middle of a straight way.
    for around in [0.8, 1.6, 2.1] {
        let radius = around / PI / 2.0;
        let mut points = vec![[-6.0, 0.0, -radius], [-3.0, 0.0, -radius]];
        points.extend(round([0.0; 3], radius, 1));
        points.extend([[3.0, 0.0, -radius], [6.0, 0.0, -radius]]);
        let (most, s) = sharpest(&through(&points, "auto"), &usual);
        assert!(most < 2.0, "{around}: {most} at {s}");
    }

    // Loops all along a line. The path never gets away from itself, so nowhere is it clear for
    // good how often it has turned.
    for ahead in [0.3, 0.36, 0.45] {
        let on = |(i, [x, y, z]): (usize, [f64; 3])| [x + ahead * i as f64 / 16.0, y, z];
        let points = round([0.0; 3], 0.15, 12).into_iter().enumerate().map(on);
        let (most, s) = sharpest(&through(&points.collect::<Vec<_>>(), "auto"), &usual);
        assert!(most < 2.0, "{ahead}: {most} at {s}");
    }

    let mut dice = Dice(37);
    for _ in 0..200 {
        let mut p = [0.0; 3];
        let points = (0..4).map(|_| {
            let [side, up] = [2.0 * PI, PI / 3.0].map(|all| (dice.part() - 0.5) * all);
            let long = 0.5 + 3.0 * dice.part();
            let to = [sin(side) * cos(up), sin(up), cos(side) * cos(up)];
            p = [0, 1, 2].map(|i| p[i] + to[i] * long);
            p
        });
        let points: Vec<_> = points.collect();
        let shape = if dice.below(2) == 0 { "auto" } else { "corner" };
        let (most, s) = sharpest(&through(&points, shape), &usual);
        assert!(most < 2.0, "{most} at {s} of {points:?} {shape}");
    }
}

/// How long it is does not matter: only what lies within the reach is looked at.
#[test]
fn a_long_path_takes_no_longer_than_a_short_one() {
    let usual = Along::default();
    let up = |turns: usize| {
        let points = (0..=turns).map(|i| [0.0, (i % 2) as f64, 0.0]);
        through(&points.collect::<Vec<_>>(), "auto")
    };
    let around = |turns| through(&round([0.0; 3], 0.5, turns), "auto");
    let took = |path: Path| {
        #[expect(clippy::disallowed_methods, reason = "it measures how long that takes")]
        let begin = std::time::Instant::now();
        for i in 0..20 {
            let s = path.length() / 2.0 + f64::from(i) * 0.1;
            way(2, &path, s, &usual, FRONT).unwrap();
        }
        begin.elapsed()
    };
    let paths: [&dyn Fn(usize) -> Path; 2] = [&around, &up];
    for path in paths {
        // The quickest of many, because the computer has other things to do as well.
        let quickest = |turns| (0..12).map(|_| took(path(turns))).min().unwrap();
        let (short, long) = (quickest(8), quickest(800));
        assert!(long < short * 10, "{short:?} {long:?}");
    }
}

#[test]
fn what_only_goes_up_and_down_turns_over() {
    let path = through(&[[0.0; 3], [0.0, 10.0, 0.0], [0.0; 3]], "corner");
    let up = |s| way(2, &path, s, &Along::default(), FRONT).unwrap();
    assert!(up(2.0)[1] > 0.999 && up(18.0)[1] < -0.999);
    assert!(between(up(10.0), FRONT) < 0.1);
    let level = Along {
        tilt: false,
        ..Along::default()
    };
    assert_eq!(way(2, &path, 2.0, &level, FRONT), None);
}

/// There, half of the reach is lost in the rounding.
#[test]
fn endlessly_far_along_it_looks_where_the_first_formula_does() {
    for (far, along, expected) in [
        (3e16, Along::default(), None),
        (1.5e11, reach(1e-5), Some([1.0, 0.0, 0.0])),
    ] {
        let points = [[0.0; 3], [far, 0.0, 0.0], [far, 0.0, far]];
        let path = through(&points, "corner");
        // On the point in the middle.
        let s = through(&points[..2], "corner").length();
        assert_eq!(path.place(s), points[1]);
        for calc in [1, 2] {
            assert_eq!(way(calc, &path, s, &along, FRONT), expected, "{far} {calc}");
        }
    }
}

impl World {
    /// Lets one look at another, whether it moves or not.
    fn look(&mut self, number: usize, at: LookAt) {
        if !self
            .0
            .motions
            .contains_key(&(self.scene(), self.id(number)))
        {
            self.moves(number, &[], None);
        }
        let place = (self.scene(), self.id(number));
        let layer = &mut self.0.motions.get_mut(&place).unwrap().takes[0].layers[0];
        layer.facing = Some(Facing {
            at: Some(at),
            along: Some(Along::default()),
            ..Facing::default()
        });
    }
}

fn target(placement: PlacementId) -> LookAt {
    let mut at = LookAt::default();
    at.target.placement = Some(placement);
    at
}

/// Two that go their own ways, and a camera that stands.
fn three(seed: u64) -> World {
    let (mut world, mut dice) = (World::new(), Dice(seed));
    for number in [BOX, BALL] {
        let times = [Some(0.5), None, Some(3.0), Some(6.0)];
        let points = times.map(|t| (dice.place(8.0), t));
        world.moves(number, &points, None);
    }
    world.0.motions.remove(&(world.scene(), world.id(CAMERA)));
    world
}

#[test]
fn it_looks_at_what_it_should() {
    let mut world = three(1);
    let (box_, ball) = (world.id(BOX), world.id(BALL));
    world.look(BOX, target(ball));
    world.look(CAMERA, target(box_));
    let mut dice = Dice(2);
    for _ in 0..1000 {
        let t = dice.part() * 7.0;
        let [box_, ball, camera] = [BOX, BALL, CAMERA].map(|number| world.ask(number, t));
        for (from, to) in [(box_, ball), (camera, box_)] {
            let off = between(from.facing, subtract(to.p, from.p));
            assert!(off < 0.01, "{off} at {t}");
        }
    }
    // Its top stays up.
    let camera = world.at(Some(CAMERA), at(2.0)).moment.camera;
    assert!(camera.axes().unwrap()[0][1].abs() < 1e-6);
}

#[test]
fn those_that_look_at_each_other_are_the_same_in_any_order() {
    for around in [vec![BOX, BALL], vec![BOX, BALL, CAMERA]] {
        let mut world = three(3);
        for (i, number) in around.iter().enumerate() {
            let next = world.id(around[(i + 1) % around.len()]);
            world.look(*number, target(next));
        }
        let ask = |i: i64| bits(&world.at(Some(CAMERA), at(i as f64 / 150.0)));
        let played: Vec<_> = (0..1000).map(ask).collect();
        for i in (0..1000).rev().chain((0..1000).map(|i| i * 377 % 1000)) {
            assert!(ask(i) == played[i as usize], "{i}");
        }
        assert_eq!(world.at(None, at(1.0)).left_out, []);
        world.0.check();
        assert_eq!(world.0.broken().iter().count(), 0);
    }
}

#[test]
fn who_stands_still_does_not_turn() {
    for looks in 0..3 {
        let mut world = three(4);
        for number in [BOX, BALL] {
            let place = (world.scene(), world.id(number));
            let layer = &mut world.0.motions.get_mut(&place).unwrap().takes[0].layers[0];
            layer.facing.as_mut().unwrap().along = (looks == 1).then(Along::default);
            let path = layer.position.as_mut().unwrap().path.as_mut().unwrap();
            path.points[2].stay = at(2.0);
        }
        if looks == 2 {
            world.look(BOX, target(world.id(BALL)));
        }
        let all = (0..=48).map(|i| world.ask(BOX, 3.0 + f64::from(i) / 24.0));
        let all: Vec<_> = all.map(|is| is.facing.map(f64::to_bits)).collect();
        assert!(all.iter().all(|is| *is == all[0]), "{looks}");
        // Later it does, unless nothing tells it to.
        let later = world.ask(BOX, 5.5).facing.map(f64::to_bits);
        assert_eq!(later == all[0], looks == 0);
    }
}

#[test]
fn what_cannot_be_looked_at_says_so() {
    type Change<'a> = &'a dyn Fn(&mut World) -> LookAt;
    let place = |p| {
        let mut at = target(PlacementId::parse("pl_00000000000000000000000001").unwrap());
        at.target.p = p;
        at
    };
    let aside = |world: &mut World| -> LookAt {
        let id = world.id(BALL);
        world.0.placements.get_mut(&id).unwrap().0 = Default::default();
        target(id)
    };
    let cases: [(Change, Option<[f64; 3]>, &str); 8] = [
        (&|_| place(None), None, "what it looks at is gone"),
        (
            &|_| place(Some([9.0; 3])),
            Some([9.0; 3]),
            "what it looks at is gone",
        ),
        (&aside, None, "is gone"),
        (&|world| target(world.id(BOX)), None, "itself"),
        (&|_| LookAt::default(), None, "cannot be found"),
        (
            &|world| {
                world.placement(BALL).parent = Some(Default::default());
                target(world.id(BALL))
            },
            None,
            "goes along",
        ),
        (
            &|world| {
                let p = Value::Fixed(world.ask(BOX, 1.0).p);
                world.0.motions.remove(&(world.scene(), world.id(BALL)));
                world.placement(BALL).at.p = p;
                target(world.id(BALL))
            },
            None,
            "",
        ),
        (
            &|world| {
                world.0.motions.remove(&(world.scene(), world.id(BALL)));
                world.placement(BALL).at.p = Value::Fixed([1.0, 2.0, 3.0]);
                let mut at = target(world.id(BALL));
                at.target.part = Some("head".into());
                at
            },
            Some([1.0, 2.0, 3.0]),
            "not at the part",
        ),
    ];
    for (change, to, why) in cases {
        let mut world = three(5);
        let still = Quat::about([1.0, 2.0, 0.0], 0.7).unwrap().0;
        world.placement(BOX).at.q = Value::Fixed(Turn::Quat(still));
        let looks = change(&mut world);
        world.look(BOX, looks);
        let (id, is) = (world.id(BOX), world.ask(BOX, 1.0));
        // It is still in the picture, and turned as it stands when there is nowhere to look.
        let all = world.at(None, at(1.0));
        assert!(all.moment.all().any(|thing| thing.number as usize == BOX));
        let said: Vec<_> = all
            .left_out
            .iter()
            .filter(|(left, _)| *left == id)
            .collect();
        assert_eq!(said.len(), usize::from(!why.is_empty()), "{said:?}");
        assert!(said.iter().all(|(_, say)| say.contains(why)), "{said:?}");
        let Placement { at: stands, .. } = &world.0.placements[&id].1;
        let Value::Fixed(Turn::Quat(q)) = stands.q else {
            panic!()
        };
        match to {
            Some(to) => assert!(between(is.facing, subtract(to, is.p)) < 0.01, "{why}"),
            None => assert!(between(is.facing, Quat(q).turn(FRONT)) < 1e-6, "{why}"),
        }
    }
}

/// Three angles in degrees, like the page has them: it turns first around z, then x, then y.
fn angles(x: f64, y: f64, z: f64) -> Quat {
    let one = |axis, angle: f64| Quat::about(axis, angle.to_radians()).unwrap();
    one([0.0, 1.0, 0.0], y) * one([1.0, 0.0, 0.0], x) * one(FRONT, z)
}

/// How far two are turned from each other, in degrees.
fn apart(a: Quat, b: Quat) -> f64 {
    let [x, y, z, w] = (a * b.back()).0;
    (2.0 * atan2(length([x, y, z]), w.abs())).to_degrees()
}

/// On its way through these places, ten metres after the first one.
fn after(calc: i64, places: &[[f64; 3]], along: &Along, front: [f64; 3], q: Quat) -> Quat {
    let path = through(places, "auto");
    let (aside, bend) = (None, None);
    let still = Still { q, aside, bend };
    let is = on_path(calc, &path, 10.0, along, front, still).unwrap();
    assert!(is.as_flattened().iter().all(|x| x.is_finite()));
    Quat::from_axes(is).unwrap()
}

const BACK: [f64; 3] = [0.0, 0.0, -1.0];
const EAST: [[f64; 3]; 2] = [[0.0; 3], [20.0, 0.0, 0.0]];

#[test]
fn it_leans_on_its_way_as_it_stands() {
    let (usual, leans) = (Along::default(), angles(30.0, 77.0, 20.0));
    let backwards = Along {
        backwards: true,
        ..Along::default()
    };
    let uphill = [[0.0; 3], [20.0 * cos(PI / 6.0), 10.0, 0.0]];
    for (places, along, expected) in [
        (EAST, &usual, angles(30.0, 90.0, 20.0)),
        (EAST, &backwards, angles(30.0, -90.0, 20.0)),
        // Its front goes up by 30 degrees, and it leans on top of that.
        (
            uphill,
            &usual,
            angles(-30.0, 90.0, 0.0) * angles(30.0, 0.0, 20.0),
        ),
        // Straight up, how it stands says where its right is, and it leans only once.
        (
            [[0.0; 3], [0.0, 20.0, 0.0]],
            &usual,
            angles(-90.0, 77.0, 0.0) * angles(30.0, 0.0, 20.0),
        ),
    ] {
        let is = after(3, &places, along, FRONT, leans);
        assert!(apart(is, expected) < 1e-9, "{is:?} {expected:?}");
        // Where it goes anyway, it is turned as it stands. A camera looks the other way.
        let same = after(3, &places, along, FRONT, expected);
        if places == EAST {
            assert!(apart(same, expected) < 1e-9);
            let camera = angles(0.0, 180.0, 0.0) * expected;
            let is = after(3, &places, along, BACK, camera);
            assert!(apart(is, camera) < 1e-9, "{is:?} {camera:?}");
        }
    }

    // And so does a camera in a scene.
    let mut world = World::new();
    let q = angles(-10.0, -90.0, 15.0);
    world.placement(CAMERA).at.q = Value::Fixed(Turn::Quat(q.0));
    let mut seen = [None, Some(Along::default())].map(|along| {
        world.moves(
            CAMERA,
            &[([0.0; 3], Some(0.0)), ([20.0, 0.0, 0.0], Some(4.0))],
            along,
        );
        Quat(world.at(Some(CAMERA), at(2.0)).camera.unwrap().q)
    });
    assert!(apart(seen[0], q) < 1e-9 && apart(seen[1], q) < 1e-9);
    // The formulas before show nothing of it.
    for calc in [1, 2] {
        world.0.settings.calc = world.0.settings.calc.with("facing", calc);
        seen[1] = Quat(world.at(Some(CAMERA), at(2.0)).camera.unwrap().q);
        assert!(apart(seen[1], angles(0.0, -90.0, 0.0)) < 1e-9, "{calc}");
    }
}

#[test]
fn what_does_not_lean_is_the_same_to_the_last_bit() {
    let there_and_back = [[0.0, 1.0, 0.0], [6.0, 1.0, 1.0], [0.0, 1.0, 0.0]];
    let up = [[0.0; 3], [0.0, 5.0, 0.0], [0.0; 3]];
    let along = |tilt| Along {
        tilt,
        ..Along::default()
    };
    for (places, side) in [there_and_back, up]
        .iter()
        .flat_map(|places| [0.0, 77.0, 180.0, -135.0].map(|side| (places, side)))
    {
        let seen = [2, 3].map(|calc| {
            let mut world = World::new();
            world.0.settings.calc = world.0.settings.calc.with("facing", calc);
            for number in [BOX, CAMERA] {
                let points = [0, 1, 2].map(|i| (places[i], Some(2.0 * i as f64)));
                world.moves(number, &points, Some(along(number == BOX)));
                let Quat([_, y, _, w]) = angles(0.0, side, 0.0);
                world.placement(number).at.q = Value::Fixed(Turn::Quat([0.0, y, -0.0, w]));
            }
            let frames = (-24..=120).map(|n| f64::from(n) / 24.0);
            let all = frames.map(|t| {
                let facing = world.ask(BOX, t).facing.map(f64::to_bits);
                (facing, bits(&world.at(Some(CAMERA), at(t))))
            });
            all.collect::<Vec<_>>()
        });
        assert!(seen[0] == seen[1], "{places:?} {side}");
    }
}

#[test]
fn it_never_turns_around_while_it_is_leaned_more_and_more() {
    for y in [0.0, 60.0] {
        for lean in [
            |angle, y| angles(angle, y, 0.0),
            |angle, y| angles(0.0, y, angle),
        ] {
            let is = |i: i32| after(3, &EAST, &reach(2.0), FRONT, lean(f64::from(i), y));
            for i in 0..180 {
                let off = apart(is(i + 1), is(i));
                assert!((off - 1.0).abs() < 1e-6, "{off} at {i} from {y}");
            }
        }
    }
}
