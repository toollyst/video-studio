//! What a camera shows that stands on something.

use std::collections::BTreeMap;

use kino_commands::run_file;
use kino_document::{
    During, Files, Focus, Key, Keys, LookAt, Parent, Project, Rig, RigPart, Speed, Target, Value,
};
use kino_frame::{Camera, Place};
use kino_math::{Quat, Time, add, cross, dot, length, subtract};

use crate::tests::{BALL, BOX, CAMERA, Dice, TWO_SHOTS, World, at, bits};
use crate::{Kept, SceneMoment, Whereabouts, differs, end_of, evaluate_scene};

const KEYS: &str = include_str!("../../../../tests/commands/keys.txt");
const RIG: &str = include_str!("../../../../tests/commands/rig.txt");

fn part(kind: &str, values: &[(&str, f64)]) -> RigPart {
    RigPart {
        kind: kind.into(),
        values: self::values(values),
        ..RigPart::default()
    }
}

/// From when until when it is so, and how long it takes to come and go.
fn during(range: [f64; 2], blend: f64, part: RigPart) -> RigPart {
    let [from, end] = range.map(at);
    RigPart {
        range: Some(During {
            from,
            end: Some(end),
        }),
        blend: at(blend),
        ..part
    }
}

/// A rig with nothing but this level.
fn only(level: &str, parts: Vec<RigPart>) -> Rig {
    let mut rig = Rig::default();
    *match level {
        "base" => &mut rig.base,
        "arm" => &mut rig.arm,
        "head" => &mut rig.head,
        _ => &mut rig.hand,
    } = parts;
    rig
}

fn values(all: &[(&str, f64)]) -> BTreeMap<String, f64> {
    all.iter().map(|(name, is)| ((*name).into(), *is)).collect()
}

fn stay(p: [f64; 3]) -> RigPart {
    RigPart {
        p: Some(p),
        ..part("stay", &[])
    }
}

fn arm(length: f64, raise: f64, swing: f64) -> RigPart {
    part(
        "arm",
        &[("length", length), ("raise", raise), ("swing", swing)],
    )
}

impl World {
    fn aim(&self, number: usize) -> RigPart {
        let target = Target {
            placement: Some(self.id(number)),
            ..Target::default()
        };
        let at = Some(LookAt {
            target,
            ..LookAt::default()
        });
        RigPart {
            at,
            ..part("look", &[])
        }
    }

    /// Lets the camera stand on that, in the layer that it has or a new one.
    fn stands_on(&mut self, rig: Rig) {
        let key = (self.scene(), self.id(CAMERA));
        if !self.0.motions.contains_key(&key) {
            self.moves(CAMERA, &[], None);
        }
        self.0.motions.get_mut(&key).unwrap().takes[0].layers[0].rig = Some(rig);
    }

    fn with(&self, rig: Rig) -> Self {
        let mut world = Self(self.0.clone());
        world.stands_on(rig);
        world
    }

    fn camera(&self, time: Time) -> Camera {
        self.at(Some(CAMERA), time).moment.camera
    }

    fn eye(&self, seconds: f64) -> Place {
        self.camera(at(seconds)).place
    }
}

/// All that is seen, without why something is not.
fn seen(mut moment: SceneMoment) -> String {
    moment.left_out.clear();
    bits(&moment)
}

fn near(a: [f64; 3], b: [f64; 3]) {
    within(1e-9, a, b);
}

fn within(far: f64, a: [f64; 3], b: [f64; 3]) {
    assert!(length(subtract(a, b)) < far, "{a:?} {b:?}");
}

fn turn(by: f64, axis: usize) -> Quat {
    let mut around = [0.0; 3];
    around[axis] = 1.0;
    Quat::about(around, by.to_radians()).unwrap()
}

/// To the left, then up, then around where it looks.
fn tripod(pan: f64, tilt: f64, roll: f64) -> Quat {
    turn(pan, 1) * turn(tilt, 0) * turn(roll, 2)
}

