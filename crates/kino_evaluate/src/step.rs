//! Where something comes to be that goes to a point of a picture.

use kino_document::{PlacementId, Project, SceneId};
use kino_frame::Camera;
use kino_math::{Time, add, dot, length, subtract, unit};

use crate::hit::{Foot, Ground, Ray};
use crate::kept::Kept;
use crate::order::moved_with;
use crate::scene::SceneMoment;

/// How somebody says where something has to go.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepTo {
    /// The point of the picture, and its shape.
    pub point: [f64; 2],
    #[allow(missing_docs)]
    pub aspect: f64,
    /// Which of the surfaces that are there one behind the other. After the last comes the first.
    pub nth: usize,
    /// Where it comes from in the world. Without it that is where it is.
    pub from: Option<[f64; 3]>,
}

/// Where that is in the world, on what, and where it comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(missing_docs)]
pub struct Step {
    pub p: [f64; 3],
    pub on: Option<PlacementId>,
    pub from: [f64; 3],
}

/// What looks more than half of a right angle to the side is a wall.
const STEEP: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// A camera is as high above a floor as the eyes of somebody who stands there.
const EYES: f64 = 1.6;
/// Farther away than this many metres nobody means the height, unless it is as far already.
const FAR: f64 = 100.0;

/// Where a ray comes to this height. When it never does, or only at the horizon, it is as far away
/// in that direction as `last` is now.
fn at_height(camera: &Camera, (from, way): Ray, last: [f64; 3]) -> [f64; 3] {
    let level = |v: [f64; 3]| [v[0], 0.0, v[2]];
    let away = length(level(subtract(last, camera.place.at)));
    let far = (last[1] - from[1]) / way[1];
    let there = add(from, way.map(|x| x * far));
    let is_near = match camera.flat {
        Some(_) => far.is_finite(),
        None => far > 0.0 && length(level(subtract(there, from))) <= FAR.max(away * 4.0),
    };
    let is = match unit(level(way)) {
        _ if is_near => there,
        Some(way) => add(from, way.map(|x| x * away)),
        None => last,
    };
    [is[0], last[1], is[2]]
}

impl Kept {
    /// Where something that is there comes to be when it goes to a point of the picture, turned as
    /// it is now. It stands on what looks up there. Beside a wall it stands as high as the point.
    /// Where nothing is it stays as high as it comes from. A camera stays as high above
    /// what is under it. What is seen level and flat, as in a drawing, stays as far away.
    ///
    /// # Errors
    /// When nothing is seen there, or nobody knows where it is. The text says why.
    pub fn step(
        &mut self,
        project: &Project,
        (scene, t, is): (SceneId, Time, &SceneMoment),
        id: PlacementId,
        how: &StepTo,
    ) -> Result<Step, String> {
        let camera = &is.moment.camera;
        let ray = camera.ray(how.point, how.aspect);
        let ray = ray.ok_or("no camera sees anything there")?;
        let now = self.whereabouts(project, id, t)?.p;
        let from = how.from.unwrap_or(now);
        let round = |p: [f64; 3], on| Step {
            p: p.map(|x| (x * 1e6).round() / 1e6 + 0.0),
            on,
            from,
        };
        if let (Some(_), Some([.., back])) = (camera.flat, camera.axes())
            && back[1].abs() <= 0.1
        {
            let far = dot(subtract(from, ray.0), back) / dot(ray.1, back);
            return Ok(round(add(ray.0, ray.1.map(|x| x * far)), None));
        }

        let its = moved_with(project, scene, &[id]);
        let has_eyes = |id: &PlacementId| {
            let placement = project.placements.get(id);
            let entity = placement.and_then(|(_, is)| project.entities.get(&is.entity));
            entity.is_some_and(|entity| ["camera", "light"].contains(&&*entity.kind))
        };
        let goes = |on: &PlacementId| *on != id && !has_eyes(on) && !its.contains(on);
        let mut hits = self.hits(is, ray, camera.begins(ray.1));
        // Nobody stands on what looks down.
        hits.retain(|hit| goes(&hit.placement) && hit.normal[1] > -STEEP);
        let (mut ground, feet) = Ground::new(self, project, (scene, is), &[id]);
        let foot = feet.first().and_then(|(_, foot)| *foot);
        let foot = foot.unwrap_or_else(|| {
            let foot = Foot::of_point(now);
            let high = ground.under(&foot).filter(|_| has_eyes(&id));
            let usual = if has_eyes(&id) { EYES } else { 0.0 };
            let high = high.map_or(usual, |high| now[1] - high);
            Foot::of_point([now[0], now[1] - high, now[2]])
        });
        let off = subtract(now, foot.at);
        let Some(hit) = hits.get(how.nth.checked_rem(hits.len()).unwrap_or(0)) else {
            let last = subtract(from, off);
            let mut is = round(add(at_height(camera, ray, last), off), None);
            is.p[1] = from[1];
            return Ok(is);
        };
        let mut at = hit.at;
        if hit.normal[1] < STEEP {
            // Not into the wall.
            let aside = [0, 2].map(|i| hit.normal[i].abs() * foot.half[i / 2]);
            let way = unit([hit.normal[0], 0.0, hit.normal[2]]).unwrap_or_default();
            at = add(at, way.map(|x| x * (aside[0] + aside[1])));
        }
        Ok(round(add(at, off), Some(hit.placement)))
    }
}
