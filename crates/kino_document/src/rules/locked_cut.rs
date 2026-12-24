//! V-10: in a film whose cut is locked, the shots stay as the lock says.

use super::{Broken, Rule, Was, field, was};
use crate::change::Place;
use crate::field::Field;
use crate::files::Project;
use crate::json::{Is, Json};

/// What `what` of a lock can have in it, and the fields of a shot behind that.
const WHAT: [(&str, &[&str]); 5] = [
    ("order", &["order", "off"]),
    ("length", &["length"]),
    ("moment", &["skip"]),
    ("speed", &[]),
    ("camera", &["camera"]),
];

pub fn look(project: &Project, changed: &[Was], out: &mut Vec<Broken>) {
    let lock = |film| {
        let mut all = changed.iter();
        match all.find(|(at, _)| *at == Place::Film(film)) {
            Some((_, before)) => was(before.as_ref(), "lock").cloned(),
            None => project.films.get(&film)?.lock.as_ref().map(Field::write),
        }
    };
    for (at, before) in changed {
        let Place::Shot(film, _) = *at else { continue };
        let Some(lock) = lock(film) else { continue };
        let what = was(Some(&lock), "what").and_then(|what| what.is.list());
        let what: Vec<&str> = what
            .unwrap_or_default()
            .iter()
            .filter_map(|w| w.is.text())
            .collect();
        let now = project.record(at);
        let (before, now) = (before.as_ref(), now.as_ref());
        for (name, fields) in WHAT {
            // `lengths` is `length`.
            if !what.is_empty() && !what.iter().any(|word| word.trim_end_matches('s') == name) {
                continue;
            }
            let differs = fields
                .iter()
                .find(|name| was(before, name) != was(now, name));
            let comes = name == "order" && (before.is_none() || now.is_none());
            let time = match name {
                "moment" => spans(before, &["u", "t"]) != spans(now, &["u", "t"]),
                "speed" => {
                    let all = ["u", "rate", "to", "len"];
                    spans(before, &all) != spans(now, &all)
                }
                _ => false,
            };
            let there = before.is_some() && now.is_some();
            if comes || (there && (differs.is_some() || time)) {
                let film = project.call(Place::Film(film));
                let why = if comes {
                    "which shots it has".into()
                } else {
                    format!("the {name}")
                };
                let say = format!("the cut of {film} is locked, and {why} would change");
                let path = differs.and_then(|is| crate::records::NAMES.iter().find(|n| *n == is));
                let path = path.map(|name| field(name)).into_iter().collect();
                let fix = "take the \"lock\" of the film out first, or work on a copy of the film";
                out.push(Broken::new(Rule::LockedCut, *at, path, say, fix));
                break;
            }
        }
    }
}

/// These fields of every piece of `time`. The usual one begins with the scene.
fn spans(shot: Option<&Json>, names: &[&str]) -> Vec<Vec<Option<Json>>> {
    let usual = crate::records::usual_time().write();
    let time = was(shot, "time").unwrap_or(&usual);
    let all = match &time.is {
        Is::List(all) => &all[..],
        _ => &[],
    };
    let of = |span: &Json| names.iter().map(|name| span.get(name).cloned()).collect();
    all.iter().map(of).collect()
}
