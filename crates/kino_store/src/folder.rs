use std::fs::{self, File, OpenOptions};
use std::io::{Error, ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::disk::{Disk, Listing, Result, Sort, sort};

/// A real folder on the disk of this computer.
#[derive(Clone, Debug)]
pub struct Folder {
    root: PathBuf,
}

impl Folder {
    /// The folder does not have to be there.
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self { root: root.into() }
    }

    fn at(&self, path: &str) -> PathBuf {
        if path.is_empty() {
            self.root.clone()
        } else {
            self.root.join(path)
        }
    }

    /// A file that is no record of the project, like the ones in `assets/`.
    ///
    /// # Errors
    /// When it is there and cannot be read.
    pub fn asset(&self, path: &str) -> Result<Option<Vec<u8>>> {
        self.read(path)
    }

    /// So many bytes of such a file from there on, or fewer where it ends.
    ///
    /// # Errors
    /// When it is there and cannot be read.
    pub fn part(&self, path: &str, from: u64, count: u64) -> Result<Option<Vec<u8>>> {
        let path = self.at(path);
        let mut bytes = Vec::new();
        let read = File::open(&path).and_then(|mut file| {
            file.seek(SeekFrom::Start(from))?;
            file.take(count).read_to_end(&mut bytes)
        });
        match read {
            Ok(_) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(why(&path, &e)),
        }
    }

    /// How many bytes such a file has.
    #[must_use]
    pub fn size(&self, path: &str) -> Option<u64> {
        fs::metadata(self.at(path)).ok().map(|is| is.len())
    }

    /// Keeps such a file. It is on the disk when this returns, and it is either whole or not
    /// there. One that is there already stays, unless something else is in it by now: its name
    /// says what has to be, and a disk can spoil it.
    ///
    /// # Errors
    /// When it cannot be written.
    pub fn put_asset(&self, path: &str, bytes: &[u8]) -> Result<()> {
        let whole = self.at(path);
        if fs::read(&whole).is_ok_and(|there| there == bytes) {
            return Ok(());
        }
        let new = self.at(&format!("{path}.new"));
        let put = || {
            self.make_folder_of(&whole)?;
            fs::write(&new, bytes)?;
            sync(&new)?;
            put_in_place(&new, &whole)?;
            // The folders on the way can be new too.
            let mut above = whole.ancestors().skip(1);
            above
                .by_ref()
                .take_while(|above| **above != self.root)
                .try_for_each(sync)?;
            sync(&self.root)
        };
        put().map_err(|e| why(&whole, &e))
    }

    /// Makes the folder a file stands in. The store waits for the names inside the project, but
    /// it knows nothing of those above.
    fn make_folder_of(&self, path: &Path) -> std::io::Result<()> {
        if !self.root.is_dir() {
            let root = std::path::absolute(&self.root)?;
            let new: Vec<_> = root
                .ancestors()
                .take_while(|above| !above.is_dir())
                .collect();
            fs::create_dir_all(&root)?;
            for above in new.iter().filter_map(|folder| folder.parent()) {
                sync(above)?;
            }
        }
        fs::create_dir_all(path.parent().unwrap_or(path))
    }

    fn list_in(&self, inside: &str, listing: &mut Listing) -> Result<()> {
        let folder = self.at(inside);
        let entries = match fs::read_dir(&folder) {
            Err(e) if e.kind() == ErrorKind::NotFound && inside.is_empty() => return Ok(()),
            entries => entries.map_err(|e| why(&folder, &e))?,
        };
        for entry in entries {
            let entry = entry.map_err(|e| why(&folder, &e))?;
            let path = entry.path();
            // A name that is not text cannot be one of ours.
            let Some(name) = entry.file_name().to_str().map(String::from) else {
                listing.others = true;
                continue;
            };
            let name = if inside.is_empty() {
                name
            } else {
                format!("{inside}/{name}")
            };
            let sort = sort(&name);
            if sort == Sort::Nothing {
                continue;
            }
            // This does not follow links, so that a link to a folder is not walked through.
            if name != "assets" && entry.file_type().map_err(|e| why(&path, &e))?.is_dir() {
                self.list_in(&name, listing)?;
            } else if sort == Sort::Record && !path.is_dir() {
                listing.records.push(name);
            } else {
                listing.others = true;
            }
        }
        Ok(())
    }
}

impl Disk for Folder {
    fn list(&self) -> Result<Listing> {
        let mut listing = Listing::default();
        self.list_in("", &mut listing)?;
        Ok(listing)
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        let path = self.at(path);
        match fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(why(&path, &e)),
        }
    }

    fn append(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let path = self.at(path);
        let file = OpenOptions::new().append(true).open(&path);
        file.and_then(|mut file| file.write_all(bytes))
            .map_err(|e| why(&path, &e))
    }

    fn write(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let path = self.at(path);
        self.make_folder_of(&path)
            .and_then(|()| fs::write(&path, bytes))
            .map_err(|e| why(&path, &e))
    }

    fn rename(&mut self, from: &str, to: &str) -> Result<()> {
        let (from, to) = (self.at(from), self.at(to));
        self.make_folder_of(&to)
            .and_then(|()| put_in_place(&from, &to))
            .map_err(|e| why(&to, &e))
    }

    fn remove(&mut self, path: &str) -> Result<()> {
        let path = self.at(path);
        // Only moving a file can be waited for there.
        #[cfg(windows)]
        let removed = put_in_place(&path, &self.at(crate::journal::NEW));
        #[cfg(not(windows))]
        let removed = fs::remove_file(&path);
        match removed {
            Err(e) if e.kind() != ErrorKind::NotFound => Err(why(&path, &e)),
            _ => Ok(()),
        }
    }

    fn sync(&mut self, path: &str) -> Result<()> {
        let path = self.at(path);
        sync(&path).map_err(|e| why(&path, &e))
    }
}

fn sync(path: &Path) -> std::io::Result<()> {
    // There a folder is not a file that could be opened. Moving a file waits by itself.
    if cfg!(windows) && path.is_dir() {
        return Ok(());
    }
    // Windows only does it for a file that may be written.
    let file = if cfg!(windows) {
        OpenOptions::new().write(true).open(path)?
    } else {
        File::open(path)?
    };
    file.sync_all()
}

#[cfg(not(windows))]
fn put_in_place(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::rename(from, to)
}

/// As the standard library does it, but it only comes back when the disk has it.
#[cfg(windows)]
#[allow(unsafe_code)]
fn put_in_place(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    const REPLACE_EXISTING: u32 = 1;
    const WRITE_THROUGH: u32 = 8;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32;
    }
    // In this form a path may be longer than 260 letters.
    let wide = |path: &Path| -> std::io::Result<Vec<u16>> {
        let folder = fs::canonicalize(path.parent().unwrap_or(path))?;
        let whole = folder.join(path.file_name().unwrap_or_default());
        Ok(whole.as_os_str().encode_wide().chain([0]).collect())
    };
    let (from, to) = (wide(from)?, wide(to)?);
    // SAFETY: both texts end with a zero and live until the call is over.
    let moved =
        unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), REPLACE_EXISTING | WRITE_THROUGH) };
    if moved == 0 {
        return Err(Error::last_os_error());
    }
    Ok(())
}

fn why(path: &Path, error: &Error) -> String {
    format!("{}: {error}", path.display())
}
