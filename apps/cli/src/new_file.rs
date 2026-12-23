//! A file that is whole or not there.

use std::fs::{self, File};
use std::path::{Path, PathBuf};

/// First next to its place, and there under its name when it is whole. Whoever finds the file
/// finds all of it, even when this program was stopped on the way. When it is dropped before
/// that, nothing stays.
pub struct NewFile {
    pub beside: PathBuf,
    to: PathBuf,
}

impl NewFile {
    pub fn create(to: &Path) -> Result<(Self, File), String> {
        let mut beside = to.as_os_str().to_owned();
        // Two programs may write into the same folder.
        beside.push(format!(".{}.new", std::process::id()));
        let (beside, to) = (beside.into(), to.into());
        let file = File::create(&beside).map_err(|e| e.to_string())?;
        Ok((Self { beside, to }, file))
    }

    pub fn commit(self, file: File) -> Result<(), String> {
        // Without this, a computer that loses its power can leave an empty file under the name.
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        fs::rename(&self.beside, &self.to).map_err(|e| e.to_string())
    }
}

impl Drop for NewFile {
    fn drop(&mut self) {
        // Under its name it is not there any more. If this fails, what is wrong is said already.
        let _ = fs::remove_file(&self.beside);
    }
}
