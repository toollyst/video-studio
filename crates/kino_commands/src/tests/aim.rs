//! Putting and turning a camera so that it sees something, whatever carries it.

use kino_document::{PlacementId, Project, View};
use kino_evaluate::{Kept, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Quat, Time, length, subtract};

use crate::envelope::Code;
use crate::tests::World;
use crate::tests::random::Dice;

const CAMERA: &str = "pl_01kdvdna0ce00800000000000c";
const BALL: &str = "pl_01kdvdna0be00800000000000b";
const NEW: &str = r#","take":"tk_01kdvdna0fe00800000000000z","layer":"ly_01kdvdna0fe00800000000000z","point":"pt_01kdvdna0fe00800000000000z","start":"pt_01kdvdna0fe00800000000000y""#;

fn id(of: &str) -> PlacementId {
    PlacementId::parse(of).unwrap()
}

fn seconds(t: i64) -> i64 {
    t * FLICKS_PER_SECOND
}

fn view(project: &Project, t: i64) -> View {
    let scene = project.placements[&id(CAMERA)].0;
    let is = Kept::default().view_at(project, scene, id(CAMERA), Time::from_flicks(t));
    is.unwrap()
}

fn aim(world: &mut World, rest: &str) {
    let args = format!(r#"{{"camera":"{CAMERA}",{rest}{NEW}}}"#);
    world.run("camera.aim", &args).unwrap();
}

/// What a hand says: a place, and a turn made of a look to the side, up, and a lean.
fn look(p: [f64; 3], e: [f64; 3]) -> (String, Quat) {
    let about = |axis, angle: f64| Quat::about(axis, angle.to_radians()).unwrap();
    let q = about([0.0, 1.0, 0.0], e[1]) * about([1.0, 0.0, 0.0], e[0]);
    let q = q * about([0.0, 0.0, 1.0], e[2]);
    (format!(r#""p":{p:?},"q":{:?}"#, q.0), q)
}

fn apart(a: [f64; 4], b: [f64; 4]) -> f64 {
    let Quat([x, y, z, w]) = Quat(a).back() * Quat(b);
    2.0 * kino_math::atan2(length([x, y, z]), w.abs()).to_degrees()
}

/// How far a camera leans to a side: how high its own x axis points, in degrees.
fn leans(q: [f64; 4]) -> f64 {
    let [_, y, _] = Quat(q).turn([1.0, 0.0, 0.0]);
    y.to_degrees()
}

fn any(dice: &mut Dice, most: f64) -> f64 {
    (dice.below(2_000_001) as f64 / 1e6 - 1.0) * most
}

#[test]
fn one_step_puts_turns_and_takes_another_lens() {
    let mut world = World::new();
    let start = world.project.to_files();
    let (is, q) = look([1.0, 1.55, 6.0], [-3.0, 20.0, 0.0]);
    aim(&mut world, &format!(r#"{is},"lens":85,"t":0"#));
    let sees = view(&world.project, 0);
    assert!(length(subtract(sees.p, [1.0, 1.55, 6.0])) < 1e-6);
    assert!(apart(sees.q, q.0) < 1e-6);
    assert_eq!(sees.lens, 85.0);
    // The same once more is nothing.
    let files = world.project.to_files();
    aim(&mut world, &format!(r#"{is},"lens":85,"t":0"#));
    assert_eq!(world.project.to_files(), files);
    world.run("history.undo", "{}").unwrap();
    assert_eq!(world.project.to_files(), start);
}

/// Whatever it goes along with, and however that is turned and sized.
#[test]
fn it_sees_what_was_asked_for_wherever_it_hangs() {
    let mut dice = Dice(5);
    for n in 0..400 {
        let mut world = World::new();
        if n % 2 == 1 {
            let on = [(); 3].map(|()| any(&mut dice, 180.0));
            let on = format!(r#"{{"placement":"{BALL}","e":{on:?},"order":"XYZ"}}"#);
            world.run("placement.rotate", &on).unwrap();
            let s = if n % 4 == 1 { "[2,2,2]" } else { "[-2,2,2]" };
            let s = format!(r#"{{"placement":"{BALL}","s":{s}}}"#);
            world.run("placement.scale", &s).unwrap();
            let to = format!(r#"{{"placement":"{CAMERA}","parent":"{BALL}"}}"#);
            world.run("placement.setParent", &to).unwrap();
        }
        let p = [(); 3].map(|()| any(&mut dice, 9.0));
        let e = [180.0, 180.0, 180.0].map(|most| any(&mut dice, most));
        let (is, q) = look(p, e);
        // In a mirror nothing is turned that is not mirrored as well.
        let is = if n % 4 == 3 {
            format!(r#""p":{p:?}"#)
        } else {
            is
        };
        aim(&mut world, &format!(r#"{is},"t":0"#));
        let sees = view(&world.project, 0);
        let far = length(subtract(sees.p, p));
        assert!(far < 1e-5, "{n}: {far}");
        if n % 4 != 3 {
            let far = apart(sees.q, q.0);
            assert!(far < 1e-5, "{n}: {far}");
        }
    }
}

/// Ten thousand looks of a hand that never leans, also straight up and down.
#[test]
fn the_horizon_stays_level() {
    let mut world = World::new();
    let mut dice = Dice(8);
    let mut e = [0.0, 0.0, 0.0];
    for _ in 0..10_000 {
        e[0] = f64::clamp(e[0] + any(&mut dice, 40.0), -90.0, 90.0);
        e[1] += any(&mut dice, 40.0);
        let (is, q) = look([0.0, 1.6, 5.0], e);
        aim(&mut world, &format!(r#"{is},"t":0"#));
        let sees = view(&world.project, 0).q;
        assert!(leans(sees).abs() < 1e-6, "{e:?}: {}", leans(sees));
        let far = apart(sees, q.0);
        assert!(far < 1e-5, "{e:?}: {far}");
    }
}

/// Where it moves only this moment is another one.
#[test]
fn on_a_path_only_this_point_goes_elsewhere() {
    let mut world = World::new();
    for t in 0..5 {
        let p = format!("[{t},1.5,8]");
        let new = NEW.replace("00z\",\"start", &format!("0{t}z\",\"start"));
        let args = format!(
            r#"{{"placement":"{CAMERA}","p":{p},"t":{}{new}}}"#,
            seconds(t)
        );
        world.run("motion.setPointAt", &args).unwrap();
    }
    let place = |project: &Project, t: i64| {
        let is = whereabouts(project, id(CAMERA), Time::from_flicks(t));
        is.unwrap().p
    };
    let was = (0..5).map(|t| place(&world.project, seconds(t)));
    let was: Vec<_> = was.collect();
    let old = view(&world.project, 0).q;
    let (is, q) = look([3.0, 2.5, 7.0], [-10.0, 15.0, 0.0]);
    aim(&mut world, &format!(r#"{is},"t":{}"#, seconds(3)));
    for t in [0, 1, 2, 4] {
        assert_eq!(place(&world.project, seconds(t)), was[t as usize], "{t}");
    }
    let now = view(&world.project, seconds(3));
    assert!(length(subtract(now.p, [3.0, 2.5, 7.0])) < 1e-6);
    assert!(apart(now.q, q.0) < 1e-6);
    assert!(apart(view(&world.project, 0).q, old) < 1e-6);
    world.run("history.undo", "{}").unwrap();
    let is = (0..5).map(|t| place(&world.project, seconds(t)));
    assert_eq!(is.collect::<Vec<_>>(), was);
}

/// Its lens goes along with keys when it has some.
#[test]
fn a_lens_with_keys_changes_only_now() {
    let mut world = World::new();
    for (t, v) in [(0, 24), (4, 70)] {
        let args = format!(
            r#"{{"of":"{CAMERA}","field":"body.lens","v":{v},"t":{}{}}}"#,
            seconds(t),
            &NEW[..NEW.find(r#","point""#).unwrap()]
        );
        world.run("motion.setValueKey", &args).unwrap();
    }
    aim(&mut world, &format!(r#""lens":40,"t":{}"#, seconds(2)));
    let lens = |t| view(&world.project, seconds(t)).lens;
    assert_eq!([lens(0), lens(2), lens(4)], [24.0, 40.0, 70.0]);
}

#[test]
fn it_says_why_not() {
    let mut world = World::new();
    let no = |world: &mut World, args: &str| world.run("camera.aim", args).unwrap_err();
    let is = no(
        &mut world,
        &format!(r#"{{"camera":"{BALL}","q":[0,0,0,1],"t":0}}"#),
    );
    assert!(is.say.contains("not a camera"), "{}", is.say);
    let is = no(
        &mut world,
        &format!(r#"{{"camera":"{CAMERA}","q":[0,0,0,0],"t":0}}"#),
    );
    assert_eq!(is.code, Code::OutOfRange);
    let is = no(
        &mut world,
        &format!(r#"{{"camera":"{CAMERA}","lens":0,"t":0}}"#),
    );
    assert_eq!(is.code, Code::OutOfRange);
    let pin = format!(r#"{{"placements":["{CAMERA}"]}}"#);
    world.run("placement.pin", &pin).unwrap();
    let start = world.project.to_files();
    let is = no(
        &mut world,
        &format!(r#"{{"camera":"{CAMERA}","p":[0,0,0],"t":0}}"#),
    );
    assert_eq!(is.code, Code::Pinned);
    assert_eq!(world.project.to_files(), start);
}

/// What looks at something goes on doing so until somebody says otherwise.
#[test]
fn one_that_looks_at_something_is_not_turned_unasked() {
    let mut world = World::new();
    let to = format!(
        r#"{{"placement":"{CAMERA}","kind":"at","target":"{BALL}"{}}}"#,
        &NEW[..NEW.find(r#","point""#).unwrap()]
    );
    world.run("motion.setFacing", &to).unwrap();
    let was = view(&world.project, 0).q;
    let (_, q) = look([0.0; 3], [-10.0, 35.0, 0.0]);
    let q = format!(r#""q":{:?},"t":0"#, q.0);
    aim(&mut world, &q);
    assert!(apart(view(&world.project, 0).q, was) < 1e-9);
    assert_eq!(world.history.take_left().len(), 1);
    aim(&mut world, &format!(r#"{q},"byHand":true"#));
    let is = view(&world.project, 0).q;
    assert!(apart(is, look([0.0; 3], [-10.0, 35.0, 0.0]).1.0) < 1e-6);
}
