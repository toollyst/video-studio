//! V-09: an asset is called by the hash of what is in it.

use super::{Broken, Rule};
use crate::change::Place;

/// What is wrong with the file at `path`, when `sum` is the SHA-256 of what is in it. `None` also
/// for a file whose name is no such one, because that is not ours.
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
        (say, "get the original once more, or delete this file")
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
