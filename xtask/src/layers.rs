//! Checks `crates/layers.txt`, that only the bridge knows the engine's browser build, and that
//! only `kino_frame` calculates with a lens.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::run::{Outcome, output, read, root};

type Names = BTreeSet<String>;
type Uses = BTreeMap<String, Names>;

pub fn check() -> Outcome {
    let rules = Rules::read(&read("crates/layers.txt")?);
    let metadata = output("cargo", &["metadata", "--format-version", "1", "--locked"])?;
    let metadata: Value = serde_json::from_str(&metadata).map_err(|e| e.to_string())?;
    let (named, reached) = uses(&metadata);
    let mut wrong = rules.broken(&named, &reached);
    for folder in ["packages", "apps"] {
        around_the_bridge(folder, &mut wrong);
        lenses(folder, &mut wrong);
    }
    lenses("crates", &mut wrong);
    if wrong.is_empty() {
        println!("layers: {} crates, all in order", named.len());
        return Ok(());
    }
    Err(format!(
        "Not allowed by crates/layers.txt:\n  {}",
        wrong.join("\n  ")
    ))
}

#[derive(Default)]
struct Rules {
    may: Uses,
    only: Uses,
    without: Uses,
}

impl Rules {
    fn read(text: &str) -> Self {
        let mut rules = Self::default();
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let Some((what, names)) = line.split_once(':') else {
                continue;
            };
            let names = names.split_whitespace().map(String::from).collect();
            match what.split_once(' ') {
                Some(("only", other)) => rules.only.insert(other.into(), names),
                Some(("without", other)) => rules.without.insert(other.into(), names),
                _ => rules.may.insert(what.into(), names),
            };
        }
        rules
    }

    fn broken(&self, named: &Uses, reached: &Uses) -> Vec<String> {
        let mut wrong = Vec::new();
        for (ours, uses) in named {
            let Some(may) = self.may.get(ours) else {
                wrong.push(format!(
                    "{ours} has no line. Add one that says what it may use"
                ));
                continue;
            };
            for used in uses {
                if named.contains_key(used) && !may.contains(used) {
                    wrong.push(format!("{ours} uses {used}"));
                }
                if self.only.get(used).is_some_and(|who| !who.contains(ours)) {
                    wrong.push(format!("{ours} uses {used} directly"));
                }
            }
        }
        for (other, who) in &self.without {
            for ours in who {
                if reached.get(ours).is_some_and(|all| all.contains(other)) {
                    wrong.push(format!("{ours} gets {other} through something it uses"));
                }
            }
        }
        for gone in self.may.keys().filter(|ours| !named.contains_key(*ours)) {
            wrong.push(format!("{gone} has a line but does not exist"));
        }
        wrong
    }
}

/// What each of our crates names, and everything it gets that way. Tests may use anything.
fn uses(metadata: &Value) -> (Uses, Uses) {
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let names: BTreeMap<String, String> = list(&metadata["packages"])
        .iter()
        .map(|package| (text(&package["id"]), text(&package["name"])))
        .collect();
    let mut all = Uses::new();
    for node in list(&metadata["resolve"]["nodes"]) {
        let uses = list(&node["deps"])
            .iter()
            .filter(|dep| {
                list(&dep["dep_kinds"])
                    .iter()
                    .any(|kind| kind["kind"].is_null())
            })
            .map(|dep| text(&dep["pkg"]))
            .collect();
        all.insert(text(&node["id"]), uses);
    }
    let name = |id: &String| names.get(id).cloned().unwrap_or_default();
    let (mut named, mut reached) = (Uses::new(), Uses::new());
    for (id, uses) in all.iter().filter(|(id, _)| name(id).starts_with("kino_")) {
        named.insert(name(id), uses.iter().map(name).collect());
        let (mut seen, mut next) = (Names::new(), vec![id]);
        while let Some(id) = next.pop() {
            for used in all.get(id).into_iter().flatten() {
                if seen.insert(used.clone()) {
                    next.push(used);
                }
            }
        }
        reached.insert(name(id), seen.iter().map(name).collect());
    }
    (named, reached)
}

/// What people wrote in a folder: the path and the text of every file that ends like this.
fn texts(folder: &str, ends: &[&str]) -> Vec<(PathBuf, String)> {
    let skip = ["tests", "wasm", "wasm-checks", "dist", "node_modules"];
    let (mut texts, mut folders) = (Vec::new(), vec![root().join(folder)]);
    while let Some(folder) = folders.pop() {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        for path in entries.map(|entry| entry.path()) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if path.is_dir() {
                if !skip.contains(&&*name) {
                    folders.push(path);
                }
            } else if ends.iter().any(|end| name.ends_with(end)) {
                let text = fs::read_to_string(&path).unwrap_or_default();
                texts.push((path, text));
            }
        }
    }
    texts
}

