//! On what a camera is sharp, wherever that goes.

use kino_document::PlacementId;
use kino_evaluate::{Kept, camera_at, evaluate_scene, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Time, add, dot, subtract};

use crate::envelope::Code;
use crate::tests::World;
use crate::tests::rig::world;

const SECOND: i64 = FLICKS_PER_SECOND;
/// A frame of 24 in a second.
const FRAME: i64 = SECOND / 24;

/// A box that goes at 14 metres in a second past a camera that turns with it.
const FAST: &str = r#"
motion.setPointAt {"placement":"$moving","t":0,"p":[-35,0,0]}
motion.setPointAt {"placement":"$moving","t":3528000000,"p":[35,0,0]}
camera.setRig {"placement":"$wide","level":"head","target":"$moving"}
"#;

impl World {
    fn one(&self, name: &str) -> PlacementId {
        let mut all = self.project.placements.values().map(|(_, one)| one);
        let called =
            |one: &&kino_document::Placement| self.project.entities[&one.entity].name == name;
        all.find(called).unwrap().id
    }

    /// How far away the camera is sharp, and how far ahead of it a place in the world is.
    fn sharp(&self, t: i64, at: impl Fn(Time) -> [f64; 3]) -> [f64; 2] {
        let t = Time::from_flicks(t);
        let (scene, _) = self.project.placements[&self.wide()];
        let camera = camera_at(&self.project, scene, self.wide(), t).unwrap();
        [camera.focus_m.unwrap(), camera.ahead(at(t)).unwrap()]
    }

    fn is_at(&self, id: PlacementId) -> impl Fn(Time) -> [f64; 3] {
        move |t| whereabouts(&self.project, id, t).unwrap().p
    }

