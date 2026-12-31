//! From the hour follows the sun, and nothing else that was said about the sky is lost.

use kino_document::{SceneId, Sky, Value};
use kino_math::FLICKS_PER_SECOND;

use crate::tests::World;

const SECOND: i64 = FLICKS_PER_SECOND;

fn scene(world: &World) -> SceneId {
    *world.project.scenes.keys().next().unwrap()
}

fn sky(world: &World) -> &Sky {
    &world.project.scenes[&scene(world)].sky
}

fn hour(world: &mut World, name: &str, args: &str) -> Result<(), String> {
    let args = format!(r#"{{"scene":"{}"{args}}}"#, scene(world));
    let done = world.run(name, &args);
    done.map(|_| ()).map_err(|why| why.code.as_str().to_owned())
}

/// When which value is, in seconds.
fn keys(is: &Value<f64>) -> Vec<(f64, f64)> {
    let Value::Keys(is) = is else { return vec![] };
    let at = |t: i64| t as f64 / SECOND as f64;
    is.keys
        .iter()
        .map(|key| (at(key.t.flicks()), key.v))
        .collect()
}

#[test]
fn an_hour_is_said_for_all_the_time_or_for_a_moment() {
    let mut world = World::new();
    let set = "scene.setHour";
    hour(&mut world, set, r#","time":3600,"date":"2026-12-21""#).unwrap();
    let is = sky(&world);
    assert_eq!(is.kind.as_deref(), Some("hour"));
    assert_eq!((&is.time, &*is.date), (&Value::Fixed(3600.0), "2026-12-21"));

    // Said for a moment for the first time, it is as before where it begins.
    let at = |seconds: i64| format!(r#","t":{}"#, seconds * SECOND);
    hour(&mut world, set, &format!(r#","time":7200{}"#, at(4))).unwrap();
    assert_eq!(keys(&sky(&world).time), [(0.0, 3600.0), (4.0, 7200.0)]);
    hour(
        &mut world,
        set,
        &format!(r#","time":5400,"haze":3{}"#, at(1)),
    )
    .unwrap();
    hour(&mut world, set, &format!(r#","time":9000{}"#, at(4))).unwrap();
    assert_eq!(
        keys(&sky(&world).time),
        [(0.0, 3600.0), (1.0, 5400.0), (4.0, 9000.0)]
    );
    assert_eq!(keys(&sky(&world).haze), [(0.0, 1.0), (1.0, 3.0)]);

    // What is said for a moment is taken out in one go, and the last one is so all the time.
    hour(&mut world, "scene.deleteHour", &at(1)).unwrap();
    assert_eq!(keys(&sky(&world).haze), [(0.0, 1.0)]);
    assert_eq!(keys(&sky(&world).time), [(0.0, 3600.0), (4.0, 9000.0)]);
    hour(&mut world, "scene.deleteHour", &at(0)).unwrap();
    assert_eq!(sky(&world).haze, Value::Fixed(1.0));
    hour(&mut world, "scene.deleteHour", &at(4)).unwrap();
    assert_eq!(sky(&world).time, Value::Fixed(9000.0));
    assert!(hour(&mut world, "scene.deleteHour", &at(4)).is_err());

    // Whoever looks at another sky for a while finds all of it again.
    hour(&mut world, "scene.setSky", r#","sky":{"kind":"day"}"#).unwrap();
    hour(&mut world, "scene.setSky", r#","sky":{"kind":"hour"}"#).unwrap();
    assert_eq!(sky(&world).time, Value::Fixed(9000.0));
    assert_eq!(sky(&world).date, "2026-12-21");
}

#[test]
fn what_no_sky_can_be_is_refused() {
    let mut world = World::new();
    for args in [
        r#","date":"2026-02-29""#,
        r#","date":"tomorrow""#,
        r#","time":-1"#,
        r#","clouds":1.5"#,
        r#","haze":-1"#,
        // A day has no moments.
        r#","date":"2026-12-21","t":0"#,
    ] {
        let before = world.project.to_files();
        assert!(hour(&mut world, "scene.setHour", args).is_err(), "{args}");
        assert!(world.project.to_files() == before);
    }
    // It is called what it is called there, with all that says how much it is.
    let id = scene(&world);
    let mut why = |args: &str| {
        let args = format!(r#"{{"scene":"{id}"{args}}}"#);
        world.run("scene.setHour", &args).unwrap_err().say
    };
    assert_eq!(why(r#","clouds":1.5"#), "\"clouds\" goes from 0 to 1");
    let time = why(r#","time":-1"#);
    assert!(time.ends_with("seconds, or 876600 hours"), "{time}");
}

#[test]
fn the_last_shot_goes_on_until_the_sun_is_where_it_should_be() {
    let mut world = World::new();
    let film = *world.project.films.keys().next().unwrap();
    let on = format!(r#"{{"film":"{film}","on":true}}"#);
    world.run("film.setLastShotAuto", &on).unwrap();
    let length = |world: &World| -> i64 {
        let all = world.project.shots.values();
        all.map(|(_, shot)| shot.length.flicks()).sum()
    };
    let before = length(&world);
    let to = format!(r#","time":72000,"t":{}"#, 600 * SECOND);
    hour(&mut world, "scene.setHour", &to).unwrap();
    assert!(length(&world) > before + 500 * SECOND);
    // Nothing of that is seen with another sky.
    world.run("history.undo", "{}").unwrap();
    assert_eq!(length(&world), before);
}
