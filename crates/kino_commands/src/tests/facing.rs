//! Choosing which way something looks, turning it without its path, and what happens when
//! nothing is left to look at.

use kino_document::{LayerId, PlacementId, Take, TakeId, Turn, Value};
use kino_evaluate::{Whereabouts, evaluate_scene, whereabouts};
use kino_math::{Quat, Time, add, atan2, cross, dot, length, subtract, unit};

use crate::tests::World;
use crate::tests::path::{Moving, SECOND, Three, every_second, part};
use crate::tests::random::Dice;
use crate::work::tidy;
use crate::{Code, looking_at};

/// Half of a right angle to the left, and a right angle.
const SOME: &str = "[0,0.3826834323650898,0,0.9238795325112867]";
const RIGHT: &str = "[0,0.7071067811865476,0,0.7071067811865476]";
const NEW: &str =
    r#""take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001""#;

impl World {
    pub fn called(&self, name: &str) -> PlacementId {
        let mut all = self.project.placements.iter();
        let found = all.find(|(_, (_, one))| self.project.entities[&one.entity].name == name);
        *found.unwrap().0
    }

    fn is(&self, id: PlacementId, t: i64) -> Whereabouts {
        whereabouts(&self.project, id, Time::from_flicks(t)).unwrap()
    }

