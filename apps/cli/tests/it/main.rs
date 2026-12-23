//! The program itself, as it is called from a shell.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// An empty place for one test.
fn fresh(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// The number it ends with, and what it says when something is wrong.
fn kino(args: &[&Path]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_kino"))
        .args(args)
        .output()
        .unwrap();
    let said = String::from_utf8(out.stderr).unwrap();
    (out.status.code().unwrap(), said)
}

fn run(project: &Path, commands: &Path) -> (i32, String) {
    kino(&[Path::new("run"), project, commands])
}

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let (mut files, mut folders) = (BTreeMap::new(), vec![root.to_path_buf()]);
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let name = path.strip_prefix(root).unwrap().into();
                files.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    files
}

#[test]
fn a_text_makes_a_project_and_the_same_one_every_time() {
    let folder = fresh("same");
    let commands = root().join("tests/commands/two-shots.txt");
    let expected = files(&root().join("tests/projects/two-shots"));
    for name in ["one", "two/deeper"] {
        assert_eq!(run(&folder.join(name), &commands), (0, String::new()));
        assert!(files(&folder.join(name)) == expected);
    }
    let text = fs::read_to_string(&commands).unwrap();
    let lines = text.lines().filter(|line| line.contains('{'));
    assert!(lines.count() <= 25);

    // Once more on the same project. What is not ours stays, and only what is new is written.
    let one = folder.join("one");
    for name in [".git/a.json", "assets/a.json", "notes.md"] {
        fs::create_dir_all(one.join(name).parent().unwrap()).unwrap();
        fs::write(one.join(name), "mine").unwrap();
    }
    assert_eq!(run(&one, &commands), (0, String::new()));
    let twice = files(&one);
    let count = |folder: &str| twice.keys().filter(|path| path.starts_with(folder)).count();
    assert_eq!((count("entities"), count("scenes")), (10, 6));
    let mine = twice.values().filter(|bytes| *bytes == b"mine");
    assert_eq!(mine.count(), 3);
    assert_eq!(run(&one, &commands).0, 0);

    // A record that is gone takes its file with it.
    let id = "pl_01kdvdna0ae00800000000000a";
    let delete = folder.join("delete.txt");
    fs::write(
        &delete,
        format!("placement.delete {{\"placement\":\"{id}\"}}"),
    )
    .unwrap();
    let two = folder.join("two/deeper");
    assert_eq!(run(&two, &delete), (0, String::new()));
    assert_eq!(files(&two).len(), expected.len() - 1);
}

#[test]
fn it_says_what_is_wrong_and_ends_with_the_right_number() {
    let folder = fresh("wrong");
    let project = folder.join("project");
    let good = root().join("tests/commands/two-shots.txt");
    assert_eq!(run(&project, &good).0, 0);
    let before = files(&project);

    let bad = folder.join("bad.txt");
    let text = "project.rename {\"name\":\"n\"}\n".repeat(6) + "film.create {\"name\":5}\n";
    fs::write(&bad, text).unwrap();
    let (number, said) = run(&project, &bad);
    assert_eq!(number, 1);
    assert!(
        said.contains("bad.txt, line 7: \"name\" should be a text"),
        "{said}"
    );
    assert!(files(&project) == before);

    let damaged = folder.join("damaged");
    fs::create_dir_all(&damaged).unwrap();
    fs::write(damaged.join("project.json"), "{\n\"format\":").unwrap();
    let (number, said) = run(&damaged, &good);
    assert_eq!(number, 1);
    assert!(said.contains("project.json, line 2: "), "{said}");

    let other = folder.join("other");
    fs::create_dir_all(&other).unwrap();
    fs::write(other.join("package.json"), "{}").unwrap();
    let (number, said) = run(&other, &good);
    assert_eq!(number, 1);
    assert!(said.contains("not a project"), "{said}");
    assert_eq!(files(&other).len(), 1);

    assert_eq!(kino(&[Path::new("paint")]).0, 2);
    assert_eq!(kino(&[Path::new("run"), &project]).0, 2);
    assert_eq!(run(&project, &folder.join("nowhere.txt")).0, 2);
    let (number, said) = run(&good, &good);
    assert_eq!(number, 2);
    assert!(said.contains("two-shots.txt"), "{said}");
    assert_eq!((kino(&[]).0, kino(&[Path::new("--help")]).0), (0, 0));
    // A folder without a name is not the one we are in.
    let nameless = Command::new(env!("CARGO_BIN_EXE_kino"))
        .current_dir(&project)
        .args([Path::new("run"), Path::new(""), &good])
        .output()
        .unwrap();
    assert_eq!(nameless.status.code(), Some(2));
    assert!(files(&project) == before);
}

#[test]
fn it_says_where_something_is() {
    let folder = fresh("where");
    let project = root().join("tests/projects/two-shots");
    // The number it ends with, and all it says.
    let ask = |project: &Path, args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_kino"))
            .args([Path::new("ask"), project, Path::new("where")])
            .args(args)
            .output()
            .unwrap();
        let said = [out.stdout, out.stderr].concat();
        (out.status.code().unwrap(), String::from_utf8(said).unwrap())
    };
    let (number, said) = ask(&project, &["Box", "0s", "2s", "2822400000"]);
    assert_eq!(number, 0, "{said}");
    let lines: Vec<_> = said.lines().collect();
    let begin = [
        r#"{"t":0,"p":[-10,0.7,0],"facing":["#,
        r#"{"t":1411200000,"p":[0,0.7,2],"facing":["#,
        r#"{"t":2822400000,"p":[10,0.7,-2],"facing":["#,
    ];
    assert!(lines.len() == 3 && lines.iter().zip(begin).all(|(is, b)| is.starts_with(b)));
    let speeds = lines.iter().map(|line| {
        let speed = line.split(r#""speed":"#).nth(1).unwrap();
        speed.trim_end_matches('}').parse::<f64>().unwrap()
    });
    let speeds: Vec<_> = speeds.collect();
    assert!((speeds[1] - 5.265).abs() < 0.001, "{speeds:?}");
    assert_eq!((speeds[0], speeds[2]), (0.0, 0.0));
    let id = "pl_01kdvdna0ae00800000000000a";
    assert_eq!(ask(&project, &[id, "0", "2s", "4.0s"]), (0, said));
    assert_eq!(ask(&project, &["Camera A", "-1s"]).0, 0);

    let again = folder.join("again.txt");
    let drop = r#"placement.drop {"scene":"sc_01kdvdna02e008000000000002","entity":"en_01kdvdna05e008000000000005"}"#;
    fs::write(&again, format!("seed 1\n{drop}")).unwrap();
    let two = folder.join("two");
    let first = root().join("tests/commands/two-shots.txt");
    assert_eq!((run(&two, &first).0, run(&two, &again).0), (0, 0));
    let (number, said) = ask(&two, &["Box", "0s"]);
    assert_eq!((number, said.matches("pl_").count()), (1, 2), "{said}");
    assert!(said.contains(id), "{said}");

    let gone = "pl_00000000000000000000000000";
    for (args, expected) in [
        (&["Boxes", "0s"][..], 1),
        (&[gone, "0s"], 1),
        (&["Box"], 2),
        (&["Box", "2x"], 2),
        (&["Box", "0s", "2.5"], 2),
        (&["Box", "infs"], 2),
    ] {
        let (number, said) = ask(&project, args);
        assert_eq!(number, expected, "{args:?} {said}");
        assert!(!said.is_empty() && !said.contains(r#"{"t""#), "{said}");
    }
    assert_eq!(ask(&folder.join("nowhere"), &["Box", "0s"]).0, 1);
}
