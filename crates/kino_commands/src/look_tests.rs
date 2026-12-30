//! A scene is as bright as its sky says until somebody says it, and a night of a film is made of
//! what anybody can change.

use kino_document::{Body, Is, Json, SceneId, Value};
use kino_evaluate::{ev_at, evaluate_scene};
use kino_math::Time;

use crate::tests::World;

fn scene(world: &World) -> SceneId {
    *world.project.scenes.keys().next().unwrap()
}

fn run(world: &mut World, name: &str, args: &str) {
    let args = format!(r#"{{"scene":"{}"{args}}}"#, scene(world));
    world.run(name, &args).unwrap();
}

fn ev(world: &World) -> f64 {
    ev_at(&world.project, scene(world), Time::default())
}

#[test]
fn whoever_says_how_bright_it_is_is_right() {
    let mut world = World::new();
    assert_eq!(ev(&world), 15.0);
    // The first hour comes with what it needs.
    run(&mut world, "scene.setHour", r#","time":43200"#);
    let noon = ev(&world);
    run(&mut world, "scene.setHour", r#","time":0"#);
    assert!((14.5..15.7).contains(&noon) && ev(&world) < -1.0, "{noon}");
    // What another sky needs is that of a day, and with the hour all is as it was.
    run(&mut world, "scene.setSky", r#","sky":{"kind":"day"}"#);
    assert_eq!(ev(&world), 15.0);
    run(&mut world, "scene.setSky", r#","sky":{"kind":"hour"}"#);
    assert!(ev(&world) < -1.0);

    run(&mut world, "scene.setExposure", r#","ev":3"#);
    for n in 0..1000 {
        let time = format!(r#","time":{}"#, n * 97);
        run(&mut world, "scene.setHour", &time);
        assert_eq!(ev(&world), 3.0);
    }
    run(&mut world, "scene.setSky", r#","sky":{"kind":"day"}"#);
    run(&mut world, "scene.setHour", r#","time":0"#);
    assert_eq!(ev(&world), 3.0);
    run(&mut world, "scene.setExposure", r#","auto":true"#);
    assert!(ev(&world) < -1.0);
    let id = scene(&world);
    let both = format!(r#"{{"scene":"{id}","auto":true,"ev":3}}"#);
    assert!(world.run("scene.setExposure", &both).is_err());
    // It is the same from whatever moment one comes.
    run(&mut world, "scene.setHour", r#","time":61200"#);
    let evening = ev(&world);
    run(&mut world, "scene.setHour", r#","time":7000"#);
    run(&mut world, "scene.setHour", r#","time":61200"#);
    assert!(ev(&world).to_bits() == evening.to_bits());
}

/// The one with this name in the file that the app comes with, as the arguments of the command.
pub fn look(name: &str) -> String {
    let all = Json::read(include_str!("../../../defaults/nights.json"), 1).unwrap();
    let Is::Object(all) = all.is else { panic!() };
    let mut line = String::new();
    let (_, is) = all.into_iter().find(|(one, _)| one == name).unwrap();
    let Is::Object(mut is) = is.is else { panic!() };
    // How the app calls it is nothing that the command knows.
    is.retain(|(name, _)| !["label", "says"].contains(&name.as_str()));
    Json::from(Is::Object(is)).write_line(&mut line);
    line.trim().trim_matches(['{', '}']).into()
}

#[test]
fn a_night_of_a_film_can_be_taken_apart() {
    let mut world = World::new();
    let id = scene(&world);
    let suns = |world: &World| {
        let is = evaluate_scene(&world.project, id, None, Time::default());
        // The commands do not know what a light is made of.
        let sun = is.moment.lights.iter().filter_map(|light| {
            let text = format!("{light:?}");
            let (_, lux) = text.strip_prefix("Sun")?.split_once("lux: ")?;
            lux.split(',').next()?.parse::<f32>().ok()
        });
        (
            sun.collect::<Vec<_>>(),
            is.moon,
            is.hour.map(|hour| hour.heaven.sun[1]),
        )
    };
    let sun = world.run(
        "entity.create",
        r#"{"id":"en_00000000000000000000000077","name":"Sun","kind":"light"}"#,
    );
    sun.unwrap();
    let drop = format!(
        r#"{{"id":"pl_00000000000000000000000077","scene":"{id}","entity":"en_00000000000000000000000077","q":[-0.5,0,0,0.866]}}"#
    );
    world.run("placement.drop", &drop).unwrap();
    let before = world.project.to_files();
    let look_at = |world: &mut World, look: &str| {
        let new = r#""entity":"en_00000000000000000000000078","placement":"pl_00000000000000000000000078""#;
        run(
            world,
            "scene.applyLook",
            &format!(",{},{new}", self::look(look)),
        );
    };
    for look in ["night", "dayForNight"] {
        look_at(&mut world, look);
        let there = &world.project.scenes[&id];
        let (lux, is_moon, high) = suns(&world);
        let is_night = look == "night";
        // The sun that was there does not shine, and a moon does not say where the sun is.
        assert_eq!(lux, [if is_night { 1.0 } else { 40_000.0 }]);
        assert_eq!((is_moon, there.exposure_auto), (is_night, is_night));
        assert_eq!(high.unwrap() < -0.2, is_night);
        let now = ev(&world);
        let wanted = if is_night { -1.5..1.0 } else { 15.0..16.0 };
        assert!(wanted.contains(&now), "{now}");
        if is_night {
            // By day the sun is brighter, and there are never two of them.
            run(&mut world, "scene.setHour", r#","time":43200"#);
            assert!(ev(&world) > 14.0);
            run(&mut world, "scene.setHour", r#","time":82800"#);
            assert_eq!(ev(&world), now);
            world.run("history.undo", "{}").unwrap();
            world.run("history.undo", "{}").unwrap();
        }
        // It is a light like any other.
        let mine = world.project.placements.values().map(|(_, is)| is.entity);
        let lights = mine.filter(|is| matches!(world.project.entities[is].body, Body::Sun(_)));
        assert_eq!(lights.count(), 2);
        world.run("history.undo", "{}").unwrap();
        assert!(world.project.to_files() == before, "{look}");
    }
    // Asked for again, it is the same light, also after the other one.
    let steps = world.steps().0;
    let looks = ["night", "night", "dayForNight", "dayForNight", "night"];
    for (n, look) in looks.into_iter().enumerate() {
        let new = |letters| format!("{letters}_0000000000000000000000008{n}");
        let new = format!(r#""entity":"{}","placement":"{}""#, new("en"), new("pl"));
        run(
            &mut world,
            "scene.applyLook",
            &format!(",{},{new}", self::look(look)),
        );
        assert_eq!(suns(&world).0.len(), 1);
        let called = |name| {
            let all = world.project.entities.values();
            all.filter(|is| is.name == name).count()
        };
        let there = [called("Moonlight"), called("Day for night")];
        assert_eq!(there, [1, usize::from(n > 1)], "{n}");
    }
    // The moon is still the moon when somebody gave it another color, and that stays.
    let body = r#""body":{"params":{"color":{"space":"srgb","v":[1,0.5,0.2]}}}"#;
    let set = format!(r#"{{"entity":"en_00000000000000000000000080",{body}}}"#);
    world.run("entity.setBody", &set).unwrap();
    let red = world.project.to_files();
    look_at(&mut world, "night");
    assert!(world.project.to_files() == red);
    while world.steps().0 > steps {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == before);
    // Without its moon the night is as dark as any.
    look_at(&mut world, "night");
    let moon = world.project.scenes[&id].sky.moon.unwrap();
    world
        .run("placement.delete", &format!(r#"{{"placement":"{moon}"}}"#))
        .unwrap();
    assert!(suns(&world).0.is_empty() && ev(&world) < -1.5);
    assert!(matches!(
        world.project.scenes[&id].sky.time,
        Value::Fixed(82_800.0)
    ));
}