    fn does(&mut self, id: PlacementId, name: &str, args: &str) -> Result<(), Code> {
        let args = format!(r#"{{"placement":"{id}"{args}}}"#);
        let did = self.run(name, &args);
        did.map(|_| ()).map_err(|refusal| refusal.code)
    }

    fn looks(&mut self, id: PlacementId, args: &str) -> Result<(), Code> {
        self.does(id, "motion.setFacing", &format!(",{NEW},{args}"))
    }
}

#[test]
fn it_goes_along_its_path_as_it_was_turned() {
    let Moving { mut world, id } = Moving::new();
    world
        .does(id, "placement.rotate", &format!(r#","q":{SOME}"#))
        .unwrap();
    let times = (-24..200).map(|n| n * SECOND / 24);
    let before: Vec<_> = times.clone().map(|t| world.is(id, t)).collect();
    world.looks(id, r#""kind":"stand""#).unwrap();
    let still = world.is(id, -SECOND).facing.map(f64::to_bits);
    for (was, t) in before.iter().zip(times) {
        let is = world.is(id, t);
        assert_eq!((is.p, is.speed), (was.p, was.speed));
        assert_eq!(is.facing.map(f64::to_bits), still);
    }
    assert!(length(subtract(before[60].facing, world.is(id, 0).facing)) > 0.1);
    // And back again, with what was said about it, and only that.
    world.looks(id, r#""kind":"along","reach":4"#).unwrap();
    world
        .looks(id, r#""kind":"along","backwards":true"#)
        .unwrap();
    let motion = world.project.motions.values().next().unwrap();
    let along = motion.takes[0].layers[0].facing.clone().unwrap().along;
    let along = along.unwrap();
    assert_eq!(
        (along.reach, along.backwards, along.tilt),
        (4.0, true, true)
    );
}

#[test]
fn only_the_thing_is_turned_or_its_path_too() {
    let mut moving = Moving::new();
    let (id, points) = (moving.id, moving.points());
    moving.world.looks(id, r#""kind":"stand""#).unwrap();
    let (before, was) = (moving.p(SECOND), moving.world.is(id, SECOND).facing);
    let turn = |more: &str| format!(r#","q":{RIGHT}{more}"#);
    moving
        .world
        .does(id, "placement.rotate", &turn(r#","alone":true"#))
        .unwrap();
    assert_eq!(
        (moving.points(), moving.p(SECOND)),
        (points.clone(), before)
    );
    let is = moving.world.is(id, SECOND).facing;
    assert!(
        length(subtract(is, [was[2], was[1], -was[0]])) < 1e-9,
        "{is:?}"
    );
    moving.world.run("history.undo", "{}").unwrap();

    // Without it, or when it says no, the path comes along.
    let [one, other] = ["", r#","alone":false"#].map(|more| {
        moving
            .world
            .does(id, "placement.rotate", &turn(more))
            .unwrap();
        let files = moving.world.project.to_files();
        assert!(moving.points() != points);
        moving.world.run("history.undo", "{}").unwrap();
        files
    });
    assert!(one == other);
}

#[test]
fn what_looks_at_nothing_any_more_looks_where_that_was() {
    let Moving { mut world, id } = Moving::new();
    let (ball, camera) = (world.called("Ball"), world.called("Camera A"));
    world
        .looks(ball, &format!(r#""kind":"at","target":"{id}""#))
        .unwrap();
    world
        .looks(
            camera,
            &format!(r#""kind":"at","target":"{id}","part":"door""#),
        )
        .unwrap();
    assert_eq!(looking_at(&world.project, &[id]), [ball, camera]);
    let last = world.is(ball, 100 * SECOND);
    let before = world.project.to_files();
    world.does(id, "placement.delete", "").unwrap();
    for t in [0, SECOND, 100 * SECOND] {
        let is = world.is(ball, t);
        assert!(
            length(subtract(is.facing, last.facing)) < 1e-9,
            "{is:?} {last:?}"
        );
    }
    world.project.check();
    assert_eq!(world.project.broken().iter().count(), 0);
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == before);

    // Nobody turns what is pinned by taking something else away.
    let pinned =
        |world: &mut World, is| world.project.placements.get_mut(&ball).unwrap().1.pinned = is;
    pinned(&mut world, true);
    let before = world.project.to_files();
    assert_eq!(world.does(id, "placement.delete", ""), Err(Code::Pinned));
    assert!(world.project.to_files() == before);
    // One that is where its position cannot be said still goes away.
    pinned(&mut world, false);
    world.project.motions.retain(|(_, of), _| *of != id);
    world.project.placements.get_mut(&id).unwrap().1.at.p = Value::Keys(Default::default());
    world.does(id, "placement.delete", "").unwrap();
}

#[test]
fn without_a_path_it_can_look_and_get_a_path_later() {
    let Moving { mut world, id } = Moving::new();
    let ball = world.called("Ball");
    let begin = world.project.to_files();
    assert_eq!(world.looks(ball, r#""kind":"stand""#), Ok(()));
    assert!(world.project.to_files() == begin);

    let at = format!(r#""kind":"at","target":"{id}""#);
    world.looks(ball, &at).unwrap();
    let toward = |world: &World, t: i64| {
        let (own, other) = (world.is(ball, t), world.is(id, t));
        let way = unit(subtract(other.p, own.p)).unwrap();
        assert!(length(subtract(own.facing, way)) < 1e-9);
        own.facing
    };
    assert_ne!(toward(&world, 0), toward(&world, 2 * SECOND));
    let point = format!(
        r#","t":{},"p":[5,5,5],"point":"pt_00000000000000000000000001","start":"pt_00000000000000000000000002""#,
        2 * SECOND
    );
    world.does(ball, "motion.setPointAt", &point).unwrap();
    assert_eq!(world.is(ball, 2 * SECOND).p, [5.0; 3]);
    toward(&world, SECOND);
    // With a path it stays there when it looks at nothing. Without one nothing is left of it.
    world.looks(ball, r#""kind":"stand""#).unwrap();
    assert_eq!(world.project.motions.len(), 2);
    for _ in 0..2 {
        world.run("history.undo", "{}").unwrap();
    }
    world.looks(ball, r#""kind":"stand""#).unwrap();
    assert!(world.project.to_files() == begin);
}

#[test]
fn what_does_not_fit_is_refused() {
    let Moving { mut world, id } = Moving::new();
    let (ball, none) = (world.called("Ball"), "pl_0000000000000000000000000z");
    world.run("scene.create", r#"{"id":"sc_00000000000000000000000001","name":"B","newLocation":"lo_00000000000000000000000001"}"#).unwrap();
    let entity = world.project.placements[&ball].1.entity;
    let aside = "pl_00000000000000000000000002";
    let drop = format!(
        r#"{{"id":"{aside}","scene":"sc_00000000000000000000000001","entity":"{entity}"}}"#
    );
    world.run("placement.drop", &drop).unwrap();
    let before = world.project.to_files();
    for (args, code) in [
        (r#""kind":"sideways""#.to_string(), Code::BadValue),
        (r#""kind":"at""#.into(), Code::BadValue),
        (r#""kind":"stand","reach":1"#.into(), Code::BadValue),
        (r#""kind":"at","tilt":true"#.into(), Code::BadValue),
        (
            format!(r#""kind":"along","target":"{ball}""#),
            Code::BadValue,
        ),
        (format!(r#""kind":"at","target":"{id}""#), Code::BadValue),
        (format!(r#""kind":"at","target":"{aside}""#), Code::BadValue),
        (format!(r#""kind":"at","target":"{none}""#), Code::UnknownId),
        (r#""kind":"along","reach":-1"#.into(), Code::OutOfRange),
        // No number at all, so it does not come that far.
        (r#""kind":"along","reach":1e999"#.into(), Code::BadValue),
    ] {
        assert_eq!(world.looks(id, &args), Err(code), "{args}");
    }
    let missing = PlacementId::parse(none).unwrap();
    assert_eq!(
        world.looks(missing, r#""kind":"stand""#),
        Err(Code::UnknownId)
    );
    let no_ids = world.does(ball, "motion.setFacing", r#","kind":"along""#);
    assert_eq!(no_ids, Err(Code::BadValue));
    assert!(world.project.to_files() == before);
}

#[test]
fn looking_and_turning_are_taken_back() {
    let Moving { mut world, .. } = Moving::new();
    let ids: Vec<_> = world.project.placements.keys().copied().collect();
    let (begin, mut dice, mut done) = (world.project.to_files(), Dice(37), 0);
    for _ in 0..1000 {
        let [id, target] = [0; 2].map(|_| dice.pick(&ids).unwrap());
        let some = part(&mut dice) - 0.5;
        let did = match dice.below(5) {
            0 => world.looks(id, r#""kind":"stand""#),
            1 => world.looks(
                id,
                &format!(r#""kind":"along","reach":{}"#, some.abs() * 9.0),
            ),
            2 => world.looks(id, &format!(r#""kind":"at","target":"{target}""#)),
            _ => {
                let args = format!(r#","q":[0.1,{some},0.2,0.9],"alone":{}"#, some > 0.0);
                world.does(id, "placement.rotate", &args)
            }
        };
        done += usize::from(did.is_ok());
    }
    let (steps, end) = (world.steps().0, world.project.to_files());
    assert!(done > 800 && steps > 300 && end != begin);
    for (name, files) in [("history.undo", begin), ("history.redo", end)] {
        for _ in 0..steps {
            world.run(name, "{}").unwrap();
        }
        assert!(world.project.to_files() == files, "{name}");
    }
}

#[test]
fn that_it_looks_somewhere_can_be_taken_back_after_it_was_moved() {
    let Moving { mut world, id } = Moving::new();
    let (ball, camera) = (world.called("Ball"), world.called("Camera A"));
    let begin = world.project.to_files();
    let look = |of| {
        let args = format!(r#""placement":"{of}",{NEW},"kind":"at","target":"{id}""#);
        format!(r#"{{"name":"motion.setFacing","args":{{{args}}}}}"#)
    };
    let both = format!(
        r#"{{"name":"Look","commands":[{},{}]}}"#,
        look(ball),
        look(camera)
    );
    world.run("batch", &both).unwrap();
    world
        .does(ball, "placement.move", r#","p":[1,2,3]"#)
        .unwrap();
    let undo = format!(r#"{{"records":["{camera}"]}}"#);
    world.run("history.undoThis", &undo).unwrap();
    assert_eq!(world.project.motions.len(), 1);
    assert_eq!(world.is(ball, 0).p, [1.0, 2.0, 3.0]);
    // Only where it stands is different from the beginning.
    let undo = format!(r#"{{"records":["{ball}"]}}"#);
    world.run("history.undoThis", &undo).unwrap();
    assert!(world.project.to_files() == begin);
}

/// Around x, y and z.
const AXES: [Three; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Three angles in degrees, like the page has them: it turns first around z, then x, then y.
fn turned(angles: Three) -> Quat {
    let one = |i: usize| Quat::about(AXES[i], angles[i].to_radians()).unwrap();
    one(1) * one(0) * one(2)
}

/// The three angles that the page reads from it.
fn angles_of(q: Quat) -> Three {
    let [x, y, z] = q.to_axes().unwrap();
    let up = atan2(-z[1], z[0].hypot(z[2])).to_degrees();
    if up.abs() > 89.999 {
        return [up, atan2(-x[2], x[0]).to_degrees(), 0.0];
    }
    [
        up,
        atan2(z[0], z[2]).to_degrees(),
        atan2(x[1], y[1]).to_degrees(),
    ]
}

/// The file with the paths.
fn paths(world: &World) -> Vec<u8> {
    let mut files = world.project.to_files().into_iter();
    files.find(|(path, _)| path.contains("/motion/")).unwrap().1
}

impl Moving {
    /// Its path bends, and is half a metre up all along.
    fn level() -> Self {
        let mut moving = Self::new();
        let places =
            [[-8, 0], [-3, 4], [2, -1], [9, 3]].map(|[x, z]| [f64::from(x), 0.5, f64::from(z)]);
        let mut points = every_second(&places);
        points[2].shape = "free".into();
        (points[2].r#in, points[2].out) = (Some([-1.0, 0.0, -2.0]), Some([2.0, 0.0, 1.0]));
        moving.put(&points);
        moving
    }

    fn turn(&mut self, q: Quat, more: &str) {
        let args = format!(r#","q":{:?}{more}"#, q.0);
        self.world.does(self.id, "placement.rotate", &args).unwrap();
    }

    fn q(&self) -> Quat {
        let at = &self.world.project.placements[&self.id].1.at;
        Quat(at.q.fixed().unwrap().q())
    }

    /// Everything about it in every frame, from before its path to after it.
    fn seen(&self) -> Vec<(Whereabouts, String)> {
        let one = |n| {
            let (t, scene) = (n * SECOND / 24, self.world.project.placements[&self.id].0);
            let all = evaluate_scene(&self.world.project, scene, None, Time::from_flicks(t));
            (self.world.is(self.id, t), format!("{:?}", all.moment))
        };
        (-24..=96).map(one).collect()
    }
}

#[test]
fn leaning_it_leaves_its_path_where_it_is() {
    let mut moving = Moving::level();
    // A metre above its middle, so where it is drawn says exactly where its top is.
    let entity = moving.world.project.placements[&moving.id].1.entity;
    let entity = moving.world.project.entities.get_mut(&entity).unwrap();
    entity.pivot = [0.0, -1.0, 0.0];
    let (path, begin) = (paths(&moving.world), moving.world.project.to_files());
    for (angles, leans) in [
        ([30.0, 0.0, 0.0], 30.0),
        ([-30.0, 0.0, 0.0], 30.0),
        ([0.0; 3], 0.0),
        ([0.0, 0.0, 30.0], 30.0),
        ([0.0, 0.0, -30.0], 30.0),
    ] {
        moving.turn(turned(angles), "");
        assert!(paths(&moving.world) == path, "{angles:?}");
        let scene = moving.world.project.placements[&moving.id].0;
        for n in 0..=72 {
            let t = Time::from_flicks(n * SECOND / 24);
            let is = whereabouts(&moving.world.project, moving.id, t).unwrap();
            assert!((is.p[1] - 0.5).abs() < 1e-9, "{is:?}");
            let all = evaluate_scene(&moving.world.project, scene, None, t);
            let number = all.numbers.iter().position(|id| *id == moving.id).unwrap();
            let mut things = all.moment.all();
            let drawn = things
                .find(|thing| thing.number as usize == number)
                .unwrap();
            let [x, up, z] = subtract(drawn.place.at, is.p);
            let off = atan2(x.hypot(z), up).to_degrees() - leans;
            assert!(off.abs() < 1e-6, "{off} {angles:?}");
        }
    }
    // All of it can be taken back.
    let end = moving.world.project.to_files();
    for (name, files) in [("history.undo", begin), ("history.redo", end)] {
        for _ in 0..5 {
            moving.world.run(name, "{}").unwrap();
        }
        assert!(moving.world.project.to_files() == files, "{name}");
    }
}

/// One angle after the other, as the page does it: the others are what it reads.
#[test]
fn no_way_of_leaning_turns_the_path() {
    let steps: [&[(usize, f64)]; 11] = [
        &[(0, 30.0), (2, 30.0), (0, -30.0), (2, 0.0), (0, 0.0)],
        &[(0, 100.0), (0, 30.0), (0, 0.0), (2, 170.0), (2, 0.0)],
        &[(0, 180.0), (0, 150.0), (0, 0.0)],
        &[(2, 180.0), (2, 150.0), (2, 0.0)],
        &[(0, 90.0), (0, 180.0), (0, -90.0), (0, 0.0)],
        // Straight up or down, around z is the same as around y, and the page reads all as y.
        &[(2, 20.0), (0, 90.0), (0, 0.0)],
        &[(2, 90.0), (0, 90.0), (0, 0.0)],
        &[(0, 40.0), (2, -20.0), (0, -90.0), (0, 90.0), (0, 80.0)],
        &[(2, 180.0), (0, 90.0), (0, 30.0), (0, 0.0)],
        // And so close to it that nobody sees the difference.
        &[(2, 20.0), (0, 89.9995), (0, -89.0), (0, 0.0)],
        &[(2, 20.0), (0, 89.999), (0, 0.0), (0, -90.001), (0, 45.0)],
    ];
    for side in [0.0, 40.0, 100.0, 130.0, -130.0] {
        for steps in steps {
            let mut moving = Moving::level();
            moving.turn(turned([0.0, side, 0.0]), "");
            let points = moving.points();
            for (axis, angle) in steps {
                let mut angles = angles_of(moving.q());
                angles[*axis] = *angle;
                moving.turn(turned(angles), "");
                assert!(moving.points() == points, "{side} {steps:?} {angle}");
            }
        }
    }
}

/// All three angles at once. Only what is around y turns the path.
#[test]
fn leaning_it_and_turning_it_at_once_turns_the_path_to_the_side() {
    for (from, to) in [
        ([0.0, 0.0, 0.0], [90.0, 50.0, 0.0]),
        ([0.0, 10.0, 20.0], [90.0, 60.0, 20.0]),
        ([90.0, -30.0, 20.0], [15.0, 20.0, 20.0]),
        ([0.0, 0.0, 180.0], [90.0, 130.0, 180.0]),
        ([90.0, 0.0, 0.0], [-90.0, 50.0, 0.0]),
        ([90.0, 0.0, 0.0], [90.0, -130.0, 0.0]),
        ([0.0, 0.0, 0.0], [30.0, 50.0, 20.0]),
    ] {
        let [is, expected] = [(from, to), ([0.0; 3], [0.0, to[1] - from[1], 0.0])].map(|(a, b)| {
            let mut moving = Moving::level();
            moving.turn(turned(a), r#","alone":true"#);
            moving.turn(turned(b), "");
            moving.points()
        });
        for (is, expected) in is.iter().zip(&expected) {
            let off = length(subtract(is.p, expected.p));
            assert!(off < 1e-5, "{off} {from:?} {to:?}");
        }
    }
}

#[test]
fn what_does_not_lean_turns_its_path_as_it_always_did() {
    let mut moving = Moving::level();
    let middle = *moving.world.project.placements[&moving.id]
        .1
        .at
        .p
        .fixed()
        .unwrap();
    for angle in [30.0, 90.0, -170.0] {
        let new = turned([0.0, angle, 0.0]);
        let turn = new * moving.q().back();
        let to = |p| add(middle, turn.turn(subtract(p, middle)));
        let mut expected = moving.points();
        for point in &mut expected {
            let p = point.p;
            let handle = |handle| tidy(subtract(to(add(p, handle)), to(p)));
            (point.r#in, point.out) = (point.r#in.map(handle), point.out.map(handle));
            point.p = tidy(to(p));
        }
        moving.turn(new, "");
        assert_eq!(format!("{:?}", moving.points()), format!("{expected:?}"));
    }
}

#[test]
fn leaning_first_or_giving_it_a_path_first_is_the_same() {
    let [one, other] = [true, false].map(|leans_first| {
        let mut moving = Moving::new();
        moving.id = moving.world.called("Ball");
        let lean = |moving: &mut Moving| {
            moving.turn(turned([30.0, 0.0, 0.0]), "");
            moving.turn(turned([30.0, 0.0, 20.0]), "");
        };
        if leans_first {
            lean(&mut moving);
        }
        for (t, p) in [(1, "[4,1,3]"), (3, "[-5,1,2]")] {
            let point = format!(
                r#","t":{},"p":{p},{NEW},"point":"pt_0000000000000000000000000{t}","start":"pt_00000000000000000000000009""#,
                t * SECOND
            );
            moving.world.does(moving.id, "motion.setPointAt", &point).unwrap();
        }
        if !leans_first {
            lean(&mut moving);
        }
        (moving.world.project.to_files(), moving.seen())
    });
    assert!(one.0 == other.0);
    assert_eq!(one.1, other.1);
}

#[test]
fn leaning_leaves_alone_what_it_should() {
    let lean = turned([30.0, 0.0, 0.0]);
    let mut moving = Moving::level();
    let path = paths(&moving.world);
    for q in [lean, turned([0.0, 30.0, 0.0])] {
        moving.turn(q, r#","alone":true"#);
        assert_eq!((moving.q(), paths(&moving.world) == path), (q, true));
    }
    // Looking at something says all there is about how it is turned.
    let ball = moving.world.called("Ball");
    let at = format!(r#""kind":"at","target":"{ball}""#);
    moving.world.looks(moving.id, &at).unwrap();
    let (path, seen) = (paths(&moving.world), moving.seen());
    moving.turn(turned([30.0, 30.0, 0.0]), "");
    assert!(paths(&moving.world) == path);
    assert_eq!(moving.seen(), seen);
    // Without a path there is only the thing.
    moving.id = ball;
    moving.turn(lean, "");
    assert_eq!((moving.q(), paths(&moving.world) == path), (lean, true));
}

/// Half a turn at the most, in whole degrees and in any, and often where it could go wrong.
fn some_angle(dice: &mut Dice) -> f64 {
    match dice.below(4) {
        0 => dice.pick(&[0.0, 90.0, -90.0, 180.0, -180.0]).unwrap(),
        1 => part(dice) * 360.0 - 180.0,
        _ => dice.below(361) as f64 - 180.0,
    }
}

impl Moving {
    /// Writes one of the three angles, as the page does it. `says` is whether it also says that
    /// nobody touched y.
    fn enter(&mut self, axis: usize, angle: f64, says: bool) {
        let mut angles = angles_of(self.q());
        angles[axis] = angle;
        let only = says && axis != 1;
        self.turn(turned(angles), if only { r#","alone":true"# } else { "" });
    }

    /// Whether it goes backwards, in each of its takes.
    fn backwards(&self) -> Vec<bool> {
        let motion = self.world.project.motions.values().next().unwrap();
        let facing = |take: &Take| take.layers[0].facing.clone().unwrap().along;
        let all = motion.takes.iter().map(|take| facing(take).unwrap());
        all.map(|along| along.backwards).collect()
    }
}

#[test]
fn leaning_it_far_and_back_leaves_everything_as_it_was() {
    let there: &[(usize, f64)] = &[(0, 30.0), (2, 160.0)];
    let and_back: &[(usize, f64)] = &[(2, 180.0), (0, 10.0), (2, 0.0), (0, 0.0)];
    for (steps, says) in [there, and_back]
        .map(|steps| [(steps, false), (steps, true)])
        .concat()
    {
        let mut moving = Moving::level();
        let (path, points) = (paths(&moving.world), moving.points());
        let begin = moving.world.project.to_files();
        for (axis, angle) in steps {
            moving.enter(*axis, *angle, says);
            assert!(moving.points() == points, "{axis} {angle} {says}");
        }
        if steps == and_back {
            assert!(paths(&moving.world) == path);
        }
        let end = moving.world.project.to_files();
        for (name, files) in [("history.undo", begin), ("history.redo", end)] {
            for _ in steps {
                moving.world.run(name, "{}").unwrap();
            }
            assert!(moving.world.project.to_files() == files, "{name}");
        }
    }
}

#[test]
fn leaning_it_anyhow_never_turns_its_path() {
    let mut dice = Dice(33);
    for says in [true, false] {
        let mut moving = Moving::level();
        let mut points = moving.points();
        for done in 0..10_000 {
            if done % 100 == 0 {
                let angles = [(); 3].map(|()| some_angle(&mut dice));
                moving.turn(turned(angles), "");
                points = moving.points();
            }
            let axis = [0, 2][dice.below(2)];
            // Straight up or down, nobody can tell from `q` whether it was z or y.
            if !says && axis == 2 && 90.0 - angles_of(moving.q())[0].abs() < 0.0011 {
                moving.enter(0, 20.0, says);
            }
            let from = angles_of(moving.q());
            moving.enter(axis, some_angle(&mut dice), says);
            assert!(moving.points() == points, "{done} {says} {from:?} {axis}");
        }
    }
}

#[test]
fn turning_it_aside_turns_its_path_just_as_far_however_it_leans() {
    let leans = [
        [0.0, 0.0],
        [30.0, 20.0],
        [10.0, 180.0],
        [170.0, 20.0],
        [0.0, 180.0],
        // On its back and on its face.
        [90.0, 0.0],
        [-90.0, 0.0],
        [90.0, 20.0],
        [89.999, 0.0],
        [-89.998, 0.0],
    ];
    // Half a turn is where rounding could decide, and it is another one for each y.
    for ([x, z], y) in leans
        .iter()
        .flat_map(|lean| (-180..180).step_by(5).map(move |y| (*lean, f64::from(y))))
    {
        let mut moving = Moving::level();
        let middle = moving.world.project.placements[&moving.id].1.at.p.fixed();
        let middle = *middle.unwrap();
        moving.turn(turned([x, y, z]), r#","alone":true"#);
        for more in [180.0, 30.0, 90.0, -170.0] {
            let before = moving.points();
            let looked = moving.world.is(moving.id, 3 * SECOND / 2).facing;
            moving.enter(1, angles_of(moving.q())[1] + more, true);
            let aside = turned([0.0, more, 0.0]);
            for (was, is) in before.iter().zip(moving.points()) {
                let to = add(middle, aside.turn(subtract(was.p, middle)));
                let off = length(subtract(is.p, to));
                assert!(off < 1e-5, "{x} {y} {z} {more}: {off} m");
                assert_eq!(is.p[1].to_bits(), was.p[1].to_bits());
            }
            // And it looks along it as before.
            let looks = moving.world.is(moving.id, 3 * SECOND / 2).facing;
            let off = length(subtract(looks, aside.turn(looked)));
            assert!(off < 1e-5, "{x} {y} {z} {more}: looks {off} m off");
        }
    }
}

/// Degree by degree, and it never looks elsewhere at once.
#[test]
fn what_goes_its_way_never_turns_around_when_it_leans() {
    let on_its_head = (0..=10).map(|x| -x).chain(-10..=10).map(|x| [x, 180]);
    let rolls = (0..=180).chain((0..180).rev()).map(|z| [30, z]);
    let nods = (0..=180).map(|x| [x, 0]);
    let all: [Vec<[i32; 2]>; 3] = [on_its_head.collect(), rolls.collect(), nods.collect()];
    for steps in all {
        let mut moving = Moving::level();
        let to = |[x, z]: [i32; 2]| turned([x, 0, z].map(f64::from));
        moving.turn(to(steps[0]), "");
        let mut before = moving.world.is(moving.id, 3 * SECOND / 2).facing;
        for [x, z] in steps {
            moving.turn(to([x, z]), "");
            let is = moving.world.is(moving.id, 3 * SECOND / 2).facing;
            let off = atan2(length(cross(is, before)), dot(is, before)).to_degrees();
            assert!(off < 2.0, "{off} {x} {z}");
            before = is;
        }
    }
}

#[test]
fn only_what_shows_its_lean_on_its_way_changes_its_way_with_it() {
    let far = [[0.0, 0.0, 180.0], [10.0, 0.0, 180.0]].map(turned);
    let mut moving = Moving::level();
    let motion = moving.world.project.motions.values_mut().next().unwrap();
    let mut other = motion.takes[0].clone();
    other.id = TakeId::parse("tk_00000000000000000000000002").unwrap();
    motion.takes.push(other);
    for (q, backwards) in far.into_iter().zip([false, true]) {
        moving.turn(q, "");
        assert_eq!(moving.backwards(), [backwards; 2]);
    }
    // A broken direction in a file is put right by turning it, and says nothing about its way.
    let mut moving = Moving::level();
    let placement = moving.world.project.placements.get_mut(&moving.id);
    placement.unwrap().1.at.q = Value::Fixed(Turn::Quat([0.0; 4]));
    moving.turn(turned([0.0; 3]), "");
    assert_eq!(moving.backwards(), [false]);
    // An older way of calculating does not show how it leans.
    let mut moving = Moving::level();
    let calc = moving.world.project.settings.calc.with("facing", 2);
    moving.world.project.settings.calc = calc;
    let (path, before) = (paths(&moving.world), moving.world.is(moving.id, SECOND));
    for q in far {
        moving.turn(q, "");
        assert!(paths(&moving.world) == path);
        assert_eq!(moving.world.is(moving.id, SECOND).facing, before.facing);
    }
    let ball = moving.world.called("Ball");
    for look in [
        r#""kind":"stand""#.into(),
        format!(r#""kind":"at","target":"{ball}""#),
    ] {
        let mut moving = Moving::level();
        moving.world.looks(moving.id, &look).unwrap();
        let path = paths(&moving.world);
        for q in far {
            moving.turn(q, "");
            assert!(paths(&moving.world) == path, "{look}");
        }
    }
}

/// Straight up or down it can be read in more ways than two, and only the other one of the two is
/// made up for.
#[test]
fn its_way_changes_only_when_it_is_read_half_a_turn_apart() {
    for (x, z, backwards) in [
        (90.0, 180.0, true),
        (89.998, 180.0, true),
        (80.0, 179.99, true),
        (90.0, 179.99, false),
        (90.0, -179.999, false),
    ] {
        let mut moving = Moving::level();
        let points = moving.points();
        for (x, backwards) in [(0.0, false), (x, backwards), (0.0, false)] {
            moving.turn(turned([x, 0.0, z]), "");
            assert_eq!(moving.backwards(), [backwards], "{x} {z}");
            assert!(moving.points() == points, "{x} {z}");
        }
    }
}

/// Layers that lie on each other all go on looking where they looked. What lies on one that looks
/// at something never leaned like the placement, and is left alone.
#[test]
fn every_layer_that_leans_on_its_way_changes_its_way_with_it() {
    let mut moving = Moving::level();
    let ball = moving.world.called("Ball");
    let of = *moving.world.project.motions.keys().next().unwrap();
    let look = format!(r#""kind":"at","target":"{ball}""#);
    let mut at = Moving::level();
    at.world.looks(at.id, &look).unwrap();
    let at = at.world.project.motions[&of].takes[0].layers[0]
        .facing
        .clone();
    let layers = &mut moving.world.project.motions.get_mut(&of).unwrap().takes[0].layers;
    for n in 1..4 {
        let mut layer = layers[0].clone();
        layer.id = LayerId::new(n, [3; 10]);
        layers.push(layer);
    }
    layers[1].weight = Value::Fixed(0.5);
    layers[2].facing = at;
    layers[2].on = false;
    for (on, last) in [(false, true), (true, false)] {
        let layers = &mut moving.world.project.motions.get_mut(&of).unwrap().takes[0].layers;
        layers[2].on = on;
        // Exactly on its head, what lies on another layer could be read in either way.
        moving.turn(turned([1.0, 0.0, 170.0]), "");
        let mut before = moving.world.is(moving.id, 3 * SECOND / 2).facing;
        for x in 1..30 {
            moving.turn(turned([f64::from(x), 0.0, 170.0]), "");
            let is = moving.world.is(moving.id, 3 * SECOND / 2).facing;
            let off = atan2(length(cross(is, before)), dot(is, before)).to_degrees();
            assert!(off < 2.0, "{off} {x} {on}");
            before = is;
        }
        let layers = &moving.world.project.motions[&of].takes[0].layers;
        let along = |n: usize| layers[n].facing.clone().unwrap().along.unwrap().backwards;
        assert_eq!([0, 1, 3].map(along), [true, true, last]);
        for x in (1..30).rev() {
            moving.turn(turned([f64::from(x), 0.0, 170.0]), "");
        }
        let layers = &moving.world.project.motions[&of].takes[0].layers;
        assert!(layers.iter().all(|one| {
            one.facing
                .clone()
                .unwrap()
                .along
                .is_none_or(|is| !is.backwards)
        }));
    }
}
