//! V-08: a shot has a length, begins at a moment of its scene, and is taken with a camera that
//! stands there. One without a camera is fine.

use super::{Broken, Rule, field, seconds, way};
use crate::change::{Place, Step};
use crate::files::Project;

pub fn look(project: &Project, at: Place, out: &mut Vec<Broken>) {
    let Place::Shot(_, id) = at else { return };
    let Some((_, shot)) = project.shots.get(&id) else {
        return;
    };
    let mut say = |path: Vec<Step>, why: &str, fix: &str| {
        let say = format!("the shot {} {why}", project.call(at));
        out.push(Broken::new(Rule::Shot, at, path, say, fix).stops(true));
    };
    if shot.length.flicks() <= 0 {
        let why = format!("has the length {}", seconds(shot.length));
        say(vec![field("length")], &why, "give it a length above 0");
    }
    let first = |name| way(&[], name, &[0]);
    match shot.time.first() {
        None => {
            let why = "does not say from which moment of its scene it goes on";
            say(
                vec![field("time")],
                why,
                "put {\"u\":0,\"t\":0} into its \"time\"",
            );
        }
        Some(span) if span.u.flicks() != 0 => {
            let why = "has a first piece of \"time\" that does not begin at 0";
            say(
                first("time.#.u"),
                why,
                "set the \"u\" of the first piece to 0",
            );
        }
        Some(span) if span.t.is_none() => {
            let why = "has a first piece of \"time\" without a moment of the scene";
            say(first("time.#.t"), why, "set the \"t\" of the first piece");
        }
        _ => {}
    }
    for (i, two) in shot.time.windows(2).enumerate() {
        if two[1].u <= two[0].u {
            let why = "has pieces of \"time\" that do not follow each other";
            let fix = "let every \"u\" be larger than the one before it";
            say(way(&[], "time.#.u", &[i + 1]), why, fix);
        }
    }
    let camera = shot.camera.filter(|_| shot.kind == "live");
    let Some((stands_in, is)) = camera.and_then(|id| project.placements.get(&id)) else {
        return;
    };
    let entity = project.entities.get(&is.entity);
    // Without a scene, or with one that is gone, it stands in no other.
    let there = shot
        .scene
        .is_some_and(|scene| project.has(Place::Scene(scene)));
    let why = if there && Some(*stands_in) != shot.scene {
        "is taken with a camera that stands in another scene"
    } else if entity.is_some_and(|entity| entity.camera().is_none()) {
        "is taken with something that is not a camera"
    } else {
        return;
    };
    say(
        vec![field("camera")],
        why,
        "choose a camera of its scene, or none",
    );
}
