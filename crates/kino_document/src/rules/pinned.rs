//! V-03: what is pinned stays as it is, and so does how it moves, also in one shot alone. It can
//! be let go, and its name and its place in the list can change. It goes away with the entity it is, or with its scene.
//!
//! This looks at what a command has changed, whichever it was. So there is no field and no new
//! command that could go around it.

use super::{Broken, Rule, Was, stands, was};
use crate::change::Place;
use crate::files::Project;
use crate::id::{EntityId, PlacementId};
use crate::json::{Is, Json};
use crate::records::Shot;
use crate::scene_records::Override;

pub fn look(project: &Project, changed: &[Was], out: &mut Vec<Broken>) {
    let pinned = |is: &Json| was(Some(is), "pinned").is_some_and(|is| is.is == Is::Bool(true));
    let own = |place: Place| {
        let mut all = changed.iter();
        let before = all
            .find(|(at, _)| *at == place)
            .map(|(_, before)| before.as_ref());
        match before {
            Some(before) => before.is_some_and(pinned),
            None => project.record(&place).as_ref().is_some_and(pinned),
        }
    };
    for (at, before) in changed {
        // Whoever takes away what it is made of, or where it stands, wants that.
        if !project.has(*at) && !is_wanted(project, *at, changed) {
            continue;
        }
        let (mut at, mut other) = (*at, false);
        match at {
            Place::Placement(..) | Place::Within(..) => {
                if !before.as_ref().is_some_and(pinned) {
                    continue;
                }
                let rest = |json: Option<&Json>| match json.map(|json| &json.is) {
                    Some(Is::Object(all)) => {
                        let free = |name: &str| ["pinned", "label", "order"].contains(&name);
                        let all = all.iter().filter(|(name, _)| !free(name));
                        Some(all.cloned().collect::<Vec<_>>())
                    }
                    _ => None,
                };
                other = rest(before.as_ref()) != rest(project.record(&at).as_ref());
            }
            Place::Motion(..) | Place::WithinMotion(..) => {
                at = stands(at);
                other = own(at);
            }
            Place::Shot(film, id) => {
                let now = project.shots.get(&id).filter(|(of, _)| *of == film);
                let was = before.clone().and_then(|before| before.to::<Shot>().ok());
                if let (Some(was), Some((_, now))) = (was, now)
                    && let Some(one) = not_the_same(&was, now, |id| {
                        let scene = project.placements.get(&id).map(|(scene, _)| *scene);
                        scene.is_some_and(|scene| own(Place::Placement(scene, id)))
                    })
                {
                    at = Place::Placement(project.placements[&one].0, one);
                    other = true;
                }
            }
            _ => {}
        }
        if other {
            let say = format!("{} is pinned", called(project, at, changed));
            let fix = "it stays like that until somebody lets it go";
            out.push(Broken::new(Rule::Pinned, at, Vec::new(), say, fix));
        }
    }
}

/// What it is called. Of what is gone only what was there before says that.
fn called(project: &Project, at: Place, changed: &[Was]) -> String {
    if project.has(at) {
        return project.call(at);
    }
    let its = changed.iter().find(|(one, _)| *one == at);
    let before = its.and_then(|(_, before)| before.as_ref());
    let text = |name| before?.get(name)?.is.text().map(str::to_string);
    let entity = text("entity").and_then(|id| EntityId::parse(&id));
    let own = || Some(project.entities.get(&entity?)?.name.clone());
    match text("label").filter(|label| !label.is_empty()).or_else(own) {
        Some(name) => format!("\"{name}\" ({})", at.id()),
        None => project.call(at),
    }
}

/// Whether something that is gone was meant itself, and not what it is or where it stands.
fn is_wanted(project: &Project, at: Place, changed: &[Was]) -> bool {
    let entity = |at: Place| {
        let mut all = changed.iter().filter(|(one, _)| *one == at);
        let before = all.next().and_then(|(_, before)| before.as_ref());
        before
            .and_then(|is| is.get("entity"))
            .map(|is| is.is.clone())
    };
    match at {
        Place::Placement(scene, _) | Place::Motion(scene, _) => {
            let of = entity(stands(at));
            let has = |of: &Is| {
                let id = of.text().and_then(EntityId::parse);
                id.is_some_and(|id| project.entities.contains_key(&id))
            };
            project.scenes.contains_key(&scene) && of.is_none_or(|of| has(&of))
        }
        Place::Within(of, _) | Place::WithinMotion(of, _) => project.entities.contains_key(&of),
        _ => true,
    }
}

/// The first of those that count which a shot changes in another way than before.
fn not_the_same(
    was: &Shot,
    now: &Shot,
    counts: impl Fn(PlacementId) -> bool,
) -> Option<PlacementId> {
    if was.changes == now.changes {
        return None;
    }
    let of = |one: &Override| one.on.as_ref().and_then(|on| on.placement);
    let all = was.changes.iter().chain(&now.changes).filter_map(of);
    let mut all = all.filter(|id| {
        let [was, now] = [was, now].map(|shot| {
            let own = shot.changes.iter().filter(|one| of(one) == Some(*id));
            own.collect::<Vec<_>>()
        });
        was != now
    });
    all.find(|id| counts(*id))
}
