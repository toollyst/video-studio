//! Which hour it is in a scene.

use kino_document::{Location, Project, Scene, SceneId, Sky, Value, day_of};
use kino_math::Time;

use super::{Earth, Heaven, Hour};
use crate::keys::amount_at;

/// Where a scene is as long as nobody says it: far enough from the equator to have seasons, and
/// near enough to have a day and a night in all of them.
pub const SOMEWHERE: [f64; 2] = [37.5, 0.0];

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
            let is = amount_at(is, at).filter(|is| is.is_finite());
            is.unwrap_or(usual).clamp(least, most)
        };
        let clouds = sky.clouds.as_ref();
        Self {
            time: now(&sky.time, 43_200.0, [-1e10, 1e10]),
            haze: now(&sky.haze, 1.0, [0.0, 20.0]),
            cover: clouds.map_or(0.0, |is| now(&is.cover, 0.0, [0.0, 1.0])),
        }
    }
}

/// Where on earth something stands, and what the clocks say there.
#[must_use]
pub fn earth_of(location: Option<&Location>) -> Earth {
    let usual = Location::default();
    let is = location.unwrap_or(&usual);
    Earth::new(is.latlong.unwrap_or(SOMEWHERE), is.north, is.zone)
}

/// The sky of a scene at a moment of it, when it has one that depends on the hour. A sun that
/// stands there says itself where it is: `toward` is the way to it.
pub(crate) fn hour_of(project: &Project, scene: &Scene, at: Time) -> Option<Hour> {
    if scene.sky.kind.as_deref() != Some("hour") {
        return None;
    }
    let is = SkyAt::of(&scene.sky, at);
    let day = day_of(&scene.sky.date).unwrap_or(9668);
    let earth = earth_of(project.locations.get(&scene.location));
    Some(Hour {
        heaven: Heaven::at(&earth, day, is.time),
        haze: is.haze,
        clouds: is.cover,
    })
}

/// The same for whoever only knows which scene it is.
#[must_use]
pub fn hour_at(project: &Project, scene: SceneId, at: Time) -> Option<Hour> {
    hour_of(project, project.scenes.get(&scene)?, at)
}
