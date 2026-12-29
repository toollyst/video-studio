//! A photo of a sky lights a scene from the first moment on, and is not lost for another sky.

use kino_document::{SceneId, SkyPhoto};

use crate::tests::World;

const FIELD: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
const ROOM: &str = "2c26b46b68ffc68ff99b453c1d30413413422d706483bfa0f98a5e886266e7ae";

fn scene(world: &World) -> SceneId {
    *world.project.scenes.keys().next().unwrap()
}

fn run(world: &mut World, name: &str, args: &str) -> Result<(), String> {
    let args = format!(r#"{{"scene":"{}"{args}}}"#, scene(world));
    let done = world.run(name, &args);
    done.map(|_| ()).map_err(|why| why.say)
}

fn photo(world: &World) -> SkyPhoto {
    let sky = &world.project.scenes[&scene(world)].sky;
    assert_eq!(sky.kind.as_deref(), Some("photo"));
    sky.photo.clone().unwrap()
}

#[test]
fn a_photo_is_as_bright_as_the_scene_and_stays_as_it_was_said() {
    let mut world = World::new();
    let set = "scene.setSkyPhoto";
    let why = run(&mut world, set, r#","turn":90"#).unwrap_err();
    assert!(why.contains("no photo of a sky yet"), "{why}");
    let why = run(&mut world, "scene.setSky", r#","sky":{"kind":"photo"}"#).unwrap_err();
    assert!(why.contains("no photo of a sky yet"), "{why}");
    let why = run(&mut world, set, r#","asset":"field.hdr""#).unwrap_err();
    assert!(why.contains("64 digits"), "{why}");

    // A sunny day has 82 000 lux, and a room with an exposure of 6 has 512 times less.
    let field = format!(r#","asset":"{FIELD}","name":"field.hdr""#);
    run(&mut world, set, &field).unwrap();
    let first = SkyPhoto {
        asset: FIELD.into(),
        name: "field.hdr".into(),
        lux: 82_000.0,
        ..SkyPhoto::default()
    };
    assert_eq!(photo(&world), first);
    world.run("history.undo", "{}").unwrap();
    run(&mut world, "scene.setExposure", r#","ev":6"#).unwrap();
    run(&mut world, set, &field).unwrap();
    assert_eq!(photo(&world).lux, 160.0);

    // Only what is given changes, and another file has another name.
    run(&mut world, set, r#","turn":-45,"lux":300,"sun":false"#).unwrap();
    run(&mut world, set, &format!(r#","asset":"{ROOM}""#)).unwrap();
    let mut wanted = SkyPhoto {
        asset: ROOM.into(),
        turn: -45.0,
        lux: 300.0,
        sun: false,
        ..SkyPhoto::default()
    };
    assert_eq!(photo(&world), wanted);

    // Another sky, and this one again.
    run(&mut world, "scene.setSky", r#","sky":{"kind":"day"}"#).unwrap();
    run(&mut world, "scene.setSky", r#","sky":{"kind":"photo"}"#).unwrap();
    assert_eq!(photo(&world), wanted);
    let red = r#","shown":false,"color":{"space":"srgb","v":[1,0,0]}"#;
    run(&mut world, set, red).unwrap();
    wanted.shown = false;
    assert_eq!(photo(&world), wanted);
    let sky = |world: &World| world.project.scenes[&scene(world)].sky.clone();
    assert!(sky(&world).color.is_some());
    // It is not the color that another sky had.
    let blue = r#","sky":{"kind":"color","color":{"space":"srgb","v":[0,0,1]}}"#;
    run(&mut world, "scene.setSky", blue).unwrap();
    run(&mut world, set, r#","turn":0"#).unwrap();
    assert!(sky(&world).color.is_none());
}
