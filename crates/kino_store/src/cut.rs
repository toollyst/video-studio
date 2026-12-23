//! What is left of a folder when the power goes. What was synced is there. Of everything else
//! any part can be missing, whatever came before or after it.

use std::collections::BTreeMap;

use kino_document::Files;

use crate::memory::Write;
use crate::tests::Dice;

/// What was synced, and pieces that may not be there yet.
#[derive(Clone, Default)]
struct Content {
    kept: Vec<u8>,
    loose: Vec<Vec<u8>>,
}

/// Folders are `None`. Files are numbers in `contents`.
type Names = BTreeMap<String, Option<usize>>;

/// Something done to a name: it is this now, or gone, and another name went away with it.
#[derive(Clone)]
struct Named {
    name: String,
    is: Option<Option<usize>>,
    instead_of: Option<String>,
}

#[derive(Clone, Default)]
pub struct Computer {
    contents: Vec<Content>,
    kept: Names,
    now: Names,
    loose: Vec<Named>,
}

fn folders_of(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').map(|(at, _)| &path[..at])
}

fn apply(names: &mut Names, new: Named) {
    new.instead_of.map(|old| names.remove(&old));
    match new.is {
        Some(is) => names.insert(new.name, is),
        None => names.remove(&new.name),
    };
}

impl Computer {
    /// One on which all of this is synced.
    pub fn new(files: &Files) -> Self {
        let mut new = Self::default();
        for (path, bytes) in files {
            let (kept, loose) = (bytes.clone(), Vec::new());
            new.put(None, path, new.contents.len());
            new.contents.push(Content { kept, loose });
        }
        new.loose.clear();
        new.kept = new.now.clone();
        new
    }

    fn name(&mut self, instead_of: Option<&str>, name: &str, is: Option<Option<usize>>) {
        let (name, instead_of) = (name.into(), instead_of.map(String::from));
        let new = Named {
            name,
            is,
            instead_of,
        };
        apply(&mut self.now, new.clone());
        self.loose.push(new);
    }

    fn put(&mut self, from: Option<&str>, to: &str, file: usize) {
        for folder in folders_of(to) {
            if !self.now.contains_key(folder) {
                self.name(None, folder, Some(None));
            }
        }
        self.name(from, to, Some(Some(file)));
    }

    pub fn write(&mut self, write: &Write) {
        let file = |path: &str| self.now.get(path).copied().flatten();
        match write {
            Write::Append { path, bytes } => {
                let file = file(path).unwrap();
                self.contents[file].loose.push(bytes.clone());
            }
            Write::Write { path, bytes } => {
                let (kept, loose) = (Vec::new(), vec![bytes.clone()]);
                self.contents.push(Content { kept, loose });
                self.put(None, path, self.contents.len() - 1);
            }
            Write::Rename { from, to } => self.put(Some(from), to, file(from).unwrap()),
            Write::Remove { path } => self.name(None, path, None),
            Write::Sync { path } => {
                if let Some(file) = file(path) {
                    let Content { kept, loose } = &mut self.contents[file];
                    kept.extend(loose.drain(..).flatten());
                    return;
                }
                for new in std::mem::take(&mut self.loose) {
                    if folders_of(&new.name).last().unwrap_or_default() == path {
                        apply(&mut self.kept, new);
                    } else {
                        self.loose.push(new);
                    }
                }
            }
        }
    }

    /// The folder after the power went while `next` was being done.
    pub fn cut(mut self, next: &Write, dice: &mut Dice) -> Files {
        if dice.below(4) == 0 {
            return self.cut_in_a_browser(next, dice);
        }
        let mut next = next.clone();
        if let Write::Append { bytes, .. } | Write::Write { bytes, .. } = &mut next {
            bytes.truncate(dice.below(bytes.len() + 1));
        }
        // One that did not come back promised nothing.
        if !matches!(next, Write::Sync { .. }) {
            self.write(&next);
        }
        for new in std::mem::take(&mut self.loose) {
            if dice.below(2) == 0 {
                apply(&mut self.kept, new);
            }
        }
        let there = |path: &str| folders_of(path).all(|folder| self.kept.contains_key(folder));
        let files = self.kept.iter().filter(|(path, _)| there(path));
        let files = files.filter_map(|(path, file)| Some((path, (*file)?)));
        let left = files.map(|(path, file)| (path.clone(), self.contents[file].left(dice)));
        left.collect()
    }

    /// There everything before is done, and a new file begins empty.
    fn cut_in_a_browser(mut self, next: &Write, dice: &mut Dice) -> Files {
        let empty = match next {
            Write::Rename { to, .. } if !self.now.contains_key(to) => Some(to),
            _ => None,
        };
        if empty.is_none() && dice.below(2) == 0 {
            self.write(next);
        }
        let files = self.now.iter().filter_map(|(path, file)| {
            let Content { kept, loose } = &self.contents[(*file)?];
            Some((path.clone(), [kept.clone(), loose.concat()].concat()))
        });
        let mut files: Files = files.collect();
        // It holds this only in memory.
        files.remove(crate::journal::NEW);
        files.extend(empty.map(|path| (path.clone(), Vec::new())));
        files
    }
}

impl Content {
    fn left(&self, dice: &mut Dice) -> Vec<u8> {
        let mut bytes = self.kept.clone();
        for piece in &self.loose {
            for part in piece.chunks(4096.min(piece.len() / 3 + 1)) {
                match dice.below(4) {
                    0 => bytes.extend(part.iter().map(|_| 0)),
                    1 => bytes.extend(part.iter().map(|_| dice.next() as u8)),
                    _ => bytes.extend(part),
                }
            }
        }
        if dice.below(2) == 0 {
            let loose = bytes.len() - self.kept.len();
            bytes.truncate(self.kept.len() + dice.below(loose + 1));
        }
        bytes
    }
}
