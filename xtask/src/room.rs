//! Keeps the `target` folder from growing without end.
//!
//! Cargo never throws old results away. Changing our own code writes over them, so that is
//! not what fills the disk. A new Rust version is: it can use nothing the old one made, and
//! all of that stays. Updated dependencies leave theirs behind too, a little at a time.

use std::fs;
use std::path::Path;

use crate::run::{Outcome, output, root};

/// More than a full set of everything needs. Set `KINO_ROOM_GB` for another limit.
const LIMIT_GB: f64 = 6.0;

pub fn make() -> Outcome {
    let target = root().join("target");
    let limit = std::env::var("KINO_ROOM_GB")
        .ok()
        .and_then(|gb| gb.parse().ok())
        .unwrap_or(LIMIT_GB);
    let rust = output("rustc", &["--version"])?;
    let note = target.join("built-with.txt");
    let before = fs::read_to_string(&note).unwrap_or_else(|_| rust.clone());
    let size = size_of(&target) as f64 / 1e9;

    if before != rust {
        println!("target: {size:.1} GB from another Rust version, clearing it");
        empty(&target);
    } else if size > limit {
        println!("target: {size:.1} GB is over {limit} GB, clearing it");
        empty(&target);
    } else {
        println!("target: {size:.1} GB of {limit} GB");
    }
    fs::create_dir_all(&target)
        .and_then(|()| fs::write(&note, rust))
        .map_err(|e| format!("{}: {e}", note.display()))
}

/// Deletes what it can. Windows keeps the program that is running, which is this one.
fn empty(folder: &Path) {
    for path in fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
    {
        if path.is_dir() && !path.is_symlink() {
            empty(&path);
            let _ = fs::remove_dir(&path);
        } else {
            let _ = fs::remove_file(&path);
        }
    }
}

fn size_of(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => size_of(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |data| data.len()),
            _ => 0,
        })
        .sum()
}