    fn focus(&mut self, args: &str) -> Result<(), Code> {
        let ids = self.new_ids();
        let args = format!(r#"{{"camera":"{}",{args}{ids}}}"#, self.wide());
        self.run("camera.setFocus", &args)
            .map(|_| ())
            .map_err(|why| why.code)
    }
}

#[test]
fn it_stays_sharp_on_what_goes_fast() {
    let mut world = world(FAST);
    let moving = world.one("Box");
    world.focus(&format!(r#""target":"{moving}""#)).unwrap();
    for n in 0..=5 * 24 {
        let [is, wanted] = world.sharp(n * FRAME, world.is_at(moving));
        assert!((is - wanted).abs() < 1e-9 && is > 0.0, "{n}: {is} {wanted}");
    }
    // Whatever was calculated before, and by whichever way, it is the same to the last bit.
    let (scene, _) = world.project.placements[&world.wide()];
    let mut kept = Kept::default();
    for n in [100, 3, 77, 3, 119, 0, 100] {
        let t = Time::from_flicks(n * FRAME);
        let is = kept.evaluate_scene(&world.project, scene, Some(world.wide()), t);
        let alone = evaluate_scene(&world.project, scene, Some(world.wide()), t);
        let bits = |is: Option<f64>| is.map(f64::to_bits);
        assert_eq!(
            bits(is.moment.camera.focus_m),
            bits(alone.moment.camera.focus_m)
        );
        assert!(alone.left_out.is_empty(), "{:?}", alone.left_out);
    }
}

#[test]
fn it_goes_over_from_one_to_the_next() {
    let mut world = world(FAST);
    let (moving, ball) = (world.one("Box"), world.one("Ball"));
    world.focus(&format!(r#""target":"{moving}""#)).unwrap();
    let (from, long) = (2 * SECOND, SECOND * 4 / 5);
    let args = format!(r#""target":"{ball}","t":{from},"blend":{long}"#);
    world.focus(&args).unwrap();
    for t in [0, from - 1, from] {
        let [is, wanted] = world.sharp(t, world.is_at(moving));
        assert!((is - wanted).abs() < 1e-12, "{t}: {is} {wanted}");
    }
    for t in [from + long, from + long + 1, 5 * SECOND] {
        let [is, wanted] = world.sharp(t, world.is_at(ball));
        assert!((is - wanted).abs() < 1e-12, "{t}: {is} {wanted}");
    }
    let mut last = world.sharp(from - 60 * FRAME / 100, world.is_at(ball))[0];
    for n in -59..2_000 {
        let [is, _] = world.sharp(from + n * FRAME / 100, world.is_at(ball));
        assert!((is - last).abs() < 0.03, "{n}: {last} {is}");
        last = is;
    }
    // As long as is usual when nobody says it.
    world
        .focus(&format!(r#""distance":4,"t":{}"#, 4 * SECOND))
        .unwrap();
    let blend = |world: &World| {
        let (scene, _) = world.project.placements[&world.wide()];
        let motion = &world.project.motions[&(scene, world.wide())];
        let layer = kino_evaluate::focus_shown(motion, None).unwrap();
        let all = layer.focus.iter().map(|part| part.blend.flicks());
        all.collect::<Vec<_>>()
    };
    assert_eq!(blend(&world), [0, long, long]);
    // One that is put between two others lies between them.
    world
        .focus(&format!(r#""distance":9,"t":{SECOND},"blend":0"#))
        .unwrap();
    assert_eq!(blend(&world), [0, 0, long, long]);
    assert_eq!(world.sharp(SECOND, |_| [0.0; 3])[0], 9.0);
    assert_eq!(world.sharp(5 * SECOND, |_| [0.0; 3])[0], 4.0);
}

/// Everything endlessly far away gets softer or sharper by as much in each frame, however far it
/// goes. In metres it would nearly all happen in the first one.
#[test]
fn it_goes_over_evenly_however_far_that_is() {
    for (near, far) in [(2, 20), (2, 100_000), (100_000, 2)] {
        let mut world = world(FAST);
        world.focus(&format!(r#""distance":{near}"#)).unwrap();
        let args = format!(r#""distance":{far},"t":{SECOND},"blend":{SECOND}"#);
        world.focus(&args).unwrap();
        // The circles are as wide as this says.
        let wide = |t: i64| 1.0 / world.sharp(t, |_| [0.0; 3])[0];
        let (from, to) = (wide(SECOND), wide(2 * SECOND));
        for n in 1..24 {
            // How the change begins and ends softly.
            let part = f64::from(n) / 24.0;
            let part = part * part * part * (part * (part * 6.0 - 15.0) + 10.0);
            let is = (wide(SECOND + i64::from(n) * SECOND / 24) - from) / (to - from);
            assert!((is - part).abs() < 1e-9, "{near} {far} {n}: {is} {part}");
        }
    }
}

#[test]
fn it_is_sharp_at_a_point_of_what_turns_and_grows() {
    let mut world = world(FAST);
    let moving = world.one("Box");
    let turn =
        format!(r#"{{"placement":"{moving}","q":[0,0.3826834323650898,0,0.9238795325112867]}}"#);
    world.run("placement.rotate", &turn).unwrap();
    let size = format!(r#"{{"placement":"{moving}","s":[2,1,3]}}"#);
    world.run("placement.scale", &size).unwrap();
    world
        .focus(&format!(r#""target":"{moving}","p":[0.5,1,0.25]"#))
        .unwrap();
    let (project, mut far) = (&world.project, 0.0_f64);
    for n in 0..50 {
        let t = Time::from_flicks(n * SECOND / 10);
        let at = Kept::default().frame_at(project, moving, t).unwrap();
        let [is, wanted] = world.sharp(t.flicks(), |_| at.place([0.5, 1.0, 0.25]));
        assert!((is - wanted).abs() < 1e-9, "{n}: {is} {wanted}");
        far = far.max((is - world.sharp(t.flicks(), world.is_at(moving))[1]).abs());
        let back = at.inside(at.place([0.5, 1.0, 0.25])).unwrap();
        let off = subtract(back, [0.5, 1.0, 0.25]);
        assert!(dot(off, off) < 1e-18, "{back:?}");
    }
    assert!(far > 0.2, "{far}");
}

#[test]
fn what_cannot_be_sharp_is_said() {
    let mut world = world(FAST);
    let (moving, wide) = (world.one("Box"), world.wide());
    for (args, code) in [
        (r#""distance":0"#.into(), Code::OutOfRange),
        (r#""distance":-2"#.into(), Code::OutOfRange),
        (r#""blend":0"#.into(), Code::BadValue),
        (r#""distance":2,"p":[0,0,0]"#.into(), Code::BadValue),
        (
            format!(r#""distance":2,"target":"{moving}""#),
            Code::BadValue,
        ),
        (format!(r#""target":"{wide}""#), Code::BadValue),
        (r#""distance":2,"blend":-1"#.into(), Code::OutOfRange),
        (r#""distance":2,"span":0"#.into(), Code::UnknownId),
    ] {
        assert_eq!(world.focus(&args), Err(code), "{args}");
    }
    let before = world.project.to_files();
    world.focus(&format!(r#""target":"{moving}""#)).unwrap();
    world
        .focus(&format!(r#""distance":3,"t":{SECOND}"#))
        .unwrap();
    // Two of them, and nobody says which.
    assert_eq!(world.focus(r#""distance":5"#), Err(Code::BadValue));
    world.focus(r#""distance":5,"span":1"#).unwrap();
    let [is, _] = world.sharp(3 * SECOND, |_| [0.0; 3]);
    assert_eq!(is, 5.0);
    let delete = |world: &mut World, more: &str| {
        let args = format!(r#"{{"camera":"{wide}"{more}}}"#);
        world.run("camera.deleteFocus", &args).unwrap();
    };
    delete(&mut world, r#","span":1"#);
    let [is, wanted] = world.sharp(3 * SECOND, world.is_at(moving));
    assert_eq!(is, wanted);
    // What is taken away leaves it sharp where that was.
    let last = world.is_at(moving)(Time::from_flicks(5 * SECOND));
    let args = format!(r#"{{"placement":"{moving}"}}"#);
    world.run("placement.delete", &args).unwrap();
    let [is, wanted] = world.sharp(0, |_| last);
    assert!((is - wanted).abs() < 1e-9, "{is} {wanted}");
    delete(&mut world, "");
    let (scene, _) = world.project.placements[&wide];
    let none = camera_at(&world.project, scene, wide, Time::default()).unwrap();
    assert_eq!(none.focus_m, None);
    world.undo_all();
    assert_eq!(world.project.to_files(), before);
    let behind = add([0.0, 2.0, 40.0], [0.0; 3]);
    let args = format!(r#""distance":2,"target":null,"p":{behind:?}"#);
    assert!(world.focus(&args).is_err());
}
