//! `packages/api`: the names, types and help of everything that can be done, for the web side.
//! They are made from what `kino_commands` says. This runs a program of that crate, so that
//! the other commands here still work when the engine does not build.

use std::fs;
use std::path::Path;

use crate::run::{Outcome, root, run};

const SRC: &str = "packages/api/src";
const FILES: [&str; 3] = ["types.ts", "table.ts", "help.ts"];

pub fn write() -> Outcome {
    write_to(&root().join(SRC))
}

/// Whether the files are what they would be now.
pub fn check() -> Outcome {
    let fresh = root().join("target/api");
    write_to(&fresh)?;
    let read = |folder: &Path, file| fs::read(folder.join(file)).unwrap_or_default();
    for file in FILES {
        if read(&fresh, file) != read(&root().join(SRC), file) {
            return Err(format!(
                "{SRC}/{file} is not up to date. run: cargo xtask api"
            ));
        }
    }
    Ok(())
}

fn write_to(folder: &Path) -> Outcome {
    fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let folder = folder.to_string_lossy();
    let example = ["-p", "kino_commands", "--example", "api", "--", &folder];
    run(
        "cargo",
        &[&["run", "-q", "--locked"][..], &example].concat(),
    )
}
