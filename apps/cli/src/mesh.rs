//! Says what is in the file of a shape, and writes nothing.

use std::ffi::OsString;
use std::path::Path;

use kino_engine::{Model, Unreadable, mesh_info};

use crate::{Stop, print};

const USAGE: &str = "usage: kino mesh <file.kinomesh> [--json]";

pub fn mesh(args: &[OsString]) -> Result<(), Stop> {
    let (path, json) = match args {
        [path] => (path, false),
        [json, path] | [path, json] if json == "--json" => (path, true),
        _ => return Err(Stop::Unable(USAGE.into())),
    };
    if path.is_empty() || path.to_string_lossy().starts_with('-') {
        return Err(Stop::Unable(USAGE.into()));
    }
    let path = Path::new(path);
    let what = format!("{} cannot be read", path.display());
    let file = std::fs::read(path).map_err(|why| {
        let fix = "give a file that is there and may be read";
        Stop::unable(&what, why.to_string(), fix)
    })?;
    let model = Model::read(&file).map_err(|why| match why {
        Unreadable::Newer(_) => {
            let fix = "use a newer version of this program";
            Stop::unable(&what, why.to_string(), fix)
        }
        Unreadable::Broken(_) => {
            let fix = "take an older copy of the file, or write it again where it came from";
            Stop::wrong(
                format!("{} is broken", path.display()),
                why.to_string(),
                fix,
            )
        }
    })?;
    print(&mesh_info(&model, json), "the answer")
}