#[test]
fn a_rig_is_the_same_in_whatever_order_it_is_asked_for() {
    let files = run_file(&Files::new(), &[TWO_SHOTS, KEYS, RIG].concat())
        .unwrap()
        .files;
    let (project, remarks) = Project::open(&files).unwrap();
    assert!(remarks.is_empty(), "{remarks:?}");
    let world = World(project);
    let (scene, camera) = (world.scene(), Some(world.id(CAMERA)));
    let ask = |kept: &mut Kept, n: i64| {
        let time = Time::from_flicks(n * 11_760_000 + 1);
        bits(&kept.evaluate_scene(&world.0, scene, camera, time))
    };
    let mut kept = Kept::default();
    let all: Vec<_> = (0..240).map(|n| ask(&mut kept, n)).collect();
    assert_eq!(
        all.iter().collect::<std::collections::BTreeSet<_>>().len(),
        240
    );
    let (mut mixed, mut dice) = (Kept::default(), Dice(3));
    for _ in 0..240 {
        let n = dice.below(240);
        assert!(ask(&mut mixed, n as i64) == all[n as usize], "{n}");
    }
    for (n, is) in all.iter().enumerate() {
        assert!(ask(&mut Kept::default(), n as i64) == *is, "{n}");
    }
    let is = evaluate_scene(&world.0, scene, camera, at(2.0));
    assert!(is.left_out.is_empty(), "{:?}", is.left_out);
}

/// Something of everything, all of the time or for a while.
fn some_rig(world: &World, dice: &mut Dice, range: Option<[f64; 2]>) -> Rig {
    let put = |is: RigPart| match range {
        Some(range) => vec![during(range, 0.3, is)],
        None => vec![is],
    };
    let mut far = || dice.part() * 90.0 - 45.0;
    let turns = [("pan", far()), ("tilt", far()), ("roll", far())];
    let mut look = world.aim(BALL);
    look.values = values(&turns);
    Rig {
        base: put(stay([far() / 9.0, 2.0, far() / 9.0])),
        arm: put(arm(far() / 20.0, far(), far())),
        head: put(look),
        hand: put(part("shake", &[("size", 0.03), ("roll", 1.0)])),
        fix: put(RigPart {
            p: Some([far() / 40.0, 0.2, 0.1]),
            ..part("add", &turns)
        }),
        ..Rig::default()
    }
}

#[test]
fn a_rig_that_says_nothing_changes_no_bit() {
    let mut dice = Dice(5);
    for n in 0..200 {
        let mut world = World::new();
        let q = [dice.part(), dice.part(), 0.1, 1.0];
        world.placement(CAMERA).at.q = Value::Fixed(kino_document::Turn::Quat(q));
        world.placement(CAMERA).at.p = Value::Fixed(dice.place(9.0));
        // Without a path there is nothing that the dolly could take away.
        let goes = n % 2 == 0;
        if goes {
            let along = (n % 4 == 0).then(kino_document::Along::default);
            let points = [0.0, 2.0, 5.0].map(|t| (dice.place(8.0), Some(t)));
            world.moves(CAMERA, &points, along);
        }
        let mut off = some_rig(&world, &mut dice, None);
        off.off = Rig::LEVELS.map(String::from).to_vec();
        if goes {
            off.off.remove(0);
            off.base.clear();
        }
        let over = some_rig(&world, &mut dice, Some([0.0, 0.3]));
        let mut held = world.with(some_rig(&world, &mut dice, None));
        let key = (world.scene(), world.id(CAMERA));
        let layer = |world: &mut World| {
            world.0.motions.get_mut(&key).unwrap().takes[0].layers[0].weight = Value::Fixed(0.0);
        };
        layer(&mut held);
        let mut weightless = world.with(Rig::default());
        layer(&mut weightless);
        let [off, over] = [off, over].map(|rig| world.with(rig));
        for _ in 0..5 {
            let time = at(0.6 + dice.part() * 5.0);
            let is = |world: &World| seen(world.at(Some(CAMERA), time));
            let before = is(&world);
            assert!(is(&off) == before, "{n} off");
            assert!(is(&over) == before, "{n} over");
            assert!(is(&held) == is(&weightless), "{n} held");
        }
    }
}

