//! Checks `tests/numbers.txt`: every number that has a name in the engine is there, with a reason
//! why nobody can change it.

use std::collections::BTreeMap;
use std::path::Path;

use crate::run::{Outcome, read, root};

const TABLE: &str = "tests/numbers.txt";
/// What a reason is about. The table says what each of them means.
const KINDS: [&str; 6] = [
    "agreement",
    "limit",
    "precision",
    "budget",
    "fact",
    "not yet",
];

pub fn check() -> Outcome {
    let mut there = BTreeMap::new();
    for folder in ["crates", "apps"] {
        collect(&root().join(folder), &mut there)?;
    }
    let lines = read(TABLE)?;
    let wrong = compare(&there, &lines);
    if wrong.is_empty() {
        let all: usize = there.values().map(Vec::len).sum();
        println!("numbers: {all} with a name, and a reason for each");
        return Ok(());
    }
    Err(format!(
        "A number that somebody could want to change belongs into `defaults/` or into the files of \
         a project. Every other one is in {TABLE}:\n  {}",
        wrong.join("\n  ")
    ))
}

type Named = BTreeMap<String, Vec<String>>;

fn collect(folder: &Path, to: &mut Named) -> Outcome {
    let all = std::fs::read_dir(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
    for one in all {
        let path = one.map_err(|why| why.to_string())?.path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if !["tests", "examples", "dist", "node_modules", "benches"].contains(&name) {
                collect(&path, to)?;
            }
        } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
            let path = path.strip_prefix(root()).map_err(|why| why.to_string())?;
            let path = path.to_string_lossy().replace('\\', "/");
            let names = numbers(&read(&path)?);
            if !names.is_empty() {
                to.insert(path, names);
            }
        }
    }
    Ok(())
}

/// The names of all constants of this text that have a number in them. What is only for its tests
/// comes last in a file.
fn numbers(text: &str) -> Vec<String> {
    // Tests that are in a file of their own are only named here.
    let begins = |(at, all): &(usize, &str)| {
        let line = text[at + all.len()..].lines().next().unwrap_or_default();
        line.ends_with('{')
    };
    let tests = text.match_indices("#[cfg(test)]\nmod ").find(begins);
    let text = &text[..tests.map_or(text.len(), |(at, _)| at)];
    let mut names = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some((name, value)) = constant(line) else {
            continue;
        };
        let mut value = value.to_string();
        while !value.trim_end().ends_with(';') {
            let Some(next) = lines.next() else { break };
            value.push('\n');
            value.push_str(next.split("//").next().unwrap_or_default());
        }
        if has_number(&value) && !names.contains(&name.to_string()) {
            names.push(name.into());
        }
    }
    names
}

/// The name of a constant, and the first line of what it is.
fn constant(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start();
    let line = match line.strip_prefix("pub") {
        Some(rest) if rest.starts_with('(') => rest.split_once(") ")?.1,
        Some(rest) => rest.trim_start(),
        None => line,
    };
    let line = (line.strip_prefix("const ")).or_else(|| line.strip_prefix("static "))?;
    let (name, rest) = line.split_once(": ")?;
    let is_name = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
    if !name.chars().all(is_name) {
        return None;
    }
    // The type of a list has a number in it too, and it can be on the next lines.
    Some((name, rest.split_once('=').map_or("", |(_, value)| value)))
}

/// What stands in a text is not looked at.
fn has_number(value: &str) -> bool {
    let (mut before, mut inside) = (' ', false);
    value.chars().any(|c| {
        if c == '"' && before != '\\' {
            inside = !inside;
        }
        if inside || c == '"' {
            before = c;
            return false;
        }
        let is = c.is_ascii_digit() && !(before.is_alphanumeric() || before == '_');
        before = c;
        is
    })
}

fn compare(there: &Named, table: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut left = there.clone();
    let lines = table.lines().filter(|line| !line.starts_with('#'));
    for line in lines.filter(|line| !line.trim().is_empty()) {
        let parts: Vec<_> = line.split(" | ").map(str::trim).collect();
        let [path, names, kind, why] = parts[..] else {
            wrong.push(format!(
                "\"{line}\" is not a path, names, a kind and a reason"
            ));
            continue;
        };
        if !KINDS.contains(&kind) || why.is_empty() {
            wrong.push(format!(
                "\"{line}\" needs a reason that is one of {KINDS:?}"
            ));
        }
        let folder = path.strip_suffix('*');
        let is = |file: &String| folder.map_or(file == path, |folder| file.starts_with(folder));
        let mut found = false;
        for (_, all) in left.iter_mut().filter(|(file, _)| is(file)) {
            let before = all.len();
            all.retain(|name| names != "*" && !names.split(' ').any(|one| one == name));
            found |= all.len() < before;
        }
        let known = |name: &str| {
            let mut all = there.iter().filter(|(file, _)| is(file));
            name == "*" || all.any(|(_, all)| all.iter().any(|one| one == name))
        };
        let gone: Vec<_> = names.split(' ').filter(|name| !known(name)).collect();
        if !gone.is_empty() {
            wrong.push(format!("{path} has no {}", gone.join(" ")));
        } else if !found {
            wrong.push(format!("\"{line}\" is there twice"));
        }
    }
    let left = left.into_iter().filter(|(_, names)| !names.is_empty());
    wrong.extend(left.map(|(path, names)| format!("{path} | {} | ", names.join(" "))));
    wrong
}

#[cfg(test)]
mod tests {
    use super::*;

    const CODE: &str = "const A: u32 = 3;\n    pub(crate) const B_2: [f64; 2] =\n        [0.1, C];\n\
        pub const NAME: &str = \"3\";\n#[cfg(test)]\nmod more;\nconst FORMAT: Format = Format::Rgba8;\nconst fn d(x: u32) {}\n\
        static E: (&str, f64) = (\"4\", -1.5);\n#[cfg(test)]\nmod tests {\nconst F: u32 = 4;\n}\n";

    #[test]
    fn every_number_with_a_name_is_found() {
        assert_eq!(numbers(CODE), ["A", "B_2", "E"]);
    }

    #[test]
    fn each_needs_a_reason() {
        let one = |path: &str| (path.to_string(), numbers(CODE));
        let there = Named::from([one("a/x.rs"), one("a/b/y.rs")]);
        let table = "# What it is\n\na/x.rs | A E | fact | because\na/x.rs | B_2 | limit | so\n";
        assert_eq!(compare(&there, table), ["a/b/y.rs | A B_2 E | "]);
        let all = format!("{table}a/b/* | * | agreement | it is\n");
        assert!(compare(&there, &all).is_empty());
        for (more, wanted) in [
            ("a/x.rs | G | fact | so\n", "has no G"),
            ("a/x.rs | A | fact | so\n", "twice"),
            ("a/x.rs | A | ours | so\n", "one of"),
            ("a/x.rs A\n", "is not a path"),
        ] {
            let wrong = compare(&there, &format!("{all}{more}"));
            assert!(wrong.iter().any(|is| is.contains(wanted)), "{wrong:?}");
        }
    }
}
