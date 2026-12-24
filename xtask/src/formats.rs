//! What an old project is read with never changes, or it would open as something else.

use crate::run::{Outcome, output};

const PATHS: [&str; 3] = [
    "crates/kino_document/src/shapes",
    "crates/kino_document/src/old",
    "tests/projects",
];
/// Where everything was in the projects that are kept. Those of an old format stay there.
const MOMENTS: &str = "tests/projects/moments.txt";

/// Whether a file stays as it is from the first commit that has it.
fn is_frozen(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    let number = name
        .strip_suffix(".rs")
        .and_then(|name| name.rsplit_once('_'));
    path.starts_with("crates/kino_document/src/shapes/")
        || path.starts_with("tests/projects/format-")
        || path.starts_with("crates/kino_document/src/old/")
            && number.is_some_and(|(_, number)| number.parse::<u32>().is_ok())
}

/// Compares the end of `range` with where it began. Without one, this folder with where it left
/// `origin/main`.
pub fn check(range: Option<&str>) -> Outcome {
    let (from, to) = match range.map(|range| range.split_once("..")) {
        None => ("origin/main", None),
        Some(Some((from, to))) => (from, Some(to)),
        Some(None) => {
            println!("nothing was there before, so no old format can have changed");
            return Ok(());
        }
    };
    let base = output("git", &["merge-base", from, to.unwrap_or("HEAD")])?;
    let mut between = vec![base.trim()];
    between.extend(to);
    let diff = |how: &[&str], paths: &[&str]| {
        output("git", &[&["diff"], how, &between, &["--"], paths].concat())
    };
    let files = diff(&["--name-only", "--no-renames", "--diff-filter=a"], &PATHS)?;
    let mut found: Vec<_> = files.lines().filter(|path| is_frozen(path)).collect();
    let lines = diff(&["--unified=0", "--no-color"], &[MOMENTS])?;
    if lines.lines().any(|line| line.starts_with("-format-")) {
        found.push(MOMENTS);
    }
    if found.is_empty() {
        println!("no old format changed");
        return Ok(());
    }
    Err(format!(
        "These were there before and have to stay as they were, or old projects open as \
         something else:\n  {}\nPut them back. What was wrong in a step is put right by the next \
         one.",
        found.join("\n  ")
    ))
}

#[test]
fn only_what_old_projects_need_is_frozen() {
    for path in [
        "crates/kino_document/src/shapes/scene.1.txt",
        "crates/kino_document/src/old/project_1.rs",
        "tests/projects/format-1/project.json",
    ] {
        assert!(is_frozen(path), "{path}");
    }
    for path in [
        "crates/kino_document/src/old/mod.rs",
        "tests/projects/two-shots/project.json",
        MOMENTS,
    ] {
        assert!(!is_frozen(path), "{path}");
    }
}
