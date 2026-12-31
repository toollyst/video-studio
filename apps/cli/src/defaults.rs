//! What is done where nobody says anything, and which numbers stand behind a name. This program
//! comes with the files of the app. `--defaults <folder>` puts others in their place.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::OnceLock;

use kino_engine::{Given, Is, Json};

use crate::Stop;
use crate::args::cannot_be;

const NEW: &str = include_str!("../../../defaults/new.json");
const MARKS: &str = include_str!("../../../defaults/marks.json");
const WORLDS: &str = include_str!("../../../defaults/worlds.json");
const WORK: &str = include_str!("../../../defaults/work.json");
const QUALITY: &str = include_str!("../../../defaults/quality.json");
const FILES: &str = include_str!("../../../defaults/files.json");

/// Where somebody has their own.
pub static FOLDER: OnceLock<PathBuf> = OnceLock::new();

/// How large a file becomes, see `defaults/files.json`.
pub struct FileSize {
    /// So many times as much noise as nobody hears.
    pub noise: f64,
    /// How coarse the steps are in which AV1 keeps a picture, from 0 to 255.
    pub coarse: u8,
}

/// The file with this name that somebody has, or that of the app.
fn read<T>(name: &str, own: &str, read: impl Fn(&str) -> Result<T, String>) -> Result<T, Stop> {
    let path = FOLDER.get().map(|folder| folder.join(name));
    let theirs = path.as_ref().map(std::fs::read_to_string);
    let text = match theirs {
        Some(Err(why)) if why.kind() != ErrorKind::NotFound => Err(why.to_string()),
        // A world says only what is different of it.
        Some(Ok(text)) if name != "worlds.json" => {
            as_today(&text, own).and_then(|text| read(&text))
        }
        Some(Ok(text)) => read(&text),
        _ => read(own),
    };
    text.map_err(|why| {
        let what = format!("{} cannot be used", path.unwrap_or_default().display());
        Stop::unable(
            what,
            why,
            format!("take \"defaults/{name}\" of the app as an example"),
        )
    })
}

/// Groups in which everybody can have more of their own, or fewer.
const OPEN: [&str; 4] = ["films", "sets", "sizes", "speeds"];

/// Their file with everything that is in the one of the app today and that it says nothing of. It
/// can come from a time when the app had less.
fn as_today(theirs: &str, own: &str) -> Result<String, String> {
    fn more(theirs: &mut Json, own: &Json, is_open: bool) {
        let (Is::Object(theirs), Is::Object(own)) = (&mut theirs.is, &own.is) else {
            return;
        };
        for (name, own) in own {
            match theirs.iter_mut().find(|(is, _)| is == name) {
                Some((_, theirs)) => more(theirs, own, OPEN.contains(&name.as_str())),
                None if is_open => {}
                None => theirs.push((name.clone(), own.clone())),
            }
        }
    }
    let parse = |text| Json::read(text, 1).map_err(|why| why.to_string());
    let (mut all, mut text) = (parse(theirs)?, String::new());
    more(&mut all, &parse(own)?, false);
    all.write_file(&mut text);
    Ok(text)
}

fn number(json: &Json, path: &[&str]) -> Result<f64, String> {
    let find = |json: &Json| {
        let one = |json: Json, name: &&str| json.get(name).cloned();
        path.iter().try_fold(json.clone(), one)?.to().ok()
    };
    find(json).ok_or_else(|| format!("there is no number at \"{}\"", path.join("/")))
}

/// What commands take where they say nothing, and how what is drawn over a picture looks.
pub fn usual() -> Result<Given, Stop> {
    let marks = read("marks.json", MARKS, |text| {
        Given::of(NEW, text, WORLDS, WORK).map(|_| text.to_owned())
    })?;
    let worlds = read("worlds.json", WORLDS, |text| {
        Given::worlds_in(text).map(|_| text.to_owned())
    })?;
    let work = read("work.json", WORK, |text| {
        Given::of(NEW, MARKS, WORLDS, text).map(|_| text.to_owned())
    })?;
    read("new.json", NEW, |text| {
        Given::of(text, &marks, &worlds, &work)
    })
}

