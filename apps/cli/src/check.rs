//! Says what is wrong in a project, and writes nothing.

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use kino_engine::{Folder, Trouble, look};

use crate::args::Args;
use crate::{Stop, print};

pub fn check(args: &[OsString]) -> Result<(), Stop> {
    let project = Args::read(args, &[], &[])?.project;
    if !project.join("project.json").is_file() {
        let what = format!("{} cannot be checked", project.display());
        let why = "there is no project.json in it";
        return Err(Stop::unable(what, why, "give the folder of a project"));
    }
    let found = look(&Folder::new(&project)).map_err(|trouble| {
        let what = format!("{} cannot be checked", project.display());
        match trouble {
            Trouble::Disk(why) => Stop::unable(what, why, "look whether it may be read"),
            Trouble::Wrong(why) => {
                let fix = "correct this line, or take an older copy of the file";
                Stop::wrong(what, why.to_string(), fix)
            }
        }
    })?;
    // Whatever is in a newer format, it can be right.
    if let Some(why) = found.project.read_only() {
        let what = format!("{} cannot be checked", project.display());
        return Err(Stop::unable(
            what,
            why,
            "use a newer version of this program",
        ));
    }
    // One after another, because all of them together can be too much for the memory.
    let mut failed = None;
    let assets = assets(&project).map_err(|why| cannot_read(&project, &why))?;
    let assets = assets.into_iter().filter_map(|path| {
        let bytes = fs::read(project.join(&path));
        let bytes = bytes.map_err(|why| failed = Some(cannot_read(Path::new(&path), &why)));
        Some((path, bytes.ok()?))
    });
    let (text, count) = kino_engine::check(&found.project, &found.files, assets);
    if let Some(failed) = failed {
        return Err(failed);
    }
    print(&text, "the answer")?;
    if count > 0 { Err(Stop::Said) } else { Ok(()) }
}

fn cannot_read(path: &Path, why: &std::io::Error) -> Stop {
    let what = format!("{} cannot be read", path.display());
    Stop::unable(what, why.to_string(), "look whether it may be read")
}

/// Every file in `assets/ab`, as its path in the project.
fn assets(project: &Path) -> std::io::Result<Vec<String>> {
    let (mut all, root) = (Vec::new(), project.join("assets"));
    if !root.is_dir() {
        return Ok(all);
    }
    for folder in fs::read_dir(root)? {
        let folder = folder?;
        if !folder.file_type()?.is_dir() {
            continue;
        }
        for file in fs::read_dir(folder.path())? {
            let file = file?;
            let (folder, name) = (folder.file_name(), file.file_name());
            if let (Some(folder), Some(name)) = (folder.to_str(), name.to_str())
                && file.file_type()?.is_file()
            {
                all.push(format!("assets/{folder}/{name}"));
            }
        }
    }
    Ok(all)
}