#[test]
fn every_level_adds_what_its_formula_says() {
    let mut world = World::new();
    let path = [([1.0, 2.0, 9.0], Some(0.0)), ([-3.0, 2.5, 7.0], Some(4.0))];
    let own = tripod(12.0, -7.0, 0.0);
    world.placement(CAMERA).at.q = Value::Fixed(kino_document::Turn::Quat([0.0, 0.0, 0.0, 1.0]));
    let mut still = World(world.0.clone());
    world.moves(CAMERA, &path, None);
    let q = own.0;
    for world in [&mut world, &mut still] {
        world.placement(CAMERA).at.q = Value::Fixed(kino_document::Turn::Quat(q));
    }
    let head = [("pan", 4.0), ("tilt", 3.0), ("roll", -6.0)];
    let mut look = world.aim(BALL);
    look.values = values(&head);
    let fix = [("pan", -2.0), ("tilt", 5.0), ("roll", 1.5)];
    let shake = part("shake", &[("size", 0.05), ("roll", 3.0)]);
    let rig = Rig {
        base: Vec::new(),
        arm: vec![arm(2.0, 25.0, 70.0)],
        head: vec![look],
        hand: vec![shake.clone()],
        fix: vec![RigPart {
            p: Some([0.3, -0.1, 0.2]),
            ..part("add", &fix)
        }],
        ..Rig::default()
    };
    let shaking = still.with(only("hand", vec![shake]));
    for t in [0.3, 1.7, 3.9] {
        // What the hand does follows from the time and the lens, whatever is below it.
        let hand = own.back() * Quat::from_axes(shaking.eye(t).turn.columns()).unwrap();
        let ball = world.ask(BALL, t).p;
        for on in 0..32_u32 {
            let is_on = |level: usize| on & (1 << level) != 0;
            let off = (0..5).filter(|level| !is_on(*level));
            let off = off.map(|level| Rig::LEVELS[level].into()).collect();
            let is = world.with(Rig { off, ..rig.clone() }).eye(t);
            let mut p = if is_on(0) {
                world.eye(t).at
            } else {
                still.eye(t).at
            };
            if is_on(1) {
                p = add(p, tripod(70.0, 25.0, 0.0).turn([0.0, 0.0, -2.0]));
            }
            let mut turned = own;
            if is_on(2) {
                let [x, y, z] = subtract(ball, p);
                let (pan, tilt) = (kino_math::atan2(-x, -z), kino_math::atan2(y, x.hypot(z)));
                turned = tripod(pan.to_degrees() + 4.0, tilt.to_degrees() + 3.0, -6.0);
            }
            if is_on(3) {
                turned = turned * hand;
            }
            if is_on(4) {
                p = add(p, [0.3, -0.1, 0.2]);
                turned = turned * tripod(-2.0, 5.0, 1.5);
            }
            near(is.at, p);
            for (is, axis) in is.turn.columns().into_iter().zip(turned.to_axes().unwrap()) {
                within(1e-6, is, axis);
            }
        }
    }
}

#[test]
fn without_its_dolly_a_camera_does_not_look_along_its_path() {
    let mut world = World::new();
    let path = [([1.0, 2.0, 9.0], Some(0.0)), ([-3.0, 2.5, 7.0], Some(4.0))];
    let own = world.ask(CAMERA, 2.0).facing;
    world.moves(CAMERA, &path, Some(kino_document::Along::default()));
    assert!(length(subtract(world.ask(CAMERA, 2.0).facing, own)) > 0.5);
    let off = vec!["base".into()];
    let still = world.with(Rig {
        off,
        ..Rig::default()
    });
    near(still.ask(CAMERA, 2.0).facing, own);
}

#[test]
fn a_camera_is_as_fast_as_what_it_stands_on_takes_it() {
    let mut world = World::new();
    let grows = only("arm", vec![during([0.0, 9.0], 2.0, arm(2.0, 30.0, 40.0))]);
    let is = world.with(grows).ask(CAMERA, 1.0).speed;
    assert!((is - 1.875).abs() < 1e-5, "{is}");
    let path = [([0.0, 2.0, 9.0], Some(0.0)), ([4.0, 2.0, 9.0], Some(4.0))];
    world.moves(CAMERA, &path, None);
    let stays = world.with(only("base", vec![stay([1.0; 3])]));
    let [goes, stays] = [&world, &stays].map(|world| world.ask(CAMERA, 2.0).speed);
    assert!(goes > 0.5 && stays == 0.0, "{goes} {stays}");
}

