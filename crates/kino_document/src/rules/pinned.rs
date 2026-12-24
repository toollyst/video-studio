//! V-03: what is pinned stays as it is, and so does how it moves. It can be let go, and its
//! name can change.

use super::{Broken, Rule, Was, stands, was};
use crate::change::Place;
use crate::files::Project;
use crate::json::{Is, Json};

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
        let other = match *at {
            Place::Placement(..) | Place::Within(..) => {
                if !before.as_ref().is_some_and(pinned) {
                    continue;
                }
                let rest = |json: Option<&Json>| match json.map(|json| &json.is) {
                    Some(Is::Object(all)) => {
                        let free = |name: &str| ["pinned", "label"].contains(&name);
                        let all = all.iter().filter(|(name, _)| !free(name));
                        Some(all.cloned().collect::<Vec<_>>())
                    }
                    _ => None,
                };
                rest(before.as_ref()) != rest(project.record(at).as_ref())
            }
            Place::Motion(..) | Place::WithinMotion(..) => own(stands(*at)),
            _ => false,
        };
        if other {
            let say = format!("{} is pinned", project.call(*at));
            let fix = "let it go first, by taking out its \"pinned\"";
            out.push(Broken::new(Rule::Pinned, *at, Vec::new(), say, fix));
        }
    }
}
