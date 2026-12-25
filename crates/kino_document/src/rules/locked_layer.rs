//! V-16: a layer that is locked stays as it is, and between the same other ones. It can be let go,
//! or go away with everything that stands there.

use super::{Broken, Rule, Was, motion, stands, was};
use crate::change::Place;
use crate::field::{Field, object};
use crate::files::Project;
use crate::json::{Is, Json};
use crate::records::{Layer, Motion};

/// What has to be known later of how something moves: of every layer its id, and all of a locked
/// one. Without such a one it is nothing.
pub fn kept(motion: &Motion) -> Json {
    let layers = || motion.takes.iter().flat_map(|take| &take.layers);
    if !layers().any(|layer| layer.locked) {
        return Is::Object(Vec::new()).into();
    }
    let one = |layer: &Layer| match layer.locked {
        true => layer.write(),
        false => Is::Object(vec![("id".into(), layer.id.write())]).into(),
    };
    let all = Is::List(layers().map(one).collect()).into();
    Is::Object(vec![("layers".into(), all)]).into()
}

pub fn look(project: &Project, changed: &[Was], out: &mut Vec<Broken>) {
    for (at, before) in changed {
        let (Place::Motion(..) | Place::WithinMotion(..)) = *at else {
            continue;
        };
        let was = was(before.as_ref(), "layers").and_then(|all| all.is.list());
        let was = was.unwrap_or_default();
        if was.is_empty() || !project.has(stands(*at)) {
            continue;
        }
        let takes = motion(project, *at).map_or(&[][..], |motion| &motion.takes);
        let now: Vec<&Layer> = takes.iter().flat_map(|take| &take.layers).collect();
        let place = |id: Option<&Json>| now.iter().position(|one| Some(&one.id.write()) == id);
        for (n, locked) in was.iter().enumerate() {
            if locked.get("locked").is_none() {
                continue;
            }
            let here = place(locked.get("id"));
            let same = here.is_some_and(|here| {
                let mut others = was.iter().enumerate().filter(|(at, _)| *at != n);
                // Whatever is still there lies on the same side of it.
                let stays = others
                    .all(|(at, one)| place(one.get("id")).is_none_or(|is| (is < here) == (at < n)));
                stays && rest(now[here].write()) == rest(locked.clone())
            });
            if !same {
                let name = locked.get("name").or(locked.get("id"));
                let name = name.and_then(|name| name.is.text()).unwrap_or_default();
                let say = format!("the layer \"{name}\" of {} is locked", project.call(*at));
                let fix = "take its lock away first, by layer.set with \"locked\": false";
                out.push(Broken::new(Rule::LockedLayer, *at, Vec::new(), say, fix));
            }
        }
    }
}

/// All of a layer but its lock.
fn rest(layer: Json) -> Option<Vec<(String, Json)>> {
    let mut all = object(layer).ok()?;
    all.retain(|(name, _)| name != "locked");
    Some(all)
}