#[test]
fn a_scene_differs_where_only_what_a_camera_stands_on_does() {
    let mut world = World::new();
    // Nothing else moves.
    world.0.motions.clear();
    let with = |range: Option<[f64; 2]>, long| {
        let is = arm(long, 0.0, 0.0);
        let is = range.map_or(is.clone(), |range| during(range, 0.0, is));
        world.with(only("arm", vec![is])).0
    };
    // Also when that is over before the next of 24 looks in a second.
    for range in [None, Some([1.01, 1.02])] {
        let is = differs(&with(range, 1.0), &with(range, 3.0));
        assert_eq!((is.far, is.moved), (2.0, 1), "{range:?}");
        let time = range.map_or(0.0, |[from, _]| from);
        assert_eq!(is.at.map(|is| is.time), Some(at(time)));
    }
    // One without an end is looked at until it has come in.
    let goes_on = |long| {
        let mut is = during([1.0, 2.0], 0.5, arm(long, 0.0, 0.0));
        is.range.as_mut().unwrap().end = None;
        world.with(only("arm", vec![is])).0
    };
    let is = differs(&goes_on(1.0), &goes_on(3.0));
    assert_eq!((is.far, is.at.map(|is| is.time)), (2.0, Some(at(1.5))));
    assert_eq!(end_of(&goes_on(1.0), world.scene()), at(1.5));
}

/// It is there until its end, or from its end on in a time that runs back.
#[test]
fn what_has_no_beginning_does_not_make_a_scene_longer() {
    let mut world = World::new();
    world.0.motions.clear();
    let was = world.ask(CAMERA, 0.0).p;
    let mut is = during([0.0, 3.0], 0.5, arm(2.0, 0.0, 0.0));
    is.range.as_mut().unwrap().from = During::NO_BEGINNING;
    let mut world = world.with(only("arm", vec![is]));
    for (rate, shift, end, there) in [(1, 0.0, 3.0, [0.0, 2.4]), (-1, 8.0, 5.0, [5.0, 60.0])] {
        let clock = &mut world.placement(CAMERA).clock;
        (clock.rate, clock.shift) = (Speed(rate, 1), at(shift));
        assert_eq!(end_of(&world.0, world.scene()), at(end), "{rate}");
        for t in there {
            let far = length(subtract(world.ask(CAMERA, t).p, was));
            assert!((far - 2.0).abs() < 1e-9, "{rate} {t}: {far}");
        }
    }
}

/// How far the largest change of the speed around `seam` is from the largest one near it.
fn jump(world: &World, seam: f64) -> [f64; 2] {
    let first = at(seam).flicks() / 705_600 - 103;
    let mut kept = Kept::default();
    let eyes: Vec<_> = (0..206)
        .map(|n| {
            let time = Time::from_flicks((first + n) * 705_600);
            kept.whereabouts(&world.0, world.id(CAMERA), time).unwrap()
        })
        .collect();
    let change = |of: fn(&Whereabouts) -> [f64; 3]| {
        let (mut at_seam, mut beside) = (0.0_f64, 0.0_f64);
        for (n, three) in eyes.windows(3).enumerate() {
            let [a, b, c] = [0, 1, 2].map(|at| of(&three[at]));
            let is = length(subtract(subtract(c, b), subtract(b, a)));
            let far = (n as i64 + 1 - 103).abs();
            let to = if far <= 2 { &mut at_seam } else { &mut beside };
            *to = to.max(is);
        }
        // Less is rounding.
        at_seam / beside.max(1e-12)
    };
    [change(|eye| eye.p), change(|eye| eye.facing)]
}

