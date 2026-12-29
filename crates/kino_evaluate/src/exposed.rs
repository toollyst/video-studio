//! With which exposure a camera sees a scene.

use kino_document::{PlacementId, Project, Scene, SceneId, ShotId};
use kino_frame::{Camera, possible};
use kino_math::Time;

use crate::Kept;
use crate::color::film_of;

/// The exposure value that a scene is as bright as it should be with.
#[must_use]
pub fn ev_of(scene: &Scene) -> f64 {
    let is = scene.exposure.as_ref().and_then(|is| is.fixed());
    is.copied().map_or(Camera::SUNNY, possible)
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

pub(crate) fn scene_ev(project: &Project, scene: SceneId) -> f64 {
    project.scenes.get(&scene).map_or(Camera::SUNNY, ev_of)
}

/// A camera with the exposure that it has in a scene, in the film of this shot. How long its
/// shutter is open depends on how many frames that has.
#[must_use]
pub fn exposed(
    project: &Project,
    (scene, shot): (SceneId, Option<ShotId>),
    camera: Camera,
) -> Camera {
    let [frames, seconds] = film_of(project, shot).map_or([24, 1], |film| film.fps);
    let fps = f64::from(frames) / f64::from(seconds.max(1));
    camera.exposed(scene_ev(project, scene), fps)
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
    Ok(exposed(project, (scene, shot), camera))
}
