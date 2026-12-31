//! Which hour it is in a scene.

use std::f64::consts::PI;

use kino_document::{
    Color, Location, Project, Scene, SceneId, Sky, Value, World, WorldSun, day_of,
};
use kino_math::color::{Space, warm};
use kino_math::{Time, sin};

use super::air::AirIs;
use super::way::{Spot, When, stands, stars};
use super::{Hour, SunAt, bright};
use crate::layers::keys::{amount_at, value_at};

/// What the sky of a scene says at a moment of that scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyAt {
    /// In seconds after midnight of the date of the scene.
    pub time: f64,
    /// How many times as much floats in the air as on a clear day.
    pub haze: f64,
    /// How much of it is covered by clouds, up to 1.
    pub cover: f64,
}

impl SkyAt {
    /// Whatever does not have keys and is not written down is as usual.
    #[must_use]
    pub fn of(sky: &Sky, at: Time) -> Self {
        let now = |is: &Value<f64>, usual: f64, [least, most]: [f64; 2]| {
            at_least(is, at, usual).clamp(least, most)
        };
        let clouds = sky.clouds.as_ref();
        Self {
            time: now(&sky.time, 43_200.0, [-1e10, 1e10]),
            haze: now(&sky.haze, 1.0, [0.0, 20.0]),
            cover: clouds.map_or(0.0, |is| now(&is.cover, 0.0, [0.0, 1.0])),
        }
    }
}

/// What a value is at a moment, or else the usual one.
pub(super) fn at_least(is: &Value<f64>, at: Time, usual: f64) -> f64 {
    let is = amount_at(is, at).filter(|is| is.is_finite());
    is.unwrap_or(usual)
}

/// Where on a world something stands, and what the clocks say there.
#[must_use]
pub fn spot_of(location: Option<&Location>, world: &World) -> Spot {
    let usual = Location::default();
    let is = location.unwrap_or(&usual);
    Spot::new(is.latlong.unwrap_or(world.latlong), is.north, is.zone)
}

/// What the sky of a scene is made of. One that does not say it is made of what a new one is.
#[must_use]
pub fn world_of<'a>(project: &'a Project, scene: &'a Scene) -> Option<&'a World> {
    scene.sky.world.as_ref().or_else(|| project.usual.world())
}

/// The sky of a scene at a moment of it, when it has one that depends on the hour. Suns that
/// stand there say themselves where they are.
pub(crate) fn hour_of(project: &Project, scene: &Scene, at: Time) -> Option<Hour> {
    if scene.sky.kind.as_deref() != Some("hour") {
        return None;
    }
    let world = world_of(project, scene)?;
    let is = SkyAt::of(&scene.sky, at);
    let when = When {
        day: day_of(&scene.sky.date).unwrap_or_default(),
        seconds: is.time,
    };
    let spot = spot_of(project.locations.get(&scene.location), world);
    Some(under(world, &spot, when, (is.haze, is.cover), at))
}

/// The sky of a world as it is seen from a place on it.
pub(super) fn under(
    world: &World,
    spot: &Spot,
    when: When,
    (haze, clouds): (f64, f64),
    at: Time,
) -> Hour {
    let suns = world.suns.values().take(World::MOST);
    let suns = suns.map(|sun| {
        let (toward, round) = stands(&sun.way, world.spin, spot, when, at);
        SunAt {
            toward,
            ..sun_of(sun, round, at)
        }
    });
    let night = world.night.color.map(|x| x.max(0.0));
    let much = match bright(night) {
        all if all > 0.0 => world.night.lux.max(0.0) / PI / all,
        _ => 0.0,
    };
    Hour {
        suns: suns.collect(),
        stars: stars(world.spin, spot, when),
        starlight: world.stars.max(0.0),
        haze,
        clouds,
        through: world.through.clamp(0.0, 1.0),
        air: AirIs::of(world),
        night: night.map(|x| x * much),
        exposure: world.exposure.clone(),
    }
}