#[test]
fn nothing_jumps_where_a_camera_begins_something_else() {
    let mut world = World::new();
    let mut dice = Dice(11);
    let mut path = |far: f64, high: f64| -> Vec<_> {
        let each = (0..=30).map(|n| {
            let [x, y, z] = dice.place(far);
            ([x, high + y / 9.0, z], Some(f64::from(n) * 10.0))
        });
        each.collect()
    };
    // Four that move, and the camera around them.
    let targets = [BOX, BALL, 0, 4];
    for (n, number) in targets.into_iter().enumerate() {
        let high = n as f64;
        let points = path(3.0, high);
        world.moves(number, &points, None);
    }
    let far: Vec<_> = path(4.0, 2.0)
        .into_iter()
        .map(|(p, t)| (add(p, [0.0, 0.0, 15.0]), t))
        .collect();
    world.moves(CAMERA, &far, None);
    let (mut rig, mut seams) = (Rig::default(), Vec::new());
    for n in 0..13 {
        let (from, blend) = (f64::from(n) * 23.0 + 3.1234, 0.5 + f64::from(n % 4) * 0.5);
        let look = world.aim(targets[n as usize % 4]);
        rig.head
            .push(during([from, from + 23.0 + 2.0], blend, look));
        if n > 0 {
            seams.extend([from, from + blend]);
        }
    }
    for n in 0..2 {
        let from = f64::from(n) * 120.0 + 60.4321;
        rig.base
            .push(during([from, from + 30.0], 1.5, stay([2.0, 3.0, 14.0])));
        seams.extend([from, from + 1.5, from + 30.0, from + 31.5]);
    }
    let smooth = world.with(rig.clone());
    for seam in &seams {
        let much = jump(&smooth, *seam);
        assert!(much.iter().all(|much| *much <= 1.1), "{seam}: {much:?}");
    }
    // A camera that was level stays level.
    let mut kept = Kept::default();
    for n in 0..3000 {
        let time = at(f64::from(n) * 0.1);
        let is = kept
            .rig_now(&smooth.0, (smooth.id(CAMERA), None), time)
            .unwrap();
        let [.., roll] = is.levels[4].turn;
        assert!(roll.abs() < 1e-9, "{n} {roll}");
    }
    // Without a blend it does jump, and this measure says so.
    for part in rig.head.iter_mut().chain(&mut rig.base) {
        part.blend = Time::default();
    }
    let hard = world.with(rig);
    let from = |n: usize| [seams[2 * n]].map(|seam| jump(&hard, seam))[0];
    assert!((0..12).all(|n| from(n)[1] > 10.0));
    assert!(from(12)[0] > 10.0 && from(14)[0] > 10.0);
}

/// From side to side and from top to bottom, as parts of the width, how far something in the
/// middle and far away goes in the picture.
fn sways(world: &World, times: impl Iterator<Item = f64>) -> [Vec<f64>; 2] {
    let still = world.with(Rig::default()).camera(at(0.0)).place;
    let far = add(still.at, still.turn.columns()[2].map(|x| -1e7 * x));
    let (aspect, mut kept) = (16.0 / 9.0, Kept::default());
    let all = times.map(|t| {
        let camera = kept.camera_at(&world.0, world.scene(), world.id(CAMERA), at(t));
        let [x, y] = camera.unwrap().point(far, aspect).unwrap();
        (x, y / aspect)
    });
    let (x, y) = all.unzip();
    [x, y]
}

