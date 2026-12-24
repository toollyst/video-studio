/// Why a disk did not do something, for people.
pub type Result<T> = std::result::Result<T, String>;

/// The only way to a disk. Paths begin inside the folder of the project and have `/` between
/// their parts. The folder itself is `""`.
pub trait Disk {
    /// What is in the folder. One that is not there is empty.
    ///
    /// # Errors
    /// When it cannot be read.
    fn list(&self) -> Result<Listing>;
    /// `None` when there is no such file.
    ///
    /// # Errors
    /// When it cannot be read.
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>>;
    /// Adds to the end of a file that is there.
    ///
    /// # Errors
    /// When it cannot be written, as with all below.
    fn append(&mut self, path: &str, bytes: &[u8]) -> Result<()>;
    /// Makes a file, and the folders it stands in.
    #[allow(clippy::missing_errors_doc)]
    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<()>;
    /// Puts a file in the place of another one, or where none was.
    #[allow(clippy::missing_errors_doc)]
    fn rename(&mut self, from: &str, to: &str) -> Result<()>;
    /// Does nothing when the file is gone already.
    #[allow(clippy::missing_errors_doc)]
    fn remove(&mut self, path: &str) -> Result<()>;
    /// Comes back when what was done to this file, or to the names in this folder, will be
    /// there after the power was gone.
    #[allow(clippy::missing_errors_doc)]
    fn sync(&mut self, path: &str) -> Result<()>;
}

/// What is in a folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// The files that can be records of a project.
    pub records: Vec<String>,
    /// Whether there is something else that people see.
    pub others: bool,
}

/// Which files are read. Hidden ones and `assets` never are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sort {
    Record,
    Other,
    /// Hidden, or left behind by a browser that stopped while it wrote one of ours.
    Nothing,
}

pub(crate) fn sort(path: &str) -> Sort {
    let ours = |path: &str| {
        let code = path.starts_with("entities/") && path.ends_with(".wgsl");
        path.ends_with(".json") || path.ends_with(".jsonl") || code
    };
    // `shots.jsonl.crswap`, and `shots.jsonl.1.crswap` when that is taken.
    let swapped = path.strip_suffix(".crswap");
    let swapped = swapped.map(|path| path.trim_end_matches(|c: char| c.is_ascii_digit()));
    if path.split('/').any(|part| part.starts_with('.')) {
        Sort::Nothing
    } else if path == "assets" || path.starts_with("assets/") {
        Sort::Other
    } else if swapped.is_some_and(|path| ours(path.trim_end_matches('.'))) {
        Sort::Nothing
    } else if ours(path) {
        Sort::Record
    } else {
        Sort::Other
    }
}
