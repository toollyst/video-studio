//! A project as a folder on the disk.

use std::fs;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use kino_engine::Files;

/// Reads the records of a project. Hidden files, `assets` and whatever else lies there are left
/// alone. A folder that is not there has no files.
pub fn read(root: &Path) -> Result<Files, String> {
    let mut files = Files::new();
    let mut folders = vec![(root.to_path_buf(), String::new())];
    while let Some((folder, place)) = folders.pop() {
        let entries = match fs::read_dir(&folder) {
            Err(e) if e.kind() == ErrorKind::NotFound && place.is_empty() => return Ok(files),
            entries => entries.map_err(|e| why(&folder, &e))?,
        };
        for entry in entries {
            let entry = entry.map_err(|e| why(&folder, &e))?;
            let path = entry.path();
            // A name that is not text cannot be one of ours.
            let Some(name) = entry.file_name().to_str().map(String::from) else {
                continue;
            };
            let inside = format!("{place}{name}");
            if name.starts_with('.') || inside == "assets" {
                continue;
            }
            // This does not follow links, so that a link to a folder is not walked through.
            if entry.file_type().map_err(|e| why(&path, &e))?.is_dir() {
                folders.push((path, inside + "/"));
            } else if (name.ends_with(".json") || name.ends_with(".jsonl")) && !path.is_dir() {
                files.insert(inside, fs::read(&path).map_err(|e| why(&path, &e))?);
            }
        }
    }
    Ok(files)
}

/// Writes what is different and removes the files that are gone. Gives how many it wrote.
pub fn write(root: &Path, before: &Files, after: &Files) -> Result<usize, String> {
    fs::create_dir_all(root).map_err(|e| why(root, &e))?;
    let mut written = 0;
    for (name, bytes) in after {
        if before.get(name) == Some(bytes) {
            continue;
        }
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap_or(root)).map_err(|e| why(&path, &e))?;
        write_file(&path, bytes)?;
        written += 1;
    }
    for name in before.keys().filter(|name| !after.contains_key(*name)) {
        let path = root.join(name);
        fs::remove_file(&path).map_err(|e| why(&path, &e))?;
    }
    Ok(written)
}

/// Writes one file, first next to it, so that it is never half written.
pub fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut beside = path.to_path_buf().into_os_string();
    beside.push(".new");
    let beside = PathBuf::from(beside);
    fs::write(&beside, bytes)
        .and_then(|()| fs::rename(&beside, path))
        .map_err(|e| why(path, &e))
}

fn why(path: &Path, error: &Error) -> String {
    format!("{}: {error}", path.display())
}
