//! What the sky of a scene is at a moment.

use kino_commands::Refusal;
use kino_commands::others::{CornersOf, FogOf, SkyOf, WorldOf};
use kino_document::{Corners, Field, Fog, Is, Json, Project, Scene, Sky, Value, WorldSun};
use kino_evaluate::{
    PhotoSky, SkyAt, corners_at, evaluate_scene, fog_at, hour_at, suns_seen, world_of,
};
use kino_frame::Light;
use kino_math::atan2;

use crate::ask::Around;
use crate::material::grouped;
use crate::outline::{as_written, object, text};

/// How many degrees around from the far side to the right this way is, and how high.
fn angles([x, y, z]: [f64; 3]) -> [f64; 2] {
    let flat = kino_math::sqrt(x * x + z * z);
    [atan2(x, -z).to_degrees(), atan2(y, flat).to_degrees()]
}

/// What is known of the photo that a sky is. It is read for that.
fn photo_of(around: &Around, sky: &Sky) -> Option<Json> {
    let is = PhotoSky::of(sky)?;
    let whole = is.seen.as_ref().unwrap_or(&is.light);
    let [state, light] = [whole, &is.light].map(|file| (around.picture)(file));
    let [width, height] = state.found.map_or([0; 2], |found| found.shape.size);
    let sun = light.found.and_then(|found| found.sun);
    let sun = sun.map(|sun| {
        let [turn, high] = angles(sun.toward.map(f64::from));
        [(turn + is.turn + 180.0).rem_euclid(360.0) - 180.0, high]
    });
    let end = [&state, &light].map(|state| state.end.as_ref());
    let bad = end
        .iter()
        .find_map(|end| end.and_then(|end| end.as_ref().err()));
    let word = match end {
        _ if bad.is_some() => "wrong",
        [Some(_), Some(_)] => "ready",
        _ => "waiting",
    };
    let mut all = vec![
        ("width", i64::from(width).write()),
        ("height", i64::from(height).write()),
        ("state", text(word)),
        ("sun", sun.write()),
    ];
    all.extend(bad.map(|why| ("why", text(why))));
    Some(grouped(all))
}

/// The answer to `scene.sky`.
pub fn answer_sky(project: &Project, around: &Around, args: &SkyOf) -> Result<Json, Refusal> {
    let SkyOf { scene: id, t } = *args;
    let scene = project.scenes.get(&id);
    let scene = scene.ok_or_else(|| Refusal::unknown(format!("there is no scene {id}")))?;
    let sky = &scene.sky;
    let now = SkyAt::of(sky, t);
    let there = evaluate_scene(project, id, None, t);
    let stands = |light: &Light| matches!(light, Light::Sun { .. });
    let own = there.moment.lights.iter().any(stands) && !there.moon;
    let sun = there.hour.or_else(|| hour_at(project, id, t));
    let sun = sun.and_then(|hour| hour.suns.first().map(|sun| sun.toward));
    let north = project.locations.get(&scene.location);
    let north = north.map_or(0.0, |location| location.north);
    let toward = sun.map(|way| {
        let [turn, high] = angles(way);
        [(turn - north).rem_euclid(360.0), high]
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
        ("ev", there.moment.ev.write()),
        ("photo", photo_of(around, sky).write()),
        ("keys", keys),
    ]))
}

/// The answer to `scene.world`.
pub fn answer_world(project: &Project, args: &WorldOf) -> Result<Json, Refusal> {
    let WorldOf { scene: id, t } = *args;
    let scene = project.scenes.get(&id);
    let scene = scene.ok_or_else(|| Refusal::unknown(format!("there is no scene {id}")))?;
    let world = world_of(project, scene).cloned().unwrap_or_default();
    let north = project.locations.get(&scene.location);
    let north = north.map_or(0.0, |location| location.north);
    let all = suns_seen(project, id, t).into_iter().filter_map(|seen| {
        let is = world.suns.get(&seen.sun)?;
        let [turn, high] = angles(seen.toward);
        let mut all = vec![
            ("sun", text(&seen.sun)),
            ("at", [(turn - north).rem_euclid(360.0), high].write()),
            ("lux", seen.lux.write()),
            ("rises", seen.rises.write()),
            ("sets", seen.sets.write()),
        ];
        let now = WorldSun::VALUES.into_iter().zip(seen.now);
        all.extend(now.map(|(name, is)| (name, is.write())));
        all.push(("keys", keys_of(is.values(), &WorldSun::VALUES)));
        Some(grouped(all))
    });
    let suns = Is::List(all.collect()).into();
    Ok(object([("world", world.write()), ("suns", suns)]))
}

/// The answer to `scene.fog`.
pub fn answer_fog(project: &Project, args: &FogOf) -> Result<Json, Refusal> {
    let FogOf { scene: id, t } = *args;
    let scene = project.scenes.get(&id);
    let scene = scene.ok_or_else(|| Refusal::unknown(format!("there is no scene {id}")))?;
    let usual = Scene {
        fog: Some(Fog::default()),
        ..Scene::default()
    };
    let now = fog_at(scene, t).or_else(|| fog_at(&usual, t));
    let now = now.ok_or_else(|| Refusal::unknown("nothing is known of this fog"))?;
    let sight = (now.density > 0.0).then(|| Fog::SIGHT / now.density);
    let all = scene.fog.iter().flat_map(Fog::values);
    let keys = keys_of(all, &Fog::VALUES);
    let color = scene.fog.as_ref().and_then(|fog| fog.color.as_ref());
    Ok(object([
        ("is", scene.fog.is_some().write()),
        ("density", now.density.write()),
        ("sight", sight.write()),
        ("height", now.height.write()),
        ("falloff", now.falloff.write()),
        ("start", now.start.write()),
        ("sunGlow", now.sun_glow.write()),
        ("max", now.max.write()),
        ("dims", now.dims.write()),
        ("ahead", now.ahead.write()),
        ("color", as_written(color)),
        ("keys", keys),
    ]))
}

/// The answer to `scene.corners`.
pub fn answer_corners(project: &Project, args: &CornersOf) -> Result<Json, Refusal> {
    let CornersOf { scene: id, t } = *args;
    let scene = project.scenes.get(&id);
    let scene = scene.ok_or_else(|| Refusal::unknown(format!("there is no scene {id}")))?;
    let now = corners_at(Some(scene), t);
    Ok(object([
        ("reach", now.reach.write()),
        ("amount", now.amount.write()),
        ("keys", keys_of(scene.corners.values(), &Corners::VALUES)),
    ]))
}

/// For every moment at which one of them has a key, what each has there.
fn keys_of<'a>(
    all: impl Iterator<Item = (&'static str, &'a Value<f64>)>,
    names: &[&'static str],
) -> Json {
    let all: Vec<_> = all
        .filter_map(|(name, is)| match is {
            Value::Keys(is) => Some((name, &is.keys[..])),
            _ => None,
        })
        .collect();
    let moments = all.iter().flat_map(|(_, keys)| *keys).map(|key| key.t);
    let keys = kino_math::set(moments).into_iter().map(|t| {
        let mut row = vec![("t", t.write())];
        row.extend(names.iter().map(|&name| {
            let mut there = all.iter().filter(|(is, _)| *is == name);
            let keys = there.next().map_or(&[][..], |(_, keys)| *keys);
            let key = keys.iter().find(|key| key.t == t);
            (name, key.map(|key| key.v).write())
        }));
        grouped(row)
    });
    Is::List(keys.collect()).into()
}
