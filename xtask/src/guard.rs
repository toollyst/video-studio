//! Stops private files and keys before they become public. Once pushed, they stay public.

use crate::run::{Outcome, output};

const PRIVATE_PATHS: [&str; 5] = [
    ".internal/",
    "CLAUDE.md",
    "CLAUDE.local.md",
    ".claude/",
    ".env",
];

/// How keys begin, cut in two so that this file does not stop itself.
const KEYS: [(&str, &str); 8] = [
    ("-----BEGIN ", "PRIVATE KEY"),
    ("-----BEGIN RSA ", "PRIVATE KEY"),
    ("-----BEGIN OPENSSH ", "PRIVATE KEY"),
    ("gh", "p_"),
    ("github_", "pat_"),
    ("AK", "IA"),
    ("sk-", "ant-"),
    ("npm", "_"),
];

/// Looks at what is about to be committed.
pub fn staged() -> Outcome {
    let paths = output(
        "git",
        &["diff", "--cached", "--name-only", "--diff-filter=d"],
    )?;
    let lines = output("git", &["diff", "--cached", "--unified=0", "--no-color"])?;
    report(find(&paths, &lines), "the files to be committed")
}

/// Looks at every commit in `range`, also at what a later one takes out again.
pub fn commits(range: &str) -> Outcome {
    let mut found = Vec::new();
    for commit in output("git", &["rev-list", range])?.lines() {
        let paths = output(
            "git",
            &[
                "show",
                "--name-only",
                "--diff-filter=d",
                "--format=",
                commit,
            ],
        )?;
        let lines = output(
            "git",
            &["show", "--unified=0", "--no-color", "--format=", commit],
        )?;
        let short = &commit[..commit.len().min(9)];
        found.extend(
            find(&paths, &lines)
                .into_iter()
                .map(|what| format!("{short}: {what}")),
        );
    }
    report(found, range)
}

fn report(found: Vec<String>, place: &str) -> Outcome {
    if found.is_empty() {
        println!("nothing private in {place}");
        return Ok(());
    }
    Err(format!(
        "This must not become public:\n  {}",
        found.join("\n  ")
    ))
}

fn find(paths: &str, diff: &str) -> Vec<String> {
    let private = |path: &&str| {
        PRIVATE_PATHS.iter().any(|p| match p.strip_suffix('/') {
            Some(folder) => path.split('/').any(|part| part == folder),
            None => path.rsplit('/').next().is_some_and(|name| name == *p),
        })
    };
    let mut found: Vec<String> = paths.lines().filter(private).map(String::from).collect();
    let mut file = "";
    for line in diff.lines() {
        if let Some(name) = line.strip_prefix("+++ b/") {
            file = name;
        } else if let Some(added) = line.strip_prefix('+')
            && KEYS.iter().any(|(a, b)| has_key(added, &format!("{a}{b}")))
        {
            found.push(format!("{file} has something that looks like a key"));
        }
    }
    found.dedup();
    found
}

/// The beginning alone is not a key: at least 16 letters or digits have to follow, except
/// after the words that open a key file.
fn has_key(line: &str, begin: &str) -> bool {
    line.match_indices(begin).any(|(at, _)| {
        let rest = &line[at + begin.len()..];
        let alone = !line[..at].ends_with(|c: char| c.is_ascii_alphanumeric());
        let long = rest
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            .count();
        begin.starts_with('-') || (alone && long >= 16)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_files_are_found_wherever_they_are() {
        let paths =
            "README.md\n.internal/plan.md\ndocs/.internal/a.txt\nCLAUDE.md\ndocs/internal.md";
        assert_eq!(
            find(paths, ""),
            [".internal/plan.md", "docs/.internal/a.txt", "CLAUDE.md"]
        );
    }

    #[test]
    fn what_the_type_check_leaves_is_ignored_by_the_repository_itself() {
        // It names the file that says so, which could also be one that only this computer has.
        let ask = ["check-ignore", "-v", "--no-index", "packages/a.tsbuildinfo"];
        let said = output("git", &ask).unwrap();
        assert!(said.starts_with(".gitignore:"), "{said}");
    }

    #[test]
    fn keys_are_found_but_words_that_look_a_little_like_them_are_not() {
        let key = format!("+++ b/a.txt\n+token = {}{}", "ghp_", "a1B2c3D4e5F6g7H8i9J0");
        assert_eq!(
            find("", &key),
            ["a.txt has something that looks like a key"]
        );
        let file = format!(
            "+++ b/k.pem\n+{}{}-----",
            "-----BEGIN OPENSSH ", "PRIVATE KEY"
        );
        assert_eq!(find("", &file).len(), 1);
        let harmless = "+++ b/a.txt\n+npm_config_x and AKIA alone, and -----BEGIN CERTIFICATE-----";
        assert_eq!(find("", harmless), [""; 0]);
    }
}
