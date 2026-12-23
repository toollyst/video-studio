use std::collections::BTreeMap;

use kino_document::Files;

use crate::disk::{Disk, Listing, Result, Sort, sort};

/// A folder that is only in memory, and a list of what was done to it. The browser does the
/// same to a real one, and the tests stop in the middle of it.
#[derive(Clone, Debug, Default)]
pub struct Memory {
    files: Files,
    writes: Vec<Write>,
}

/// One thing that was done to a disk, see [`Disk`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Write {
    Append { path: String, bytes: Vec<u8> },
    Write { path: String, bytes: Vec<u8> },
    Rename { from: String, to: String },
    Remove { path: String },
    Sync { path: String },
}

impl Memory {
    /// A folder with these files.
    #[must_use]
    pub fn new(files: Files) -> Self {
        let writes = Vec::new();
        Self { files, writes }
    }

    /// What was done since the last time, in that order.
    pub fn take_writes(&mut self) -> Vec<Write> {
        std::mem::take(&mut self.writes)
    }
}

impl Disk for Memory {
    fn list(&self) -> Result<Listing> {
        let of = |wanted| self.files.keys().filter(move |path| sort(path) == wanted);
        Ok(Listing {
            records: of(Sort::Record).cloned().collect(),
            others: of(Sort::Other).next().is_some(),
        })
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        Ok(self.files.get(path).cloned())
    }

    fn append(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let file = self.files.get_mut(path);
        file.ok_or_else(|| gone(path))?.extend(bytes);
        let (path, bytes) = (path.into(), bytes.into());
        self.writes.push(Write::Append { path, bytes });
        Ok(())
    }

    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        self.files.insert(path.into(), bytes.into());
        let (path, bytes) = (path.into(), bytes.into());
        self.writes.push(Write::Write { path, bytes });
        Ok(())
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<()> {
        let bytes = self.files.remove(from).ok_or_else(|| gone(from))?;
        self.files.insert(to.into(), bytes);
        let (from, to) = (from.into(), to.into());
        self.writes.push(Write::Rename { from, to });
        Ok(())
    }

    fn remove(&mut self, path: &str) -> Result<()> {
        self.files.remove(path);
        self.writes.push(Write::Remove { path: path.into() });
        Ok(())
    }

    fn sync(&mut self, path: &str) -> Result<()> {
        self.writes.push(Write::Sync { path: path.into() });
        Ok(())
    }
}

/// The files as they are now, by path.
impl From<Memory> for BTreeMap<String, Vec<u8>> {
    fn from(disk: Memory) -> Self {
        disk.files
    }
}

fn gone(path: &str) -> String {
    format!("{path}: this file is gone")
}