/// How bright a sun is in one of its rounds, and how large.
fn sun_of(sun: &WorldSun, round: f64, at: Time) -> SunAt {
    let times = match sun.rounds.len() {
        0 => 1.0,
        all => sun.rounds[round.rem_euclid(all as f64) as usize % all],
    };
    let power = at_least(&sun.power, at, 0.0).clamp(0.0, 1e12) * times.max(0.0);
    let mut color = [1.0; 3];
    let tone = value_at(&sun.color, at).and_then(|tone| Color::of(&tone.0));
    if let Some(is) = tone.filter(|is| (is.space, is.v) != (Space::Srgb, color)) {
        color = is.space.to_acescg(is.v);
    }
    let kelvin = at_least(&sun.temperature, at, 6500.0);
    if kelvin != 6500.0 {
        let warm = warm(kelvin.max(1.0));
        color = [0, 1, 2].map(|i| color[i] * warm[i]);
    }
    if color != [1.0; 3] {
        color = Space::Linear.from_acescg(color).map(|x| x.max(0.0));
    }
    let half = at_least(&sun.size, at, 0.5).clamp(0.001, 90.0) / 2.0;
    SunAt {
        toward: [0.0, 1.0, 0.0],
        light: color.map(|x| power * x),
        radius: sin(half.to_radians()),
        shadows: sun.shadows,
    }
}

/// The same for whoever only knows which scene it is.
#[must_use]
pub fn hour_at(project: &Project, scene: SceneId, at: Time) -> Option<Hour> {
    hour_of(project, project.scenes.get(&scene)?, at)
}

/// Where a sun of a sky is seen, and when it comes up next.
#[derive(Clone, Debug, PartialEq)]
pub struct SunSeen {
    /// The name that it has in the project.
    pub sun: String,
    /// The way to it in the scene, with length 1.
    pub toward: [f64; 3],
    /// How much of its light comes onto a level floor, in lux.
    pub lux: f64,
    /// The next time that its upper edge comes over the horizon, and that it goes below, in
    /// seconds after midnight of the date of the scene. What stands still has none.
    pub rises: Option<f64>,
    /// See `rises`.
    pub sets: Option<f64>,
    /// What can change with time, in the order of [`WorldSun::VALUES`].
    pub now: [Option<f64>; 5],
}

/// Into so many parts a round is cut to look for the moment at which a sun comes up, and so often
/// the part in which it does is halved.
const LOOKS: [usize; 2] = [240, 24];

/// All suns that the sky of a scene is made of, whatever stands in the scene.
#[must_use]
pub fn suns_seen(project: &Project, id: SceneId, at: Time) -> Vec<SunSeen> {
    let Some(scene) = project.scenes.get(&id) else {
        return Vec::new();
    };
    let (Some(world), Some(hour)) = (world_of(project, scene), hour_of(project, scene, at)) else {
        return Vec::new();
    };
    let is = SkyAt::of(&scene.sky, at);
    let day = day_of(&scene.sky.date).unwrap_or_default();
    let spot = spot_of(project.locations.get(&scene.location), world);
    let lights = hour.shines().suns;
    let all = world.suns.iter().zip(&hour.suns);
    let all = all.map(|((name, sun), now)| {
        let toward = now.toward.map(|x| x as f32);
        let light = lights.iter().find(|light| light.toward == toward);
        let up = |seconds: f64| {
            let (way, _) = stands(&sun.way, world.spin, &spot, When { day, seconds }, at);
            way[1] > -now.radius
        };
        let round = match sun.way.kind.as_str() {
            "circle" => sun.way.every.abs(),
            "calendar" => 86_400.0 * 360.0 / world.spin[1].abs(),
            _ => 0.0,
        };
        let [mut rises, mut sets] = [None; 2];
        if round.is_finite() && round > 0.0 {
            let step = round / LOOKS[0] as f64;
            let mut was = up(is.time);
            for n in 1..=LOOKS[0] {
                let next = is.time + n as f64 * step;
                if up(next) == was {
                    continue;
                }
                let [mut from, mut to] = [next - step, next];
                for _ in 0..LOOKS[1] {
                    let middle = f64::midpoint(from, to);
                    *if up(middle) == was {
                        &mut from
                    } else {
                        &mut to
                    } = middle;
                }
                let which = if was { &mut sets } else { &mut rises };
                which.get_or_insert(to);
                was = !was;
            }
        }
        let mut values = [None; 5];
        for (to, (_, is)) in values.iter_mut().zip(sun.values()) {
            *to = amount_at(is, at);
        }
        SunSeen {
            now: values,
            sun: name.clone(),
            toward: now.toward,
            lux: light.map_or(0.0, |light| light.lux * now.toward[1].max(0.0)),
            rises,
            sets,
        }
    });
    all.collect()
}
