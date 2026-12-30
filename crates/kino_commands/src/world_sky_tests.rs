//! What the sky at an hour is made of: other worlds, more suns, and when they are what.

use kino_document::{SceneId, World as Made};
use kino_evaluate::suns_seen;
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::tests::World;

fn scene(world: &World) -> SceneId {
    *world.project.scenes.keys().next().unwrap()
}

fn run(world: &mut World, name: &str, args: &str) -> Result<(), String> {
    let args = format!(r#"{{"scene":"{}"{args}}}"#, scene(world));
    let done = world.run(name, &args);
    done.map(|_| ()).map_err(|refusal| refusal.say)
}

fn made(world: &World) -> Made {
    let sky = &world.project.scenes[&scene(world)].sky;
    assert_eq!(sky.kind.as_deref(), Some("hour"));
    sky.world.clone().unwrap()
}

/// How high each sun is, and how much of its light comes onto the floor.
fn suns(world: &World, seconds: i64) -> Vec<(String, [f64; 2], [Option<f64>; 5])> {
    let time = Time::from_flicks(seconds * FLICKS_PER_SECOND);
    let all = suns_seen(&world.project, scene(world), time).into_iter();
    all.map(|is| (is.sun, [is.toward[1], is.lux], is.now))
        .collect()
}

#[test]
fn a_sky_is_made_of_whatever_somebody_wants() {
    let mut world = World::new();
    let before = world.project.to_files();
    let set = "sky.setWorld";
    for name in ["earth", "mars", "far", "moon", "two", "long"] {
        run(&mut world, set, &format!(r#","given":"{name}""#)).unwrap();
        let usual = world.project.usual.world_called(name).unwrap();
        assert!(made(&world) == *usual, "{name}");
    }
    let no = run(&mut world, set, r#","given":"pluto""#).unwrap_err();
    assert!(no.contains("pluto"), "{no}");

    // Only what is said changes, also inside of what belongs together.
    run(&mut world, set, r#","given":"earth""#).unwrap();
    let earth = made(&world);
    run(&mut world, set, r#","air":{"dust":{"falloff":3}}"#).unwrap();
    run(
        &mut world,
        set,
        r#","name":"Home","stars":4,"ground":{"eyes":2}"#,
    )
    .unwrap();
    let mut wanted = earth.clone();
    wanted.air.as_mut().unwrap().dust.as_mut().unwrap().falloff = 3.0;
    (wanted.name, wanted.stars, wanted.ground.eyes) = ("Home".into(), 4.0, 2.0);
    assert!(made(&world) == wanted);
    run(&mut world, set, r#","air":null"#).unwrap();
    assert!(made(&world).air.is_none());
    // A word that nobody knows would be lost without anybody hearing of it.
    let no = run(&mut world, set, r#","ground":{"dusty":1}"#).unwrap_err();
    assert!(no.contains("dusty"), "{no}");
    while world.steps().0 > 0 {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == before);
}

#[test]
fn suns_come_and_go_and_change() {
    let mut world = World::new();
    run(&mut world, "scene.setHour", r#","time":43200"#).unwrap();
    let before = world.project.to_files();
    let steps = world.steps().0;
    let [(_, [_, alone], _)] = &suns(&world, 0)[..] else {
        panic!()
    };
    let red = r#","body":{"name":"Red","power":20000,"way":{"kind":"still","high":30}}"#;
    run(&mut world, "sky.addSun", red).unwrap();
    let all = suns(&world, 0);
    let names: Vec<_> = all.iter().map(|(name, ..)| name.as_str()).collect();
    assert_eq!(names, ["sun", "sun2"]);
    assert_eq!(all[0].1[1], *alone);
    assert!((all[1].1[0] - 0.5).abs() < 1e-6 && all[1].1[1] > 1000.0);

    // The other one goes up while the scene runs.
    let set = "sky.setSun";
    for (t, high) in [(0, 0.0), (4, 80.0)] {
        let t = t * FLICKS_PER_SECOND;
        let args = format!(r#","sun":"sun2","high":{high},"t":{t}"#);
        run(&mut world, set, &args).unwrap();
    }
    let high = |world: &World, t| suns(world, t)[1].2[3];
    assert_eq!(
        [0, 2, 9].map(|t| high(&world, t)),
        [0.0, 40.0, 80.0].map(Some)
    );
    let last = format!(r#","sun":"sun2","t":{}"#, 4 * FLICKS_PER_SECOND);
    run(&mut world, "sky.deleteSun", &last).unwrap();
    assert!(run(&mut world, "sky.deleteSun", &last).is_err());
    assert_eq!(high(&world, 9), Some(0.0));

    // It goes around in 40 hours, and comes up as strong as its rounds say.
    let args =
        r#","sun":"sun2","way":"circle","every":144000,"high":60,"around":180,"rounds":[1,0.25]"#;
    run(&mut world, set, args).unwrap();
    let is = made(&world);
    let sun = is.suns.get("sun2").unwrap();
    assert_eq!(
        (sun.way.every, &sun.rounds[..]),
        (144_000.0, &[1.0, 0.25][..])
    );

    for wrong in [
        r#","sun":"moon","power":1"#,
        r#","sun":"sun2","t":0"#,
        r#","sun":"sun2","t":0,"name":"A""#,
    ] {
        assert!(run(&mut world, set, wrong).is_err(), "{wrong}");
    }
    let taken = run(&mut world, "sky.addSun", r#","sun":"sun2""#).unwrap_err();
    assert!(taken.contains("already"), "{taken}");
    // Without any it is night.
    for sun in ["sun", "sun2"] {
        run(&mut world, "sky.deleteSun", &format!(r#","sun":"{sun}""#)).unwrap();
    }
    assert!(made(&world).suns.is_empty() && suns(&world, 0).is_empty());
    while world.steps().0 > steps {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == before);
}
