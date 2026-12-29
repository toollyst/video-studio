//! What the sky of a scene is at a moment.

use kino_commands::Refusal;
use kino_commands::others::SkyOf;
use kino_document::{Field, Is, Json, Project, Value};
use kino_evaluate::{SkyAt, evaluate_scene, hour_at};
use kino_frame::Light;
use kino_math::atan2;

use crate::outline::object;

/// The answer to `scene.sky`.
pub fn answer_sky(project: &Project, args: &SkyOf) -> Result<Json, Refusal> {
    let SkyOf { scene: id, t } = *args;
    let scene = project.scenes.get(&id);
    let scene = scene.ok_or_else(|| Refusal::unknown(format!("there is no scene {id}")))?;
    let sky = &scene.sky;
    let now = SkyAt::of(sky, t);
    let there = evaluate_scene(project, id, None, t);
    let stands = |light: &Light| matches!(light, Light::Sun { .. });
    let own = there.moment.lights.iter().any(stands);
    let sun = there.hour.or_else(|| hour_at(project, id, t));
    let sun = sun.map(|hour| hour.heaven.sun);
    let north = project.locations.get(&scene.location);
    let north = north.map_or(0.0, |location| location.north);
    let toward = sun.map(|[x, y, z]| {
        let flat = kino_math::sqrt(x * x + z * z);
        let around = atan2(x, -z).to_degrees() - north;
        [around.rem_euclid(360.0), atan2(y, flat).to_degrees()]
    });
    let cover = sky.clouds.as_ref().map(|clouds| &clouds.cover);
    let all = [Some(&sky.time), Some(&sky.haze), cover];
    let keys = all.map(|is| match is {
        Some(Value::Keys(is)) => &is.keys[..],
        _ => &[],
    });
    let moments = kino_math::set(keys.iter().copied().flatten().map(|key| key.t));
    let keys = moments.into_iter().map(|t| {
        let [time, haze, clouds] = keys.map(|keys| {
            let key = keys.iter().find(|key| key.t == t);
            key.map(|key| key.v).write()
        });
        object([
            ("t", t.write()),
            ("time", time),
            ("haze", haze),
            ("clouds", clouds),
        ])
    });
    let keys = Is::List(keys.collect()).into();
    Ok(object([
        ("time", now.time.write()),
        ("date", sky.date.write()),
        ("haze", now.haze.write()),
        ("clouds", now.cover.write()),
        ("sun", toward.write()),
        ("own", own.write()),
        ("keys", keys),
    ]))
}