/// The page can be replaced as a whole because only `bridge/` knows how to reach the engine.
fn around_the_bridge(folder: &str, wrong: &mut Vec<String>) {
    let texts = texts(folder, &[".ts", ".tsx"]);
    wrong.extend(
        texts
            .iter()
            .filter_map(|(path, text)| goes_around(path, text)),
    );
}

/// What only the bridge may do: start a worker, or load and draw with the engine by itself.
const BRIDGE_ONLY: [&str; 6] = [
    "new Worker(",
    "SharedWorker",
    "/wasm/",
    "worker.ts",
    "WebAssembly",
    "transferControlToOffscreen",
];

fn goes_around(path: &Path, text: &str) -> Option<String> {
    if path.iter().any(|part| part == "bridge") {
        return None;
    }
    let what = BRIDGE_ONLY.iter().find(|what| text.contains(**what))?;
    let path = path.display();
    Some(format!(
        "{path} goes around packages/editor/src/bridge: {what}"
    ))
}

/// How wide a lens sees is calculated in `kino_frame` alone. Two places would drift apart, and
/// then what one clicks is not what one sees.
fn lenses(folder: &str, wrong: &mut Vec<String>) {
    for (path, text) in texts(folder, &[".rs", ".ts", ".tsx", ".wgsl"]) {
        let inside = |name| path.iter().any(|part| part == name);
        if inside("kino_frame") {
            continue;
        }
        let its = ["kino_math", "kino_mesh", "same_everywhere.rs"];
        let tangents = its.into_iter().any(inside);
        for (line, what) in lens_lines(&text, tangents) {
            let path = path.display();
            wrong.push(format!(
                "{path}, line {line}: {what} belongs into kino_frame"
            ));
        }
    }
}

/// The lines that calculate with a lens. Putting its values somewhere is fine. `tangents` are
/// fine where they are made and checked, and for round edges.
fn lens_lines(text: &str, tangents: bool) -> Vec<(usize, &'static str)> {
    let mut found = Vec::new();
    for (line, text) in (1..).zip(text.lines()) {
        for word in ["focal_mm", "sensor_mm"] {
            let mut after = text.split(word).skip(1);
            if after.any(|rest| !rest.starts_with([':', ','])) {
                found.push((line, word));
            }
        }
        if !tangents && text.contains("tan(") {
            found.push((line, "a tangent"));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uses(list: &[(&str, &[&str])]) -> Uses {
        let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
        list.iter()
            .map(|(ours, used)| ((*ours).to_owned(), names(used)))
            .collect()
    }

    #[test]
    fn every_rule_catches_what_it_is_for() {
        let rules = Rules::read("# note\na:\nb: a\ngone:\nonly wgpu: a\nwithout wgpu: b\n");
        let named = uses(&[("a", &["b", "serde"]), ("b", &["a", "wgpu"]), ("new", &[])]);
        let reached = uses(&[("b", &["a", "wgpu"])]);
        assert_eq!(
            rules.broken(&named, &reached),
            [
                "a uses b",
                "b uses wgpu directly",
                "new has no line. Add one that says what it may use",
                "b gets wgpu through something it uses",
                "gone has a line but does not exist",
            ]
        );
    }

    #[test]
    fn only_the_bridge_reaches_the_engine() {
        for text in [
            "new Worker(url)",
            "new SharedWorker(url)",
            r#"import init from "../wasm/kino.js""#,
            r#"import "./bridge/worker.ts""#,
            "WebAssembly.compile(bytes)",
            "canvas.transferControlToOffscreen()",
        ] {
            let said = goes_around(Path::new("src/view/View.tsx"), text);
            assert!(said.is_some_and(|said| said.starts_with("src/view/View.tsx goes around")));
            assert_eq!(goes_around(Path::new("src/bridge/engine.ts"), text), None);
        }
        let fine = r#"import { Engine } from "../bridge/engine.ts""#;
        assert_eq!(goes_around(Path::new("src/Editor.tsx"), fine), None);
    }

    #[test]
    fn a_lens_is_calculated_in_one_place() {
        let fine = "Camera { focal_mm: 35.0, sensor_mm, ..camera }\natan2(y, x)";
        assert_eq!(lens_lines(fine, false), []);
        let wrong = "let near = 1.0;\nlet wide = 2.0 * atan(sensor_mm[0] / camera.focal_mm / 2.0);";
        assert_eq!(
            lens_lines(wrong, false),
            [(2, "focal_mm"), (2, "sensor_mm"), (2, "a tangent")]
        );
        assert_eq!(lens_lines("Math.tan(angle)", false).len(), 1);
        assert_eq!(lens_lines("tan(angle)", true), []);
    }
}
