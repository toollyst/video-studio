//! Which files belong to a record.
//!
//! A file is only there when something is in it. So a record says which ones it has: then one
//! that got lost is missed, and is not taken for an empty one.

use std::collections::BTreeSet;

use crate::change::{Change, Place, Step};
use crate::field::Field;
use crate::files::Project;

impl Project {
    /// What the records around these changes have to say about their files now. Each comes with
    /// whether it was there before. Only what the changes were about is looked at: what is said
    /// about a file that got lost stays until somebody makes a new one.
    #[must_use]
    pub fn say_files(&self, changed: &[(Place, bool)]) -> Vec<Change> {
        // The record that has a file, what that calls it, where it is, and whether one of the
        // changes left something in it.
        let mut files: Vec<Said> = Vec::new();
        for (at, before) in changed {
            let there = self.has(*at);
            if let Some((owner, name)) = owner(*at) {
                files.push((at.file(), !there, owner, name));
            }
            // A copy says what the other one has.
            if !before && there {
                for (name, path) in self.files_of(*at) {
                    files.push((path, true, *at, name));
                }
            }
        }
        // Each file once, and first that something is in it.
        kino_math::sort_by(&mut files, |a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
        files.dedup_by(|a, b| a.0 == b.0);
        for (path, gone, owner, name) in &mut files {
            *gone = *gone && !self.fills(*owner, *name, path);
        }
        self.say(files)
    }

    /// Says it in these files, which an older version wrote that did not. Only what is there is
    /// said. Gives the files that are different now.
    pub fn say_in(&mut self, old: &BTreeSet<String>) -> BTreeSet<String> {
        let mut changed = BTreeSet::new();
        if old.is_empty() {
            return changed;
        }
        let mut files: Vec<Said> = Vec::new();
        let mut last = String::new();
        for at in self.pointing() {
            let Some((owner, name)) = owner(at) else {
                continue;
            };
            let path = at.file();
            // Most stand in the same file as the one before.
            if path != last && old.contains(&owner.file()) {
                last.clone_from(&path);
                files.push((path, false, owner, name));
            }
        }
        for change in self.say(files) {
            let said = self.change(&change);
            debug_assert!(said.is_ok(), "{said:?}");
            changed.insert(change.at().file());
        }
        changed
    }

    /// The changes after which each owner says whether it has its file, where it does not yet.
    fn say(&self, files: Vec<Said>) -> Vec<Change> {
        let set = |at, field, to: &dyn Field| {
            let (path, to) = ([Step::Field(field)].into(), Some(to.write()));
            Change::Set { at, path, to }
        };
        let mut all = Vec::new();
        let mut names: Vec<(Place, BTreeSet<String>)> = Vec::new();
        for (_, gone, owner, name) in files {
            let Some(name) = name else {
                if self.moves(owner) == Some(gone) {
                    all.push(set(owner, "moves", &!gone));
                }
                continue;
            };
            let Some(has) = self.has_files(owner) else {
                continue;
            };
            let at = names.iter().rposition(|(at, _)| *at == owner);
            let at = at.unwrap_or_else(|| {
                names.push((owner, has.clone()));
                names.len() - 1
            });
            if gone {
                names[at].1.remove(name);
            } else {
                names[at].1.insert(name.into());
            }
        }
        for (owner, has) in names {
            if self.has_files(owner) != Some(&has) {
                all.push(set(owner, "has", &has));
            }
        }
        all
    }

    fn moves(&self, at: Place) -> Option<bool> {
        Some(match at {
            // In another scene it is another file.
            Place::Placement(of, id) => {
                let (stands, is) = self.placements.get(&id)?;
                (*stands == of).then_some(is.moves)?
            }
            Place::Within(_, id) => self.within.get(&id)?.1.moves,
            _ => return None,
        })
    }

    fn has_files(&self, at: Place) -> Option<&BTreeSet<String>> {
        Some(match at {
            Place::Project => &self.settings.has,
            Place::Entity(id) => &self.entities.get(&id)?.has,
            Place::Scene(id) => &self.scenes.get(&id)?.has,
            Place::Film(id) => &self.films.get(&id)?.has,
            _ => return None,
        })
    }

    /// The files that this record says it has, each with what it calls it.
    fn files_of(&self, at: Place) -> Vec<(Option<&str>, String)> {
        let motion = match at {
            Place::Placement(of, id) => Place::Motion(of, id),
            Place::Within(of, id) => Place::WithinMotion(of, id),
            _ => {
                let mut all = Vec::new();
                for name in self.has_files(at).into_iter().flatten() {
                    let path = match at {
                        Place::Entity(id) => format!("entities/{id}/{name}.jsonl"),
                        Place::Scene(id) => format!("scenes/{id}/{name}.jsonl"),
                        Place::Film(id) => format!("films/{id}/{name}.jsonl"),
                        _ => format!("{name}.jsonl"),
                    };
                    all.push((Some(name.as_str()), path));
                }
                return all;
            }
        };
        let moves = self.moves(at) == Some(true);
        moves.then(|| (None, motion.file())).into_iter().collect()
    }

    /// Whether something goes into this file.
    fn fills(&self, at: Place, name: Option<&str>, path: &str) -> bool {
        let known = match (at, name) {
            (Place::Placement(..) | Place::Within(..), _) => self.motion_of(at),
            (Place::Scene(id), Some("placements")) => {
                self.placements.values().any(|(of, _)| *of == id)
            }
            (Place::Entity(id), _) => self.within.values().any(|(of, _)| *of == id),
            (Place::Film(id), Some("shots")) => self.shots.values().any(|(of, _)| *of == id),
            (_, Some(name)) => self.rows.iter().any(|(id, (home, _))| {
                let file = id.kind().file.strip_suffix(".jsonl");
                home.place().unwrap_or(Place::Project) == at && file == Some(name)
            }),
            _ => false,
        };
        // Or what is in it cannot be read here.
        known
            || self.lines.contains_key(path)
            || self.held.iter().any(|one| one.file == path)
            || self.formats.newer.contains_key(path)
    }

    fn motion_of(&self, at: Place) -> bool {
        match at {
            Place::Placement(of, id) => self.motions.contains_key(&(of, id)),
            Place::Within(of, id) => self.within_motions.contains_key(&(of, id)),
            _ => false,
        }
    }

    /// The files that a record says it has and that are not there, each with what it calls it.
    pub(crate) fn lost(&self, at: Place) -> Vec<(Option<&str>, String)> {
        let mut all = self.files_of(at);
        all.retain(|(name, path)| !self.fills(at, *name, path));
        all
    }
}

/// A file, whether nothing is in it, the record that says that it is there, and what that calls
/// it. A motion has no name there.
type Said<'a> = (String, bool, Place, Option<&'a str>);

/// The record that says that the file is there in which this one is, and what it calls it.
pub(crate) fn owner(at: Place) -> Option<(Place, Option<&'static str>)> {
    Some(match at {
        Place::Motion(of, id) => (Place::Placement(of, id), None),
        Place::WithinMotion(of, id) => (Place::Within(of, id), None),
        Place::Placement(of, _) => (Place::Scene(of), Some("placements")),
        Place::Within(of, _) => (Place::Entity(of), Some("placements")),
        Place::Shot(of, _) => (Place::Film(of), Some("shots")),
        Place::Row(home, id) => {
            let name = id.kind().file.strip_suffix(".jsonl")?;
            (home.place().unwrap_or(Place::Project), Some(name))
        }
        _ => return None,
    })
}
