//! V-09: an asset is called by the hash of what is in it.

use super::{Broken, Rule};
use crate::change::Place;

/// What is wrong with the file at `path`, when `sum` is the SHA-256 of what is in it. `None` also
/// for a file whose name is no such one, because that is not ours. Whoever knows that a piece of
/// data is in use says what is wrong with it there, and does not ask here.
#[must_use]
pub fn look(path: &str, sum: &str) -> Option<Broken> {
    let (folder, name) = path.strip_prefix("assets/")?.split_once('/')?;
    let hash = name.split('.').next()?;
    let hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
    if hash.len() != 64 || !hash.bytes().all(hex) {
        return None;
    }
    let (say, fix) = if hash != sum {
        let say = format!("what is in {path} is not what it was: its SHA-256 is {sum}");
        let fix = match path.ends_with(".part") {
            true => "put it back from a copy of the project, or delete it when nothing needs it",
            false => "get the original once more, or delete this file",
        };
        (say, fix)
    } else if folder != &hash[..2] {
        let say = format!("{path} is in the wrong folder");
        (
            say,
            "move it into the folder with the first two letters of its name",
        )
    } else {
        return None;
    };
    Some(Broken::new(
        Rule::Asset,
        Place::Project,
        Vec::new(),
        say,
        fix,
    ))
}
