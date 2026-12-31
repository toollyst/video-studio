//! How long each test took, from the files that tell it. The slow ones that nobody expects are
//! named. Nothing fails because of this: whether the tests passed was said before.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::time::Duration;

use serde_json::Value;

use crate::run::{Outcome, read, root};

/// A test that takes so many seconds is named, unless it stands in this list.
const SLOW: f64 = 10.0;
const EXPECTED: &str = "tests/slow.txt";
/// By this `playwright.config.ts` gives every machine as much to do as the others.
const SHARES: &str = "tests/browser-times.json";
/// Where no test began, the file that is there was written by the run before.
const OLD: Duration = Duration::from_secs(3600);

/// The name of a test, and how many seconds it took.
type Test = (String, f64);

pub fn tell(path: &str) -> Outcome {
    let tests = match recent(path).and_then(|()| read(path)) {
        Ok(text) => tests(path, &text),
        Err(why) => Err(why),
    };
    match tests {
        Ok(tests) => {
            print!("{}", said(&tests, &read(EXPECTED).unwrap_or_default()));
            if let Ok(summary) = std::env::var("GITHUB_STEP_SUMMARY") {
                let file = OpenOptions::new().append(true).create(true).open(&summary);
                let done = file.and_then(|mut file| file.write_all(table(&tests).as_bytes()));
                done.unwrap_or_else(|why| println!("{summary}: {why}"));
            }
        }
        Err(why) => println!("Nobody knows how long the tests took. {why}"),
    }
    Ok(())
}

/// Notes how many seconds each file of browser tests takes. The paths are those of what
/// Playwright wrote on every machine.
pub fn keep(paths: &[&str]) -> Outcome {
    let mut all = Vec::new();
    for path in paths {
        let text = fs::read_to_string(path).map_err(|why| format!("{path}: {why}"))?;
        // A machine can have had nothing to do.
        all.extend(tests(path, &text).unwrap_or_default());
    }
    let shares = shares(&all);
    fs::write(root().join(SHARES), shares).map_err(|why| format!("{SHARES}: {why}"))
}

/// One line for each file.
fn shares(tests: &[Test]) -> String {
    let mut files = BTreeMap::<_, f64>::new();
    for (name, seconds) in tests {
        let file = name.split_once(" › ").map_or(&**name, |(file, _)| file);
        *files.entry(file).or_default() += seconds;
    }
    let lines = files
        .iter()
        .map(|(file, s)| format!("  \"{file}\": {s:.0}"));
    format!("{{\n{}\n}}\n", lines.collect::<Vec<_>>().join(",\n"))
}

fn recent(path: &str) -> Outcome {
    let changed = fs::metadata(root().join(path)).and_then(|about| about.modified());
    let changed = changed.map_err(|why| format!("{path}: {why}"))?;
    match changed.elapsed() {
        Ok(age) if age > OLD => Err(format!("{path} is from an older run")),
        _ => Ok(()),
    }
}

/// The slowest first.
fn tests(path: &str, text: &str) -> Outcome<Vec<Test>> {
    let mut tests = Vec::new();
    if path.ends_with(".json") {
        let all: Value = serde_json::from_str(text).map_err(|why| format!("{path}: {why}"))?;
        of_suite(&all, &mut tests);
    } else {
        tests.extend(text.split("<testcase ").skip(1).filter_map(of_case));
    }
    if tests.is_empty() {
        return Err(format!("{path} has no tests"));
    }
    tests.sort_by(|a, b| b.1.total_cmp(&a.1));
    Ok(tests)
}

/// What Playwright writes: files with groups in them, and groups with tests in them.
fn of_suite(suite: &Value, tests: &mut Vec<Test>) {
    let list = |of: &Value, name: &str| of[name].as_array().cloned().unwrap_or_default();
    for spec in list(suite, "specs") {
        let runs = list(&spec, "tests");
        let runs = runs.iter().flat_map(|test| list(test, "results"));
        let ms: f64 = runs.filter_map(|run| run["duration"].as_f64()).sum();
        let [file, title] = ["file", "title"].map(|name| spec[name].as_str().unwrap_or_default());
        tests.push((format!("{file} › {title}"), ms / 1000.0));
    }
    for inner in list(suite, "suites") {
        of_suite(&inner, tests);
    }
}