#[test]
fn a_hand_shakes_the_picture_as_much_with_every_lens() {
    let mut world = World::new();
    let shake = |seed| RigPart {
        seed,
        ..part("shake", &[("size", 0.01)])
    };
    let widths = [24.0, 85.0].map(|lens| {
        let entity = world.0.placements[&world.id(CAMERA)].1.entity;
        let body = format!(r#"{{"lens":{lens}}}"#);
        let body = kino_document::Json::read(&body, 1).unwrap();
        let entity = world.0.entities.get_mut(&entity).unwrap();
        let body = kino_document::Body::of("camera", body).unwrap();
        entity.parts.get_mut("main").unwrap().body = body;
        let world = world.with(only("hand", vec![shake(7)]));
        sways(&world, (0..60 * 24).map(|n| f64::from(n) / 24.0)).map(|all| {
            let [low, high] = [f64::min, f64::max].map(|most| all.iter().copied().reduce(most));
            high.unwrap() - low.unwrap()
        })
    });
    let [[ax, ay], [bx, by]] = widths;
    assert!(
        (ax / bx - 1.0).abs() < 0.05 && (ay / by - 1.0).abs() < 0.05,
        "{widths:?}"
    );
    assert!(ax > 0.005 && ay > 0.005, "{widths:?}");

    let mut sum = 0.0;
    for seed in 1..=8 {
        let world = world.with(only("hand", vec![shake(seed)]));
        for mut all in sways(&world, (0..600 * 8).map(|n| f64::from(n) / 8.0)) {
            all.sort_by(f64::total_cmp);
            sum += all[all.len() * 975 / 1000] - all[all.len() * 25 / 1000];
        }
    }
    assert!((sum / 16.0 / 0.01 - 1.0).abs() < 0.1, "{}", sum / 16.0);
}

#[test]
fn levels_are_what_somebody_calculated_by_hand() {
    let mut world = World::new();
    world.placement(CAMERA).at.p = Value::Fixed([1.0, 2.0, 3.0]);
    let root = 3_f64.sqrt();
    let (sin10, cos10) = 10_f64.to_radians().sin_cos();

    let one = only("arm", vec![arm(2.0, 30.0, 90.0)]);
    near(world.with(one.clone()).eye(1.0).at, [1.0 - root, 3.0, 3.0]);
    // In the middle between two arms, one is 1 m long and level and one 3 m, at 60° and behind.
    let two = [
        during([0.0, 4.0], 0.0, arm(1.0, 0.0, 0.0)),
        during([2.0, 6.0], 2.0, arm(3.0, 60.0, 180.0)),
    ];
    near(
        world.with(only("arm", two.to_vec())).eye(3.0).at,
        [1.0 - root, 3.0, 3.0],
    );

    // On something that is turned to the left and twice as large.
    let mut inside = world.with(one.clone());
    let q = [0.0, 0.5_f64.sqrt(), 0.0, 0.5_f64.sqrt()];
    let carries = &mut inside.placement(BALL).at;
    carries.p = Value::Fixed([10.0, 0.0, 0.0]);
    carries.q = Value::Fixed(kino_document::Turn::Quat(q));
    carries.s = Value::Fixed([2.0; 3]);
    let placement = inside.id(BALL);
    let parent = Parent {
        placement,
        inherit_scale: true,
        ..Parent::default()
    };
    inside.placement(CAMERA).parent = Some(parent);
    near(inside.eye(1.0).at, [16.0, 6.0, 2.0 * root - 2.0]);

    // To the left of what stands straight ahead, and several times around.
    world.placement(BALL).at.p = Value::Fixed([1.0, 2.0, -7.0]);
    let mut look = world.aim(BALL);
    look.values = BTreeMap::from([("pan".into(), 10.0)]);
    let is = world.with(only("head", vec![look])).ask(CAMERA, 1.0).facing;
    near(is, [-sin10, 0.0, -cos10]);
    let around = [
        during([0.0, 5.0], 0.0, part("turn", &[])),
        during([1.0, 9.0], 4.0, part("turn", &[("pan", 720.0)])),
    ];
    let around = world.with(only("head", around.to_vec()));
    let (sin, cos) = (720.0 * 0.103_515_625_f64).to_radians().sin_cos();
    near(around.ask(CAMERA, 2.0).facing, [-sin, 0.0, -cos]);

    // Where there is no part, and where three lie on each other.
    let gap = [
        during([0.0, 1.0], 0.0, arm(1.0, 0.0, 0.0)),
        during([2.0, 3.0], 0.0, arm(1.0, 0.0, 0.0)),
    ];
    let gap = world.with(only("arm", gap.to_vec()));
    assert_eq!([0.5, 1.5].map(|t| gap.eye(t).at[2]), [2.0, 3.0]);
    let places = [[0.0; 3], [4.0, 0.0, 0.0], [0.0, 0.0, 8.0]].map(stay);
    let [a, b, c] = places;
    let three = [
        during([0.0, 9.0], 0.0, a),
        during([2.0, 9.0], 2.0, b),
        during([3.0, 9.0], 2.0, c),
    ];
    let three = world.with(only("base", three.to_vec()));
    let (b_in, c) = (0.896_484_375, 0.103_515_625);
    near(three.eye(3.5).at, [4.0 * b_in * (1.0 - c), 0.0, 8.0 * c]);

    // The first is over before the next has come in, and goes on until then.
    let [a, b] = [[4.0, 0.0, 0.0], [0.0, 0.0, 8.0]].map(stay);
    let two = [during([0.0, 2.0], 0.0, a), during([1.5, 9.0], 2.0, b)];
    let two = world.with(only("base", two.to_vec()));
    near(two.eye(3.0).at, [4.0 * c, 0.0, 8.0 * b_in]);

    // From one side of what is behind it to the other it turns by there, and not by the front.
    let aim = |pan: f64| {
        let mut look = world.aim(BALL);
        let [x, _, z] = tripod(pan, 0.0, 0.0).turn([0.0, 0.0, -5.0]);
        look.at.as_mut().unwrap().target = Target {
            p: Some([1.0 + x, 2.0, 3.0 + z]),
            ..Target::default()
        };
        look
    };
    let sides = [
        during([0.0, 9.0], 0.0, aim(170.0)),
        during([1.0, 9.0], 2.0, aim(-170.0)),
    ];
    let sides = world.with(only("head", sides.to_vec()));
    near(sides.ask(CAMERA, 2.0).facing, [0.0, 0.0, 1.0]);

    // Half of the layer is half of the arm.
    let mut half = world.with(one);
    let key = (half.scene(), half.id(CAMERA));
    half.0.motions.get_mut(&key).unwrap().takes[0].layers[0].weight = Value::Fixed(0.5);
    near(half.eye(1.0).at, [1.0 - root / 2.0, 2.5, 3.0]);
    // And half of the way to a stand.
    let stand = only("base", vec![stay([0.0, 0.0, 8.0])]);
    half.0.motions.get_mut(&key).unwrap().takes[0].layers[0].rig = Some(stand);
    near(half.eye(1.0).at, [0.5, 1.0, 5.5]);

    // What is attached to the camera shakes with it.
    let shake = part("shake", &[("size", 0.1), ("roll", 9.0)]);
    let mut lamp = world.with(only("hand", vec![shake]));
    let parent = Parent {
        placement: lamp.id(CAMERA),
        ..Parent::default()
    };
    lamp.placement(BALL).at.p = Value::Fixed([1.0, 0.5, -2.0]);
    lamp.placement(BALL).parent = Some(parent);
    for t in [0.4, 2.3] {
        let eye = lamp.eye(t);
        let from = subtract(lamp.ask(BALL, t).p, eye.at);
        let axes = eye.turn.columns();
        within(1e-6, axes.map(|axis| dot(axis, from)), [1.0, 0.5, -2.0]);
        assert!(length(cross(axes[2], [0.0, 0.0, 1.0])) > 1e-4);
    }
}

#[test]
fn what_nobody_can_calculate_is_said_and_the_rest_goes_on() {
    let mut world = World::new();
    let mut strange = arm(1.0, 0.0, 0.0);
    strange.values.insert("bend".into(), 3.0);
    world.stands_on(Rig {
        arm: vec![strange, part("snake", &[])],
        hand: vec![part("lag", &[])],
        off: vec!["wheels".into()],
        ..Rig::default()
    });
    let key = (world.scene(), world.id(CAMERA));
    let far = |t: f64, far: f64| Key {
        t: at(t),
        v: far,
        ..Key::default()
    };
    let keys = Keys {
        keys: vec![far(0.0, 2.0), far(2.0, 6.0)],
        ..Keys::default()
    };
    let sharp = |range: [f64; 2], distance| Focus {
        range: During {
            from: at(range[0]),
            end: Some(at(range[1])),
        },
        blend: at(1.0),
        distance,
        ..Focus::default()
    };
    let focus = vec![
        sharp([0.0, 4.0], Some(Value::Keys(keys))),
        sharp([3.0, 9.0], Some(Value::Fixed(10.0))),
        sharp([4.0, 9.0], None),
    ];
    world.0.motions.get_mut(&key).unwrap().takes[0].layers[0].focus = focus;
    let is = world.at(Some(CAMERA), at(3.5));
    near(is.moment.camera.place.at, [0.0, 2.2, 13.0]);
    let why = is.left_out.iter().filter(|(id, _)| *id == world.id(CAMERA));
    let why = why
        .map(|(_, why)| why.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    for part in ["\"bend\"", "\"snake\"", "too late", "\"wheels\""] {
        assert!(why.contains(part), "{part}: {why}");
    }
    // What says nothing is only told while it would count.
    assert!(!why.contains("how far away"), "{why}");
    let later = world.at(Some(CAMERA), at(5.0)).left_out;
    assert!(later.iter().any(|(_, why)| why.contains("how far away")));
    // In the middle between 6 and 10 meters the circles are as wide as in the middle of both, and
    // it is always the first or the last where there is nothing else.
    for (t, meters) in [
        (0.0, 2.0),
        (3.0, 6.0),
        (3.5, 7.5),
        (6.0, 10.0),
        (20.0, 10.0),
    ] {
        let is = world.camera(at(t)).focus_m;
        assert!(
            t > 9.5 || is.is_some_and(|is| (is - meters).abs() < 1e-9),
            "{t} {is:?}"
        );
    }
    assert_eq!(World::new().camera(at(1.0)).focus_m, None);
}
