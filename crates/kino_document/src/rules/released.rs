//! V-13: a release, a named edition and a result that is kept stay as they are, and whoever
//! holds on to a release finds it.

use std::collections::{BTreeMap, BTreeSet};

use super::{Broken, Rule, Was, field, placed, way};
use crate::change::{Place, Step};
use crate::files::Project;
use crate::id::EntityId;
use crate::json::{Is, Json};
use crate::scene_records::{Release, RowId};

const TWICE: &str = "has two releases with the same number";
const OWN: &str = "give it a number of its own, from 1 on";

pub fn look(project: &Project, at: Place, out: &mut Vec<Broken>) {
    let mut say = |path: Vec<Step>, say: String, fix: &str, stops| {
        let say = format!("{} {say}", project.call(at));
        out.push(Broken::new(Rule::Released, at, path, say, fix).stops(stops));
    };
    let mut own = |all: &[Release]| {
        let mut seen = BTreeSet::new();
        for (i, one) in all.iter().enumerate() {
            let why = if one.number < 1 {
                "has a release below 1"
            } else if !seen.insert(one.number) {
                TWICE
            } else {
                continue;
            };
            let path = way(&[], "releases.#.number", &[i]);
            say(path, why.into(), OWN, false);
        }
    };
    match at {
        Place::Location(id) if let Some(location) = project.locations.get(&id) => {
            own(&location.releases);
        }
        Place::Entity(id) if let Some(entity) = project.entities.get(&id) => {
            own(&entity.releases);
        }
        _ => {}
    }

    const FIX: &str = "choose a release that is there, or none";
    // One that is gone altogether is another rule.
    let none = |id: EntityId, number: i64| {
        let entity = project.entities.get(&id);
        entity.is_some_and(|entity| entity.releases.iter().all(|one| one.number != number))
    };
    let of = |id: EntityId, number: i64| {
        let name = project.name(Place::Entity(id));
        format!("holds on to release {number} of {name}, which is not there")
    };
    match at {
        Place::Placement(..) | Place::Within(..) => {
            let is = placed(project, at);
            if let Some((is, number)) = is.and_then(|is| Some((is, is.release?)))
                && none(is.entity, number)
            {
                say(vec![field("release")], of(is.entity, number), FIX, true);
            }
        }
        Place::Entity(id) if let Some(entity) = project.entities.get(&id) => {
            for (i, one) in entity.wearing.iter().enumerate() {
                if let Some(number) = one.release.filter(|number| none(one.entity, *number)) {
                    let path = way(&[], "wearing.#.release", &[i]);
                    say(path, of(one.entity, number), FIX, false);
                }
            }
        }
        Place::Shot(_, id) if let Some((_, shot)) = project.shots.get(&id) => {
            for (i, pin) in shot.pins.iter().enumerate() {
                let path = || way(&[], "pins.#.release", &[i]);
                let placed = pin.of.as_ref().and_then(|of| {
                    let placed = of.placement.and_then(|id| project.placements.get(&id));
                    placed.map(|(_, is)| is.entity).or(of.entity)
                });
                if let Some(id) = placed.filter(|id| none(*id, pin.release)) {
                    say(path(), of(id, pin.release), FIX, false);
                }
                let location = pin.location.and_then(|id| project.locations.get(&id));
                let none = |is: &&crate::records::Location| {
                    is.releases.iter().all(|one| one.number != pin.release)
                };
                if let Some(is) = location.filter(none) {
                    let (number, name) = (pin.release, &is.name);
                    let why =
                        format!("holds on to release {number} of \"{name}\", which is not there");
                    say(path(), why, FIX, false);
                }
            }
        }
        _ => {}
    }
}

/// What must stay as it was.
pub fn changed(project: &Project, changed: &[Was], out: &mut Vec<Broken>) {
    for (at, before) in changed {
        let Some(before) = before else { continue };
        let now = project.record(at);
        let mut say = |path, why: &str, fix: &str| {
            let say = format!("{} {why}", project.call(*at));
            out.push(Broken::new(Rule::Released, *at, path, say, fix));
        };
        match at {
            // All of it can go, when nobody needs it.
            Place::Entity(_) | Place::Location(_) if let Some(now) = &now => {
                let all = |json: &Json| {
                    let all = json.get("releases").cloned();
                    let all = all.and_then(|all| all.to::<Vec<Release>>().ok());
                    let mut by_number: BTreeMap<i64, Vec<Release>> = BTreeMap::new();
                    for one in all.unwrap_or_default() {
                        let (number, note) = (one.number, String::new());
                        let same = by_number.entry(number).or_default();
                        same.push(Release { note, ..one });
                    }
                    by_number
                };
                let (before, after) = (all(before), all(now));
                for (number, one) in &before {
                    let same = after.get(number);
                    // Those that are wrong themselves can be repaired.
                    if *number < 1 || one.len() > 1 || same == Some(one) {
                        continue;
                    }
                    let (why, fix) = if same.is_some_and(|same| same.contains(&one[0])) {
                        (TWICE, OWN)
                    } else {
                        let why = "has a release that would change or go away";
                        (why, "make a new release instead")
                    };
                    say(vec![field("releases")], why, fix);
                }
            }
            Place::Row(_, RowId::Edition(_)) => {
                let why = "is a named edition, and nothing in it can change";
                say(Vec::new(), why, "make a new edition instead");
            }
            Place::Row(_, RowId::Calculated(_)) => {
                let kept = before.get("keep").is_some_and(|is| is.is == Is::Bool(true));
                let rest = |json| rest(json, &["keep", "stars", "fixes"]);
                if kept && now.as_ref().map(rest) != Some(rest(before)) {
                    let why = "is a result that is kept";
                    say(Vec::new(), why, "take out its \"keep\" first");
                }
            }
            _ => {}
        }
    }
}

/// A group without these fields.
fn rest(json: &Json, without: &[&str]) -> Vec<(String, Json)> {
    let Is::Object(all) = &json.is else {
        return Vec::new();
    };
    let all = all.iter().filter(|(name, _)| !without.contains(&&**name));
    all.cloned().collect()
}