/// What nextest writes about one test.
fn of_case(text: &str) -> Option<Test> {
    let tag = format!(" {}", text.split_once('>')?.0);
    let value = |name: &str| {
        let (_, rest) = tag.split_once(&format!(" {name}=\""))?;
        Some(rest.split_once('"')?.0.to_owned())
    };
    let name = format!("{} {}", value("classname")?, value("name")?);
    Some((name, value("time")?.parse().ok()?))
}

fn said(tests: &[Test], expected: &str) -> String {
    let mut text = format!("{}, {:.0} s together\n", count(tests), sum(tests));
    for (name, seconds) in &tests[..tests.len().min(10)] {
        _ = writeln!(text, "{seconds:6.1} s  {name}");
    }
    let new = |name: &str| !expected.lines().any(|line| line.trim() == name);
    for (name, seconds) in tests.iter().filter(|(name, s)| *s > SLOW && new(name)) {
        _ = writeln!(text, "::warning::{name} took {seconds:.1} s");
    }
    text
}

fn table(tests: &[Test]) -> String {
    let rows = |tests: &[Test]| {
        let mut rows = "| Seconds | Test |\n| ---: | --- |\n".to_owned();
        for (name, seconds) in tests {
            let name = name.replace('|', "\\|").replace('<', "&lt;");
            _ = writeln!(rows, "| {seconds:.1} | {name} |");
        }
        rows
    };
    let (slowest, count, sum) = (&tests[..tests.len().min(10)], count(tests), sum(tests));
    format!(
        "### The slowest tests\n\n{}\n<details><summary>{count}, {sum:.0} s together</summary>\n\n{}\n</details>\n",
        rows(slowest),
        rows(tests)
    )
}

fn count(tests: &[Test]) -> String {
    format!("{} tests", tests.len())
}

fn sum(tests: &[Test]) -> f64 {
    tests.iter().map(|(_, seconds)| seconds).sum()
}

#[cfg(test)]
mod unit {
    use super::*;

    const JSON: &str = r#"{"suites":[{"title":"a.spec.ts","specs":[
        {"title":"quick","file":"a.spec.ts","tests":[{"results":[{"duration":500}]}]}],
        "suites":[{"title":"","specs":[
        {"title":"a | b","file":"a.spec.ts","tests":[{"results":[{"duration":12000}]}]}]}]}]}"#;
    const XML: &str = r#"<testsuites><testsuite name="kino_math">
        <testcase name="tests::quick" classname="kino_math" timestamp="x" time="0.25"/>
        <testcase name="tests::long" classname="kino_math" timestamp="x" time="12.31">
        <failure type="test failure"/></testcase></testsuite></testsuites>"#;

    #[test]
    fn a_test_that_got_slow_is_named_unless_it_is_expected() {
        for (path, text, name, seconds) in [
            ("times.json", JSON, "a.spec.ts › a | b", "12.0"),
            ("junit.xml", XML, "kino_math tests::long", "12.3"),
        ] {
            let tests = tests(path, text).unwrap();
            assert_eq!((tests.len(), tests[0].0.as_str()), (2, name));
            let warning = format!("::warning::{name} took {seconds} s\n");
            assert!(
                said(&tests, "something else\n").ends_with(&warning),
                "{path}"
            );
            assert!(!said(&tests, &format!("other\n{name}\n")).contains("::warning"));
            let table = table(&tests);
            assert_eq!(
                table.matches(&name.replace('|', "\\|")).count(),
                2,
                "{table}"
            );
            assert_eq!(table.matches("quick").count(), 2);
        }
    }

    #[test]
    fn the_time_of_a_file_is_that_of_all_its_tests() {
        let mut tests = tests("times.json", JSON).unwrap();
        tests.push(("b.spec.ts › one".into(), 3.4));
        let said = shares(&tests);
        assert_eq!(said, "{\n  \"a.spec.ts\": 12,\n  \"b.spec.ts\": 3\n}\n");
        serde_json::from_str::<Value>(&said).unwrap();
    }

    #[test]
    fn a_file_that_is_broken_or_not_there_fails_nothing() {
        assert!(tests("times.json", &JSON[..99]).is_err());
        assert!(tests("junit.xml", "<testsuites/>").is_err());
        tell("target/there-is-no-such.xml").unwrap();
    }
}