/// How the pictures of files with this name are drawn, by the names that the engine has for it.
/// Without a name it is as this file says.
pub fn draws(name: Option<&str>, has_card: impl Fn() -> bool) -> Result<Vec<(String, f64)>, Stop> {
    let found = read("quality.json", QUALITY, |text| {
        let json = Json::read(text, 1).map_err(|why| why.to_string())?;
        let usual = || {
            let which = if has_card() {
                "film"
            } else {
                "filmWithoutCard"
            };
            json.get(which)?.clone().to().ok()
        };
        let Some(Is::Object(sets)) = json.get("films").map(|all| &all.is) else {
            return Err("there is no group at \"films\"".into());
        };
        // Files had one quality without a name once.
        let old = json.get("files").filter(|_| name.is_none());
        let Some(name) = name.map(str::to_owned).or_else(usual) else {
            return Err("there is no text at \"film\" or \"filmWithoutCard\"".into());
        };
        let named = sets.iter().find(|(is, _)| *is == name).map(|(_, set)| set);
        let Some(set) = old.or(named) else {
            let all: Vec<_> = sets.iter().map(|(name, _)| name.as_str()).collect();
            return Ok(Err((name, all.join(", "))));
        };
        let Is::Object(all) = &set.is else {
            return Err(format!("there is no group at \"films/{name}\""));
        };
        let all: Vec<_> = (all.iter())
            .map(|(name, _)| Ok((name.clone(), number(set, &[name])?)))
            .collect::<Result<_, String>>()?;
        let is = |name: &str| all.iter().find(|(is, _)| is == name).map(|(_, is)| *is);
        match [is("samples"), is("ways"), is("pictures")] {
            [
                None | Some(1.0 | 4.0),
                None | Some(0.0..=16.0),
                None | Some(1.0..=1024.0),
            ] => Ok(Ok(all)),
            _ => Err("\"samples\" is 1 or 4, \"ways\" goes from 0 to 16, and \"pictures\" from 1 to 1024".into()),
        }
    })?;
    found.map_err(|(name, all)| {
        let why = format!("a picture can be {all}");
        let fix = "write --look and one of these, or have others with --defaults";
        cannot_be("--look", &name, &why, fix)
    })
}

/// How large the files with this name are, or those without any.
pub fn size(name: Option<&str>) -> Result<FileSize, Stop> {
    let found = read("files.json", FILES, |text| {
        let json = Json::read(text, 1).map_err(|why| why.to_string())?;
        let usual = || json.get("size")?.clone().to().ok();
        let Some(name) = name.map(str::to_owned).or_else(usual) else {
            return Err("there is no text at \"size\"".into());
        };
        let Some(Is::Object(all)) = json.get("sizes").map(|all| &all.is) else {
            return Err("there is no group at \"sizes\"".into());
        };
        let Some((_, size)) = all.iter().find(|(is, _)| *is == name) else {
            let all: Vec<_> = all.iter().map(|(name, _)| name.as_str()).collect();
            return Ok(Err((name, all.join(", "))));
        };
        match [number(size, &["noise"])?, number(size, &["coarse"])?] {
            [noise, coarse @ 0.0..=255.0] if noise > 0.0 => Ok(Ok(FileSize {
                noise,
                coarse: coarse as u8,
            })),
            _ => Err("\"noise\" is more than 0, and \"coarse\" goes from 0 to 255".into()),
        }
    })?;
    found.map_err(|(name, all)| {
        let why = format!("a file can be {all}");
        cannot_be(
            "--quality",
            &name,
            &why,
            "write --quality and one of these, or have others with --defaults",
        )
    })
}
