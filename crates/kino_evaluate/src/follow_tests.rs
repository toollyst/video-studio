//! Something that goes after something else, or before it.

use kino_document::{
    Along, Change, Clock, During, Field, Follow, Json, Pace, Parent, Place, PlacementId,
    PositionSpan, Project, Step, Target,
};
use kino_math::{FLICKS_PER_SECOND, Time, add, length, subtract};

use crate::tests::{BALL, BOX, CAMERA, Dice, World, at};
use crate::{Kept, apply, evaluate_scene, limit_of, undone};

const SECOND: f64 = FLICKS_PER_SECOND as f64;

fn picture(n: i64) -> Time {
    Time::from_flicks(n * FLICKS_PER_SECOND / 24)
}

impl World {
    fn follow(&self, target: usize, rest: &str) -> Follow {
        let comma = if rest.is_empty() { "" } else { "," };
        let text = format!(r#"{{"target":{{}}{comma}{rest}}}"#);
        let follow: Follow = Json::read(&text, 1).unwrap().to().unwrap();
        let placement = Some(self.id(target));
        let target = Target {
            placement,
            ..follow.target
        };
        Follow { target, ..follow }
    }

    /// Lets it do that from the beginning on, in the layer that it has or a new one.
    fn follows(&mut self, number: usize, follow: Follow) {
        let key = (self.scene(), self.id(number));
        if !self.0.motions.contains_key(&key) {
            self.moves(number, &[], None);
        }
        let layer = &mut self.0.motions.get_mut(&key).unwrap().takes[0].layers[0];
        layer.position.get_or_insert_default().follow = Some(follow);
    }

    /// A car that waits for a second, comes to 14 metres in a second, turns off at a right angle
    /// and stops within two seconds.
    fn drives(&mut self, number: usize) {
        let there = [
            ([0.0, 0.5, 0.0], 0.0),
            ([0.0, 0.5, 0.0], 1.0),
            ([0.0, 0.5, -7.0], 2.0),
            ([0.0, 0.5, -35.0], 4.0),
            ([28.0, 0.5, -35.0], 6.0),
            ([42.0, 0.5, -35.0], 8.0),
        ];
        self.moves(
            number,
            &there.map(|(p, t)| (p, Some(t))),
            Some(Default::default()),
        );
        let key = (self.scene(), self.id(number));
        let layer = &mut self.0.motions.get_mut(&key).unwrap().takes[0].layers[0];
        let path = layer.position.as_mut().unwrap().path.as_mut().unwrap();
        for point in &mut path.points[2..5] {
            (point.arrive, point.leave) = (Pace::Speed(14.0), Pace::Speed(14.0));
            point.shape = "corner".into();
        }
    }
}

/// Where something is, with the same `kept` all the time.
fn place(kept: &mut Kept, world: &World, number: usize, time: Time) -> [f64; 3] {
    let is = kept.stands(&world.0, world.id(number), time).unwrap();
    is.whereabouts.p
}

fn near(a: [f64; 3], b: [f64; 3], far: f64) {
    assert!(length(subtract(a, b)) <= far, "{a:?} {b:?}");
}

#[test]
fn nobody_goes_before_what_they_follow() {
    let mut dice = Dice(44);
    let (mut looked, mut early) = ([0, 0], 0);
    let mut world = World::new();
    for n in 0..1000 {
        let start = 0.2 + dice.part();
        let (from, way) = (dice.place(20.0), dice.place(1.0));
        let far = 0.1 + dice.part() * 29.9;
        let to = add(from, way.map(|x| x * far / length(way)));
        let points = [(from, 0.0), (from, start), (to, start + 1.0)];
        world.moves(BOX, &points.map(|(p, t)| (p, Some(t))), None);
        let side = ["", "back", "front", "left", "right"][n % 5];
        let soft = 0.1 + dice.part() * 2.9;
        let rest = format!(r#""side":"{side}","distance":4,"offset":[0.5,1,0.25],"soft":{soft}"#);
        // Some of them both go along with something that moves. In there it is as exact as that is.
        let ball = world.id(BALL);
        let is_in = n % 4 == 0;
        if is_in {
            let points = [([0.0; 3], Some(0.0)), ([3.0, 1.0, 2.0], Some(3.0))];
            world.moves(BALL, &points, None);
        }
        for number in [BOX, CAMERA] {
            world.placement(number).parent = is_in.then(|| Parent {
                placement: ball,
                ..Parent::default()
            });
        }
        let mut stood = None;
        for when in ["late", "early"] {
            let mut follow = world.follow(BOX, &rest);
            follow.when = when.into();
            world.follows(CAMERA, follow);
            let kept = &mut Kept::default();
            let mut seen = |t| {
                let p = place(kept, &world, CAMERA, t);
                if !is_in {
                    return p;
                }
                let frame = kept.frame_at(&world.0, ball, t).unwrap();
                apply(&undone(&frame.axes()).unwrap(), subtract(p, frame.p))
            };
            let all = (0..).map(picture).take_while(|t| t.seconds() <= start);
            let all: Vec<_> = all.map(&mut seen).collect();
            let stood = *stood.get_or_insert(all[0]);
            let gone = all.iter().map(|p| length(subtract(*p, stood)));
            let gone = gone.fold(0.0, f64::max);
            if when == "early" {
                early += usize::from(gone > 1e-3);
            } else {
                looked[usize::from(is_in)] += all.len();
                assert!(gone <= if is_in { 1e-9 } else { 0.0 }, "{n} {rest}: {gone}");
            }
        }
    }
    assert!(looked[0] > 10_000 && looked[1] > 4_000, "{looked:?}");
    assert!(early > 900, "{early}");
}

#[test]
fn a_scene_begins_with_everybody_where_they_belong() {
    let mut world = World::new();
    // Before it goes, the box looks along z with 4, and then at once along x.
    let points = [([0.0, 0.5, 0.0], Some(0.0)), ([10.0, 0.5, 0.0], Some(2.0))];
    world.moves(BOX, &points, Some(Along::default()));
    let newest = world.0.settings.calc.way("facing");
    let each = |soft| [(soft, newest), (soft, 4)];
    for (soft, facing) in [0.1, 1.0, 3.0].into_iter().flat_map(each) {
        world.0.settings.calc = world.0.settings.calc.with("facing", facing);
        let rest = format!(r#""side":"back","distance":6,"most":20,"soft":{soft}"#);
        let follow = world.follow(BOX, &rest);
        world.follows(CAMERA, follow);
        let kept = &mut Kept::default();
        let mut last = place(kept, &world, CAMERA, at(0.0));
        assert_eq!(last, [-6.0, 0.5, 0.0]);
        for n in 1..48 {
            let is = place(kept, &world, CAMERA, picture(n));
            assert!(
                is[0] >= last[0] && is[2] == 0.0,
                "{soft} {n}: {is:?} {last:?}"
            );
            last = is;
        }
    }
}

#[test]
fn whoever_has_another_time_still_goes_where_the_others_are() {
    let clock = |text: &str| Json::read(text, 1).unwrap().to::<Clock>().unwrap();
    // Later, faster, every other frame, and still for half a second.
    let own = r#"{"shift":352800000,"rate":[3,2],"step":[{"every":2}],
        "hold":[{"at":1058400000,"len":352800000}]}"#;
    let mut world = World::new();
    world.drives(BOX);
    let follow = world.follow(BOX, r#""side":"back","distance":6,"soft":1,"most":1"#);
    world.follows(CAMERA, follow.clone());
    let mut other = World(world.0.clone());
    other.placement(CAMERA).clock = clock(own);
    let [a, b] = &mut [Kept::default(), Kept::default()];
    for n in 0..200 {
        let [is, same] = [(&mut *a, &world), (&mut *b, &other)].map(|(kept, world)| {
            let is = kept.stands(&world.0, world.id(CAMERA), picture(n)).unwrap();
            (is.whereabouts.p, is.whereabouts.speed)
        });
        assert_eq!(is, same, "{n}");
    }
    // What it does from a moment on is written in its own time: up to then its path counts.
    let key = (world.scene(), world.id(CAMERA));
    let path = [([0.0, 0.0, 9.0], Some(0.0)), ([4.0, 0.0, 9.0], Some(4.0))];
    other.moves(CAMERA, &path, None);
    let mut plain = World(other.0.clone());
    plain.placement(CAMERA).clock = clock(own);
    let layer = &mut other.0.motions.get_mut(&key).unwrap().takes[0].layers[0];
    layer.position.as_mut().unwrap().spans = vec![PositionSpan {
        range: During {
            from: at(3.0),
            end: None,
        },
        follow: Some(follow),
        ..PositionSpan::default()
    }];
    let mut counts = [0, 0];
    let [b, c] = &mut [Kept::default(), Kept::default()];
    for n in 0..200 {
        let began = clock(own).own(picture(n)) >= at(3.0);
        let wanted = if began { &world } else { &plain };
        let kept = if began { &mut *a } else { &mut *c };
        let wanted = place(kept, wanted, CAMERA, picture(n));
        assert_eq!(place(b, &other, CAMERA, picture(n)), wanted, "{n}");
        counts[usize::from(began)] += 1;
    }
    assert_eq!(counts, [72, 128]);

    // What runs back is followed back.
    let mut there = World::new();
    let points = [
        ([0.0, 0.5, 0.0], 0.0),
        ([1.0, 0.5, 5.0], 1.0),
        ([8.0, 2.0, 3.0], 4.0),
    ];
    there.moves(BOX, &points.map(|(p, t)| (p, Some(t))), None);
    there.placement(BOX).clock = clock(r#"{"shift":2822400000,"rate":[-1,1]}"#);
    let mut back = World(there.0.clone());
    let follow = there.follow(BOX, r#""offset":[0,1,4],"soft":1,"most":2"#);
    there.follows(CAMERA, follow);
    let exact = back.follow(BOX, r#""offset":[0,1,4],"when":"exact""#);
    back.follows(CAMERA, exact);
    let [a, b] = &mut [Kept::default(), Kept::default()];
    for n in 24..90 {
        let [is, exact, next] = [
            place(a, &there, CAMERA, picture(n)),
            place(b, &back, CAMERA, picture(n)),
            place(b, &back, CAMERA, picture(n + 1)),
        ];
        // It is behind on the way back.
        let (late, goes) = (subtract(exact, is), subtract(next, exact));
        assert!(kino_math::dot(late, goes) > 0.0, "{n}: {late:?} {goes:?}");
    }
}

/// As little room as in a browser.
#[test]
fn five_thousand_that_follow_each_other_need_no_room() {
    let deep = || {
        let mut world = World::new();
        let (scene, first, camera) = (world.scene(), world.id(BOX), world.id(CAMERA));
        let follow = world.follow(BOX, r#""offset":[0,1,0],"when":"exact""#);
        world.follows(CAMERA, follow);
        let (_, is) = world.0.placements[&camera].clone();
        let motion = world.0.motions[&(scene, camera)].clone();
        let mut last = camera;
        for n in 1..5000 {
            let (mut is, mut motion) = (is.clone(), motion.clone());
            is.id = PlacementId::new(n * 7919 % 10_007, [1; 10]);
            motion.placement = is.id;
            let position = motion.takes[0].layers[0].position.as_mut().unwrap();
            position.follow.as_mut().unwrap().target.placement = Some(last);
            last = is.id;
            world.0.motions.insert((scene, last), motion);
            world.0.placements.insert(last, (scene, is));
        }
        world.0.check();
        assert!(world.0.broken().is_empty());
        let time = at(1.0);
        let p = |id| Kept::default().whereabouts(&world.0, id, time).unwrap().p;
        let [x, y, z] = p(first);
        near(p(last), [x, y + 5000.0, z], 1e-6);
        let all = evaluate_scene(&world.0, scene, None, time);
        assert!(all.left_out.is_empty());
    };
    let room = std::thread::Builder::new().stack_size(1 << 20);
    room.spawn(deep).unwrap().join().unwrap();
}

#[test]
fn what_it_follows_for_a_while_ends_and_a_wrong_while_is_named() {
    let mut world = World::new();
    let points = [([0.0, 0.0, 9.0], Some(0.0)), ([4.0, 0.0, 9.0], Some(4.0))];
    world.moves(CAMERA, &points, None);
    let was = [1.0, 3.5].map(|t| world.ask(CAMERA, t).p);
    let span = |from: f64, end: Option<f64>, blend: f64| PositionSpan {
        range: During {
            from: at(from),
            end: end.map(at),
        },
        blend: at(blend),
        follow: Some(Follow {
            offset: Some([9.0; 3]),
            ..Follow::default()
        }),
        ..PositionSpan::default()
    };
    let key = (world.scene(), world.id(CAMERA));
    for (spans, wrong) in [
        (vec![span(2.0, Some(3.0), 0.0)], ""),
        (vec![span(2.0, None, 0.0), span(3.0, None, 0.0)], ""),
        (vec![span(2.0, Some(2.0), 0.0)], "before it begins"),
        (
            vec![span(2.0, None, 0.0), span(2.0, None, 0.0)],
            "but before that from",
        ),
        (
            vec![span(3.0, None, 0.0), span(2.0, None, 0.0)],
            "but before that from",
        ),
        (vec![span(2.0, None, -1.0)], "less than no time"),
    ] {
        let is_whole = spans[0].range.end.is_some() && wrong.is_empty();
        let layer = &mut world.0.motions.get_mut(&key).unwrap().takes[0].layers[0];
        layer.position.as_mut().unwrap().spans = spans;
        world.0.check();
        let said: Vec<_> = world.0.broken().iter().map(|one| &one.say).collect();
        assert_eq!(said.len(), usize::from(!wrong.is_empty()), "{said:?}");
        assert!(said.iter().all(|say| say.contains(wrong)), "{said:?}");
        if is_whole {
            // After its end the path goes on as if nothing had been.
            assert_eq!([1.0, 3.5].map(|t| world.ask(CAMERA, t).p), was);
            assert_eq!(world.ask(CAMERA, 2.5).p, [9.0; 3]);
        }
    }
}

#[test]
fn in_something_that_moves_it_is_as_late_as_without_it() {
    let train = |world: &mut World| {
        let points = [([0.0; 3], Some(0.0)), ([90.0, 0.0, 9.0], Some(3.0))];
        world.moves(BALL, &points, None);
        let placement = world.id(BALL);
        for number in [BOX, CAMERA] {
            world.placement(number).parent = Some(Parent {
                placement,
                ..Parent::default()
            });
        }
    };
    let mut alone = World::new();
    let points = [([1.0, 0.0, 2.0], Some(0.5)), ([5.0, 0.0, -2.0], Some(1.5))];
    alone.moves(BOX, &points, None);
    let follow = alone.follow(BOX, r#""offset":[0,1,4],"soft":1,"most":2"#);
    alone.follows(CAMERA, follow);
    let mut inside = World(alone.0.clone());
    train(&mut inside);
    let [a, b] = &mut [Kept::default(), Kept::default()];
    for n in 0..72 {
        let time = picture(n);
        let frame = b.frame_at(&inside.0, inside.id(BALL), time).unwrap();
        let is = place(a, &alone, CAMERA, time);
        near(place(b, &inside, CAMERA, time), frame.place(is), 1e-9);
    }
}

#[test]
fn a_fast_car_is_not_lost_and_nobody_goes_past_it_when_it_stops() {
    let mut world = World::new();
    world.drives(BOX);
    let rest = r#""side":"back","distance":6,"soft":1,"most":0.3"#;
    let late = world.follow(BOX, rest);
    let exact = world.follow(BOX, r#""side":"back","distance":6,"when":"exact""#);
    let mut there = World(world.0.clone());
    there.follows(CAMERA, exact);
    world.follows(CAMERA, late);
    let [a, b] = &mut [Kept::default(), Kept::default()];
    for n in 0..24 * 10 {
        let time = picture(n);
        let [is, wanted] = [
            place(a, &world, CAMERA, time),
            place(b, &there, CAMERA, time),
        ];
        let late = length(subtract(is, wanted));
        assert!(late <= 0.3 + 1e-9, "{late}");
        if (3.1..4.0).contains(&time.seconds()) {
            assert!(late > 0.29, "{late}");
        }
        if time.seconds() > 6.0 {
            // It drives along x then, and the camera is never ahead.
            assert!(is[0] <= wanted[0] + 1e-9);
        }
    }
    let end = [36.0, 0.5, -35.0];
    near(place(a, &world, CAMERA, at(9.5)), end, 1e-9);

    let mut dice = Dice(7);
    for _ in 0..1000 {
        let most = dice.part() * 3.0;
        let side = ["", "back", "left"][dice.below(3) as usize];
        let when = ["late", "early"][dice.below(2) as usize];
        let soft = dice.part() * 4.0;
        let rest = format!(r#""side":"{side}","distance":3,"when":"{when}","#);
        let time = Time::from_flicks((dice.part() * 9.0 * SECOND) as i64);
        let exact = world.follow(BOX, &format!(r#"{rest}"soft":0"#));
        let soft = world.follow(BOX, &format!(r#"{rest}"soft":{soft},"most":{most}"#));
        let [is, wanted] = [soft, exact].map(|follow| {
            world.follows(CAMERA, follow);
            place(a, &world, CAMERA, time)
        });
        assert!(length(subtract(is, wanted)) <= most + 1e-9);
        *a = Kept::default();
    }
}

/// The largest change of the speed from one of these to the next.
fn jump(all: &[[f64; 3]], step: f64) -> f64 {
    let speeds = all
        .windows(2)
        .map(|two| subtract(two[1], two[0]).map(|x| x / step));
    let speeds: Vec<_> = speeds.collect();
    let jumps = speeds
        .windows(2)
        .map(|two| length(subtract(two[1], two[0])));
    jumps.fold(0.0, f64::max)
}

#[test]
fn it_goes_as_smoothly_as_with_two_thousand_moments() {
    let mut world = World::new();
    world.drives(BOX);
    // Where the car is, four times in a millisecond.
    let fine = FLICKS_PER_SECOND / 4000;
    let kept = &mut Kept::default();
    let car: Vec<_> = (0..36_000)
        .map(|n| place(kept, &world, BOX, Time::from_flicks(n * fine)))
        .collect();
    let car = |t: f64| {
        let at = (t * 4000.0).clamp(0.0, 35_998.0);
        let (n, u) = (at as usize, at.fract());
        add(car[n], subtract(car[n + 1], car[n]).map(|x| x * u))
    };
    for soft in [0.05, 0.1, 0.5, 1.0, 3.0, 10.0] {
        let follow = world.follow(BOX, &format!(r#""soft":{soft},"most":1.5"#));
        world.follows(CAMERA, follow);
        let kept = &mut Kept::default();
        let truth = |t: f64| {
            let (mut sum, mut of) = ([0.0; 3], 0.0);
            for n in 0..2000 {
                let u = (f64::from(n) + 0.5) / 2000.0;
                let w = (u * (1.0 - u)).powi(2);
                let gone = subtract(car(t), car(t - soft + u * soft));
                (sum, of) = (add(sum, gone.map(|x| x * w)), of + w);
            }
            let far = length(sum) / of;
            let by = if far > 0.0 {
                1.5 * (far / 1.5).tanh() / far / of
            } else {
                0.0
            };
            subtract(car(t), sum.map(|x| x * by))
        };
        // All of it as a film shows it, and the start and the corner every millisecond.
        for (from, to, step) in [(0, 200, 24), (900, 1400, 1000), (3800, 4500, 1000)] {
            let times = || (from..to).map(|n| f64::from(n) / f64::from(step));
            let is = times().map(|t| place(kept, &world, CAMERA, at(t)));
            let is = jump(&is.collect::<Vec<_>>(), 1.0 / f64::from(step));
            let truth = jump(
                &times().map(truth).collect::<Vec<_>>(),
                1.0 / f64::from(step),
            );
            assert!(is <= truth * 1.1, "{soft} {step}: {is} {truth}");
        }
    }
}

#[test]
fn where_it_is_can_be_calculated_by_hand() {
    // The box goes 3 metres in each second along x, and looks along z.
    let mut world = World::new();
    let go = [
        ([-30.0, 0.0, 0.0], Some(0.0)),
        ([30.0, 0.0, 0.0], Some(20.0)),
    ];
    world.moves(BOX, &go, None);
    let key = (world.scene(), world.id(BOX));
    let layer = &mut world.0.motions.get_mut(&key).unwrap().takes[0].layers[0];
    let path = layer.position.as_mut().unwrap().path.as_mut().unwrap();
    path.points[0].leave = Pace::Speed(3.0);
    path.points[1].arrive = Pace::Speed(3.0);
    let turned = |world: &mut World, q: [f64; 4]| {
        world.placement(BOX).at.q = kino_document::Value::Fixed(kino_document::Turn::Quat(q));
    };
    let around = std::f64::consts::FRAC_1_SQRT_2;
    let lean = [0.3, 0.0, 0.0, (1.0_f64 - 0.09).sqrt()];
    let still = [0.0, 0.0, 0.0, 1.0];
    let table: [([f64; 4], &str, [f64; 3]); 14] = [
        (still, r#""side":"back","distance":4"#, [0.0, 0.0, -4.0]),
        (still, r#""side":"front","distance":4"#, [0.0, 0.0, 4.0]),
        // Whoever looks along z has x to the left.
        (still, r#""side":"left","distance":4"#, [4.0, 0.0, 0.0]),
        (still, r#""side":"right","distance":4"#, [-4.0, 0.0, 0.0]),
        (
            still,
            r#""side":"back","distance":4,"offset":[1,2,3]"#,
            [-1.0, 2.0, -7.0],
        ),
        (still, r#""offset":[1,2,3],"distance":4"#, [1.0, 2.0, 3.0]),
        // Half a turn, and a quarter to the left.
        (
            [0.0, 1.0, 0.0, 0.0],
            r#""side":"back","distance":4"#,
            [0.0, 0.0, 4.0],
        ),
        (
            [0.0, around, 0.0, around],
            r#""side":"back","distance":4"#,
            [-4.0, 0.0, 0.0],
        ),
        // How it leans does not matter, even when it looks straight up.
        (lean, r#""side":"back","distance":4"#, [0.0, 0.0, -4.0]),
        (
            [-around, 0.0, 0.0, around],
            r#""side":"back","distance":4"#,
            [0.0, 0.0, -4.0],
        ),
        // Half the window late, or as much too early.
        (still, r#""soft":1,"most":1e6"#, [-1.5, 0.0, 0.0]),
        (
            still,
            r#""soft":2,"most":1e6,"when":"early""#,
            [3.0, 0.0, 0.0],
        ),
        // No more than a tenth of how far it is away.
        (still, r#""soft":8,"offset":[0,0,10]"#, [-1.0, 0.0, 10.0]),
        (still, r#""soft":8"#, [0.0, 0.0, 0.0]),
    ];
    for (q, rest, wanted) in table {
        turned(&mut world, q);
        let follow = world.follow(BOX, rest);
        world.follows(CAMERA, follow);
        let there = world.ask(BOX, 10.0).p;
        let is = world.ask(CAMERA, 10.0);
        near(subtract(is.p, there), wanted, 1e-6);
        assert!((is.speed - 3.0).abs() < 1e-6, "{rest}: {}", is.speed);
    }
    let left_out = |world: &World| {
        let all = world.at(Some(CAMERA), at(10.0)).left_out;
        let all = all.into_iter().filter(|(id, _)| *id == world.id(CAMERA));
        all.map(|(_, why)| why).collect::<Vec<_>>().join(". ")
    };
    // What nobody knows here is left out, and it stands where it stood.
    let stood = *world.placement(CAMERA).at.p.fixed().unwrap();
    for (rest, why) in [
        (r#""side":"above""#, "nobody knows the side \"above\""),
        (r#""when":"now""#, "nobody knows the when \"now\""),
        ("", "what it follows is gone"),
    ] {
        let mut follow = world.follow(BOX, rest);
        if rest.is_empty() {
            follow.target.placement = Some(Default::default());
        }
        world.follows(CAMERA, follow);
        assert_eq!(world.ask(CAMERA, 10.0).p, stood);
        assert!(left_out(&world).contains(why), "{}", left_out(&world));
    }
    let mut follow = world.follow(BOX, "");
    follow.target.part = Some("door".into());
    world.follows(CAMERA, follow);
    assert!(left_out(&world).contains("not the part yet"));
}

#[test]
fn what_many_follow_is_calculated_once() {
    let looked = |count: usize| {
        let mut world = World::new();
        world.drives(BOX);
        // It looks along z all the time.
        let key = (world.scene(), world.id(BOX));
        world.0.motions.get_mut(&key).unwrap().takes[0].layers[0].facing = None;
        let follow = world.follow(BOX, r#""side":"back","distance":6,"soft":1"#);
        world.follows(CAMERA, follow);
        let (scene, id) = (world.scene(), world.id(CAMERA));
        let car = world.placement(BOX).entity;
        let mut ids = vec![id];
        for n in 1..count {
            let mut one = world.0.placements[&id].1.clone();
            one.id = PlacementId::parse(&format!("pl_{n:026}")).unwrap();
            let mut motion = world.0.motions[&(scene, id)].clone();
            motion.placement = one.id;
            ids.push(one.id);
            world.0.motions.insert((scene, one.id), motion);
            world.0.placements.insert(one.id, (scene, one));
        }
        let mut kept = Kept::default();
        let mut see = |project: &Project, n| {
            let before = kept.looked;
            let all = ids.iter().map(|id| {
                let is = kept.stands(project, *id, picture(n)).unwrap();
                is.whereabouts.p
            });
            let all: Vec<_> = all.collect();
            assert!(all.iter().all(|p| *p == all[0]));
            (all[0], kept.looked - before)
        };
        let (_, first) = see(&world.0, 60);
        let (was, next) = see(&world.0, 61);
        assert!(next <= 9, "{next}");
        // Whatever changes about the car is seen at once.
        let at = Place::Entity(car);
        let path = vec![Step::Field("forward")];
        let to = Some([0.0, 0.0, -1.0].write());
        world.0.apply(Change::Set { at, path, to }).unwrap();
        let (is, again) = see(&world.0, 61);
        assert!(
            length(subtract(is, was)) > 5.0 && again > 100,
            "{is:?} {was:?} {again}"
        );
        (first, next)
    };
    assert_eq!(looked(1), looked(10));
}

#[test]
fn whoever_follows_somebody_else_later_does_not_jump() {
    let mut world = World::new();
    world.drives(BOX);
    let away = [([9.0, 0.0, 3.0], Some(0.0)), ([-9.0, 4.0, 3.0], Some(6.0))];
    world.moves(BALL, &away, None);
    let own = [([0.0, 3.0, 9.0], Some(0.0)), ([2.0, 3.0, 6.0], Some(6.0))];
    world.moves(CAMERA, &own, None);
    let span = |from: f64, blend: f64, follow: Follow| PositionSpan {
        range: During {
            from: at(from),
            end: None,
        },
        blend: at(blend),
        follow: Some(follow),
        ..PositionSpan::default()
    };
    let spans = vec![
        span(
            2.0,
            1.0,
            world.follow(BOX, r#""side":"back","distance":6,"soft":1"#),
        ),
        // It begins before the other one has come in.
        span(
            2.5,
            1.0,
            world.follow(BALL, r#""offset":[0,1,5],"soft":0.5"#),
        ),
        span(
            5.0,
            0.5,
            Follow {
                offset: Some([1.0, 2.0, 3.0]),
                ..Follow::default()
            },
        ),
    ];
    let key = (world.scene(), world.id(CAMERA));
    let layer = &mut world.0.motions.get_mut(&key).unwrap().takes[0].layers[0];
    layer.position.as_mut().unwrap().spans = spans;
    let kept = &mut Kept::default();
    let mut last = place(kept, &world, CAMERA, at(0.0));
    for n in 1..7000 {
        let is = place(kept, &world, CAMERA, at(f64::from(n) / 1000.0));
        assert!(length(subtract(is, last)) < 0.1, "{n}: {is:?} {last:?}");
        last = is;
        // Nobody sees that everything that was found on the way is gone.
        if n % 700 == 0 {
            kept.forget();
            assert_eq!(place(kept, &world, CAMERA, at(f64::from(n) / 1000.0)), is);
        }
    }
    // Up to the first one its path counts, and after the end of the last one that still does.
    near(
        place(kept, &world, CAMERA, at(1.0)),
        {
            let mut world = World(world.0.clone());
            world.moves(CAMERA, &own, None);
            place(&mut Kept::default(), &world, CAMERA, at(1.0))
        },
        0.0,
    );
    assert_eq!(place(kept, &world, CAMERA, at(99.0)), [1.0, 2.0, 3.0]);
    assert_eq!(limit_of(&world.follow(BOX, r#""offset":[0,3,4]"#)), 0.5);
}
