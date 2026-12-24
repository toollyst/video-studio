//! V-11: no two shots of a film have the same number, and one that was taken out is never given
//! again. The same is true for the numbers of the script, once they are locked. Large and small
//! letters are the same.

use std::collections::{BTreeMap, BTreeSet};

use super::{Broken, Rule, Was, field, was};
use crate::change::Place;
use crate::files::Project;
use crate::id::{FilmId, ShotId};
use crate::json::Json;
use crate::scene_records::{Row, RowId};

/// With `only` just the shots with these numbers.
pub fn look(project: &Project, only: Option<&BTreeSet<(FilmId, String)>>, out: &mut Vec<Broken>) {
    let mut all: BTreeMap<(FilmId, String), Vec<ShotId>> = BTreeMap::new();
    for (id, (film, shot)) in &project.shots {
        let same = |(of, number): &(FilmId, String)| {
            of == film && number.eq_ignore_ascii_case(&shot.number)
        };
        if !shot.number.is_empty() && only.is_none_or(|only| only.iter().any(same)) {
            all.entry((*film, small(&shot.number)))
                .or_default()
                .push(*id);
        }
    }
    for ((film, number), shots) in &all {
        let retired = project.films.get(film).map(|film| &film.retired_numbers);
        let retired = |id| {
            let is = &project.shots[id].1.number;
            retired
                .is_some_and(|all| all.contains(is) || all.iter().any(|one| small(one) == *number))
        };
        for id in shots {
            let at = Place::Shot(*film, *id);
            let other = shots.iter().find(|other| *other != id);
            let who = format!("the shot {}", project.call(at));
            let say = match other {
                Some(other) => format!("{who} has the same number as {other}"),
                None if retired(id) => format!("{who} has a number that was taken out of the film"),
                None => continue,
            };
            let with = other
                .map(|id| Place::Shot(*film, *id))
                .into_iter()
                .collect();
            let fix = "give it another number with shot.setNumber";
            let broken = Broken::new(Rule::NumbersOnce, at, vec![field("number")], say, fix);
            out.push(Broken { with, ..broken });
        }
    }
}

/// The scenes of the script.
pub fn stories(project: &Project, out: &mut Vec<Broken>) {
    let mut all: BTreeMap<String, Vec<(Place, bool)>> = BTreeMap::new();
    for (id, (home, row)) in &project.rows {
        if let Row::StoryScene(row) = row
            && !row.number.is_empty()
        {
            let one = (Place::Row(*home, *id), row.locked);
            all.entry(small(&row.number)).or_default().push(one);
        }
    }
    for same in all.values().filter(|same| same.len() > 1) {
        for (at, _) in same.iter().filter(|(_, locked)| *locked) {
            let mut others = same.iter().map(|(at, _)| *at);
            let Some(other) = others.find(|other| other != at) else {
                continue;
            };
            let (id, with) = (at.id(), vec![other]);
            let say = format!(
                "the number of {id} is locked, and {} has it too",
                other.id()
            );
            let fix = "give the other one another number";
            let broken = Broken::new(Rule::NumbersOnce, *at, vec![field("number")], say, fix);
            out.push(Broken { with, ..broken });
        }
    }
}

/// Takes out of `all` what may be different now, and looks at that once more.
pub fn again(project: &Project, changed: &[Was], all: &mut Vec<Broken>) {
    let text = |json: &Json| json.is.text().map(small);
    let mut numbers = BTreeSet::new();
    let mut story = false;
    for (at, before) in changed {
        match *at {
            Place::Shot(film, id) => {
                let before = was(before.as_ref(), "number").and_then(text);
                let now = project.shots.get(&id).filter(|(is, _)| *is == film);
                let now = now.map(|(_, shot)| small(&shot.number));
                if before != now {
                    numbers.extend([before, now].into_iter().flatten().map(|is| (film, is)));
                }
            }
            Place::Film(id) => {
                let before = retired(before.as_ref());
                let now = project.films.get(&id).map(|film| &film.retired_numbers);
                let gone = before
                    .iter()
                    .filter(|is| now.is_none_or(|now| !now.contains(*is)));
                let new = now.into_iter().flatten().filter(|is| !before.contains(*is));
                numbers.extend(gone.chain(new).map(|is| (id, small(is))));
            }
            Place::Row(_, RowId::StoryScene(_)) => story = true,
            _ => {}
        }
    }
    all.retain(|one| match one.at {
        _ if one.rule != Rule::NumbersOnce => true,
        Place::Shot(film, id) => project.shots.get(&id).is_some_and(|(is, shot)| {
            *is == film && !numbers.contains(&(film, small(&shot.number)))
        }),
        _ => !story,
    });
    if !numbers.is_empty() {
        look(project, Some(&numbers), all);
    }
    if story {
        stories(project, all);
    }
}

/// A number that was taken out only comes back together with its shot.
pub fn given_back(project: &Project, changed: &[Was], out: &mut Vec<Broken>) {
    for (at, before) in changed {
        let Place::Film(id) = *at else { continue };
        let Some(film) = project.films.get(&id) else {
            continue;
        };
        for number in retired(before.as_ref()).difference(&film.retired_numbers) {
            let has = |(of, shot): &&(FilmId, crate::records::Shot)| {
                *of == id && shot.number.eq_ignore_ascii_case(number)
            };
            if !project.shots.values().any(|shot| has(&shot)) {
                let say = format!("the number {number} was taken out and would be free again");
                let path = vec![field("retiredNumbers")];
                let fix = "leave it in \"retiredNumbers\"";
                out.push(Broken::new(Rule::NumbersOnce, *at, path, say, fix));
            }
        }
    }
}

fn retired(film: Option<&Json>) -> BTreeSet<String> {
    let all = was(film, "retiredNumbers").and_then(|all| all.is.list());
    let all = all.unwrap_or_default().iter();
    kino_math::set(all.filter_map(|one| Some(one.is.text()?.to_string())))
}

fn small(number: impl AsRef<str>) -> String {
    number.as_ref().to_ascii_lowercase()
}
