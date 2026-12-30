//! V-07: the light that colors the sky is a sun that stands in the same scene.

use super::{Broken, Rule, field};
use crate::change::Place;
use crate::files::Project;
use crate::records::{Body, Entity};

fn has_sun(entity: &Entity) -> bool {
    let mut all = entity.parts.values();
    all.any(|part| matches!(part.body, Body::Sun(_)))
}

pub fn look(project: &Project, at: Place, out: &mut Vec<Broken>) {
    let Place::Scene(scene) = at else { return };
    let sun = project.scenes.get(&scene).and_then(|scene| scene.sky.sun);
    let Some((stands_in, is)) = sun.and_then(|id| project.placements.get(&id)) else {
        return;
    };
    let name = || project.call(Place::Placement(*stands_in, is.id));
    let why = if *stands_in != scene {
        "stands in another scene"
    } else {
        match project.entities.get(&is.entity) {
            Some(entity) if !has_sun(entity) => "is not a sun",
            _ => return,
        }
    };
    let say = format!(
        "the sun of the sky of {} is {}, which {why}",
        project.call(at),
        name()
    );
    let fix = "choose a sun that stands in this scene, or none";
    let path = vec![field("sky"), field("sun")];
    // Nothing reads it yet, so nothing stops.
    out.push(Broken::new(Rule::Sun, at, path, say, fix));
}
