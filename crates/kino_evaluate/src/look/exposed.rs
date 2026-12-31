//! With which exposure a camera sees a scene.

use kino_document::{Body, Entity, PlacementId, Project, Scene, SceneId, ShotId};
use kino_frame::{Camera, possible};
use kino_math::Time;

use crate::look::color::film_of;
use crate::sky::{Hour, Own, ev_for, ev_of, hour_of, world_of};
use crate::{Kept, evaluate_scene};

/// The exposure value that somebody said for a scene, or that of a sunny day.
#[must_use]
pub fn ev_said(scene: &Scene) -> f64 {
    let is = scene.exposure.as_ref().and_then(|is| is.fixed());
    is.copied().map_or(Camera::SUNNY, possible)
}

/// The one that a scene is as bright as it should be with, under a sky with these lights.
pub(crate) fn ev_under(project: &Project, scene: &Scene, hour: Option<&Hour>, own: Own) -> f64 {
    if !scene.exposure_auto {
        return ev_said(scene);
    }
    match (hour, scene.sky.kind.as_deref(), &scene.sky.photo) {
        (Some(hour), ..) => ev_of(hour, own),
        (None, Some("photo"), Some(photo)) => {
            let world = world_of(project, scene);
            ev_for(photo.lux, world.map_or(&[], |world| &world.exposure.darker))
        }
        _ => Camera::SUNNY,
    }
}

/// The same for whoever only knows the scene and the moment.
#[must_use]
pub fn ev_at(project: &Project, id: SceneId, at: Time) -> f64 {
    let Some(scene) = project.scenes.get(&id) else {
        return Camera::SUNNY;
    };
    let is_sun = |entity| {
        let entity: Option<&Entity> = project.entities.get(entity);
        entity.is_some_and(|entity| {
            let mut all = entity.bodies();
            all.any(|(_, part)| part.on && matches!(part.body, Body::Sun(_)))
        })
    };
    let mut all = project.placements.values();
    // One that stands there says itself how bright it is, and that can take a while to know.
    if scene.exposure_auto && all.any(|(stands_in, is)| *stands_in == id && is_sun(&is.entity)) {
        return evaluate_scene(project, id, None, at).moment.ev;
    }
    ev_under(
        project,
        scene,
        hour_of(project, scene, at).as_ref(),
        Own::default(),
    )
}

/// How much of the light of the day comes into a scene. 1 is all of it.
#[must_use]
pub fn daylight_of(scene: &Scene) -> f64 {
    let is = scene.daylight.as_ref().and_then(|is| is.fixed());
    is.copied().map_or(1.0, |is| possible(is).max(0.0))
}

/// The light of the day in a scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Daylight {
    /// 1 is all of it, and 0 is none.
    pub much: f64,
    /// Whether things throw shadows in the sun that a scene has as long as none stands there.
    pub shadows: bool,
}

impl Default for Daylight {
    fn default() -> Self {
        Self {
            much: 1.0,
            shadows: true,
        }
    }
}

impl Daylight {
    pub(crate) fn of(scene: &Scene) -> Self {
        Self {
            much: daylight_of(scene),
            shadows: scene.sun_shadows,
        }
    }
}

/// A camera with the exposure that it has in a scene with this exposure value, in the film of this
/// shot. How long its shutter is open depends on how many frames that has.
#[must_use]
pub fn exposed(project: &Project, shot: Option<ShotId>, ev: f64, camera: Camera) -> Camera {
    let [frames, seconds] = film_of(project, shot).map_or([24, 1], |film| film.fps);
    let fps = f64::from(frames) / f64::from(seconds.max(1));
    camera.exposed(ev, fps)
}

/// A camera of a scene at `time` as this shot sees it, with the filter that it has then.
///
/// # Errors
/// See [`crate::camera_at`].
pub fn exposed_at(
    project: &Project,
    (scene, shot): (SceneId, Option<ShotId>),
    id: PlacementId,
    time: Time,
) -> Result<Camera, String> {
    let is = project.shots.get(&shot.unwrap_or_default());
    let shot = is.filter(|(_, is)| is.scene == Some(scene)).and(shot);
    let mut kept = Kept::default();
    let (kept, seen) = kept.in_shot(project, shot);
    let camera = kept.camera_at(seen, scene, id, time)?;
    let ev = ev_at(seen, scene, time);
    Ok(exposed(project, shot, ev, camera))
}
