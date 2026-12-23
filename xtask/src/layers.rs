//! Checks `crates/layers.txt`, and that only the bridge knows the engine's browser build.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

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
    around_the_bridge(&root().join("packages"), &mut wrong);
    around_the_bridge(&root().join("apps"), &mut wrong);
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

/// The page can be replaced as a whole because only `bridge/` knows how to reach the engine.
fn around_the_bridge(folder: &Path, wrong: &mut Vec<String>) {
    let skip = ["bridge", "tests", "wasm", "dist", "node_modules"];
    for path in fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
    {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if path.is_dir() {
            if !skip.contains(&name.as_str()) {
                around_the_bridge(&path, wrong);
            }
        } else if name.ends_with(".ts") || name.ends_with(".tsx") {
            let text = fs::read_to_string(&path).unwrap_or_default();
            if text.contains("/wasm/") || text.contains("worker.ts") {
                wrong.push(format!(
                    "{} goes around packages/editor/src/bridge",
                    path.display()
                ));
            }
        }
    }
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
}
