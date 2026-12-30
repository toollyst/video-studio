//! What is said about the fog of a scene, and what of that is there at which moment.

use kino_document::{Fog, SceneId, Value};
use kino_evaluate::{evaluate_scene, fog_at};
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

fn at(seconds: f64) -> Time {
    Time::from_flicks((seconds * FLICKS_PER_SECOND as f64) as i64)
}

fn density(world: &World, seconds: f64) -> f64 {
    let scene = &world.project.scenes[&scene(world)];
    fog_at(scene, at(seconds)).unwrap().density
}

fn there(world: &World) -> Option<Fog> {
    world.project.scenes[&scene(world)].fog.clone()
}

#[test]
fn a_fog_comes_and_goes() {
    let mut world = World::new();
    let before = world.project.to_files();
    assert!(run(&mut world, "scene.deleteFog", "").is_err());
    run(&mut world, "scene.setFog", r#","height":2"#).unwrap();
    let fog = there(&world).unwrap();
    assert_eq!(fog.density, Value::Fixed(0.01));
    assert_eq!(fog.height, Value::Fixed(2.0));
    assert_eq!(fog.falloff, Some(Value::Fixed(20.0)));

    // Only what is given changes, and `null` is what there was before anybody said something.
    let color = r#","falloff":null,"color":{"space":"srgb","v":[1,0,0]}"#;
    run(&mut world, "scene.setFog", color).unwrap();
    let fog = there(&world).unwrap();
    assert!(fog.falloff.is_none() && fog.color.is_some());
    assert_eq!(fog.height, Value::Fixed(2.0));
    run(&mut world, "scene.setFog", r#","color":null"#).unwrap();
    let fog = there(&world).unwrap();
    assert!(fog.falloff.is_none() && fog.color.is_none());

    // One that is not to be seen makes no other picture.
    let id = scene(&world);
    let seen = |world: &World| {
        evaluate_scene(&world.project, id, None, Time::default())
            .moment
            .fog
    };
    assert!(seen(&world).is_some());
    run(&mut world, "scene.setFog", r#","density":0"#).unwrap();
    assert!(seen(&world).is_none());
    run(&mut world, "scene.deleteFog", "").unwrap();
    assert!(there(&world).is_none());
    assert!(world.project.to_files() == before);
}

#[test]
fn a_fog_lifts_in_the_morning() {
    let mut world = World::new();
    let said = [(1.0, 0.08), (3.0, 0.0), (2.0, 0.06)];
    for (t, density) in said {
        let t = at(t).flicks();
        let args = format!(r#","density":{density},"t":{t}"#);
        run(&mut world, "scene.setFog", &args).unwrap();
    }
    for (t, wanted) in [
        (1.0, 0.08),
        (1.5, 0.07),
        (2.0, 0.06),
        (2.5, 0.03),
        (9.0, 0.0),
    ] {
        let is = density(&world, t);
        assert!((is - wanted).abs() < 1e-12, "{t}: {is}");
    }
    // Something else at another moment does not touch that.
    let args = format!(r#","falloff":5,"t":{}"#, at(2.5).flicks());
    run(&mut world, "scene.setFog", &args).unwrap();
    assert!((density(&world, 2.5) - 0.03).abs() < 1e-12);

    let delete = |world: &mut World, t: f64| {
        let args = format!(r#","t":{}"#, at(t).flicks());
        run(world, "scene.deleteFog", &args)
    };
    assert!(delete(&mut world, 1.7).is_err());
    delete(&mut world, 2.0).unwrap();
    assert!((density(&world, 2.0) - 0.04).abs() < 1e-12);
    delete(&mut world, 3.0).unwrap();
    delete(&mut world, 1.0).ok();
    let is = there(&world).unwrap().density;
    assert!(is.fixed().is_some() || density(&world, 0.0) == density(&world, 9.0));

    // The color and nothing at all are not said for a moment.
    let args = r#","color":{"space":"srgb","v":[1,0,0]},"t":0"#;
    assert!(run(&mut world, "scene.setFog", args).is_err());
    assert!(run(&mut world, "scene.setFog", r#","t":0"#).is_err());
}

#[test]
fn a_fog_is_as_thick_as_far_as_one_sees() {
    let mut world = World::new();
    let set = "scene.setFog";
    run(&mut world, set, r#","sight":39.12"#).unwrap();
    assert!((density(&world, 0.0) - 0.1).abs() < 1e-12);
    run(&mut world, set, r#","sight":1000000"#).unwrap();
    assert!(density(&world, 0.0) > 0.0);
    // The smallest one is as thick as a fog can be.
    run(&mut world, set, r#","sight":0.3912"#).unwrap();
    assert_eq!(density(&world, 0.0), 10.0);
    for none in [r#","sight":0"#, r#","sight":0.39"#, r#","sight":-5"#] {
        let said = run(&mut world, set, none).unwrap_err();
        assert!(
            said.starts_with("\"sight\" goes from 0.3912 meters up"),
            "{said}"
        );
    }
    assert!(run(&mut world, set, r#","sight":5,"density":1"#).is_err());
    run(&mut world, set, r#","sight":null"#).unwrap();
    assert_eq!(density(&world, 0.0), 0.0);
}
