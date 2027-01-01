//! The program itself, as it is called from a shell.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod compare;
mod defaults;
#[path = "../../../../tests/ffmpeg.rs"]
mod ffmpeg;
mod mesh;
mod photo;
mod pictures;
mod sound;
mod video;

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
                if !path.ends_with(".history") {
                    folders.push(path);
                }
            } else {
                let name = path.strip_prefix(root).unwrap().into();
                files.insert(name, fs::read(&path).unwrap());
            }
        }
    }
    files
}

#[test]
fn every_name_can_be_looked_up() {
    let help = |args: &[&str]| {
        let kino = Command::new(env!("CARGO_BIN_EXE_kino"))
            .arg("help")
            .args(args)
            .output();
        let out = kino.unwrap();
        (
            out.status.code().unwrap(),
            String::from_utf8(out.stdout).unwrap(),
        )
    };
    let (number, all) = help(&[]);
    assert_eq!(number, 0);
    for one in kino_engine::about() {
        let line = format!("  {:<24}{}", one.name, one.title[1]);
        assert!(all.lines().any(|is| is == line), "{line}");
    }
    let (number, add) = help(&["shot.add"]);
    assert_eq!((number, add.matches(", needed").count()), (0, 4), "{add}");
    for arg in ["id", "film", "scene", "camera", "length", "t", "after"] {
        assert!(add.contains(&format!("\n  {arg:<16}")), "{arg} {add}");
    }
    let (number, why) = kino(&["help", "shot.ad"].map(Path::new));
    assert_eq!(
        (number, why.trim()),
        (2, "there is no \"shot.ad\". See: kino help")
    );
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
    // What a hand did in the editor is a text as well.
    let by_hand = folder.join("by-hand");
    let commands_by_hand = root().join("tests/commands/by-hand.txt");
    assert_eq!(run(&by_hand, &commands_by_hand), (0, String::new()));
    assert!(files(&by_hand) == files(&root().join("tests/projects/by-hand")));
    // So is the film that the page shows first.
    let (example, text) = (folder.join("example"), "tests/commands/example.txt");
    assert_eq!(run(&example, &root().join(text)), (0, String::new()));
    assert!(files(&example) == files(&root().join("packages/editor/src/example/project")));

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

/// Any field can be changed, but not to what the commands for it do not take.
#[test]
fn what_nothing_can_be_changes_no_file() {
    let folder = fresh("limits");
    let project = folder.join("project");
    for (path, bytes) in files(&root().join("tests/projects/every-field")) {
        fs::create_dir_all(project.join(&path).parent().unwrap()).unwrap();
        fs::write(project.join(path), bytes).unwrap();
    }
    let before = files(&project);
    let commands = folder.join("commands.txt");
    let picture = r#"{"roughness":{"asset":"ab","size":[0,1]}}"#;
    for (of, path, to, why) in [
        (
            "en_01kdvdna12e008000000000012",
            r#""parts","main","body""#,
            r#"{"shape":"sun","params":{"power":-1}}"#,
            "\"power\" cannot be below 0",
        ),
        (
            "sc_01kdvdna02e008000000000002",
            r#""sky","color""#,
            r#"{"space":"srgb","v":[1,0,0],"nits":0}"#,
            "\"nits\" in \"color\" is how bright",
        ),
        (
            "en_01kdvdna05e008000000000005",
            r#""materials","main","maps""#,
            picture,
            "\"size\" cannot be 0",
        ),
    ] {
        let text = format!(r#"value.set {{"of":"{of}","path":[{path}],"to":{to}}}"#);
        fs::write(&commands, text).unwrap();
        let (number, said) = run(&project, &commands);
        assert!(number == 1 && said.contains(why), "{said}");
        assert!(files(&project) == before && !project.join(".history").exists());
    }
}

/// One line that breaks each rule: the file, what stands there, what stands there then, and the
/// line that is named.
const BROKEN: &str = r#"
V-01 | scenes/SCENE/placements.jsonl | "entity":"en_01kdvdna06e008000000000006" | "entity":"en_00000000000000000000000009" | 4
V-02 | scenes/SCENE/placements.jsonl | "at":{"p":[3,1,-4]} | "parent":{"placement":"pl_01kdvdna0be00800000000000b"} | 4
V-04 | scenes/SCENE/motion/pl_01kdvdna0ae00800000000000a.json | "t":1411200000,"stay" | "t":5,"stay" | 17
V-05 | scenes/SCENE/motion/pl_01kdvdna0ae00800000000000a.json | "p":[-10,0.7,0],"t":0 | "p":[-10,0.7,0] | 1
V-06 | scenes/SCENE/placements.jsonl | "at":{"p":[3,1,-4]} | "at":{"q":[0,0,0,2]} | 4
V-07 | scenes/SCENE/scene.json | "sun": "pl_01kdvdna13e008000000000013" | "sun": "pl_01kdvdna0be00800000000000b" | 15
V-08 | films/FILM/shots.jsonl | "length":1764000000 | "length":0 | 2
V-11 | films/FILM/shots.jsonl | "number":"001-0020" | "number":"001-0010" | 2
V-12 | films/FILM/layers.jsonl | "of":"sh_01kdvdna0pe00800000000000p" | "of":"cp_00000000000000000000000001" | 2
V-13 | scenes/SCENE/placements.jsonl | "release":2 | "release":7 | 3
V-14 | entities/en_01kdvdna20e008000000000020.json | "slot": "shape" | "slot": "moment" | 127
V-15 | scenes/SCENE/scene.json | "v":[1,0,0]} | "v":[1,0,0],"nits":0} | 11
"#;

#[test]
fn a_project_can_be_checked() {
    let folder = fresh("check");
    let check = |project: &Path| {
        let out = Command::new(env!("CARGO_BIN_EXE_kino"))
            .args([Path::new("check"), project])
            .output()
            .unwrap();
        let [answer, beside] = [out.stdout, out.stderr].map(|is| String::from_utf8(is).unwrap());
        (out.status.code().unwrap(), answer, beside)
    };
    let all = fs::read_dir(root().join("tests/projects")).unwrap();
    for project in all.map(|entry| entry.unwrap().path()) {
        if project.ends_with("format-99") {
            let (number, answer, beside) = check(&project);
            assert_eq!((number, answer.as_str()), (2, ""), "{beside}");
            assert!(beside.contains("a newer version wrote"), "{beside}");
        }
        if !project.is_dir() || project.ends_with("format-99") {
            continue;
        }
        let said = if project.ends_with("every-field") {
            // The picture that it names was never made.
            "entities/en_01kdvdna20e008000000000020.json, line 36: V-01 the picture \"cd34\" is not \
             there: assets/cd/cd34.* is missing\n  fix: put the file back, or take the picture out \
             of the material\nproblems: 1\n"
        } else {
            "problems: 0\n"
        };
        let number = i32::from(said.contains("V-01"));
        let said = (number, said.to_string(), String::new());
        assert_eq!(check(&project), said, "{}", project.display());
    }
    let mut every = files(&root().join("tests/projects/every-field"));
    every.insert("assets/cd/cd34.png".into(), b"the picture".to_vec());
    let write = |name: &str| {
        let project = folder.join(name);
        for (path, bytes) in &every {
            fs::create_dir_all(project.join(path).parent().unwrap()).unwrap();
            fs::write(project.join(path), bytes).unwrap();
        }
        project
    };
    // An asset that is not any more what its name says.
    let sum = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let asset = format!("assets/ba/{sum}.txt");
    let rows = BROKEN.trim().lines();
    let rows = rows.map(|line| line.split(" | ").collect::<Vec<_>>());
    for row in rows.chain([vec!["V-09", &asset, "", "abc and more", "1"]]) {
        let [rule, path, old, new, line] = row[..] else {
            panic!("{row:?}")
        };
        let path = path.replace("SCENE", "sc_01kdvdna02e008000000000002");
        let path = path.replace("FILM", "fi_01kdvdna01e008000000000001");
        let (project, mut new) = (write(rule), new.to_string());
        if !old.is_empty() {
            let text = fs::read_to_string(project.join(&path)).unwrap();
            assert!(text.contains(old), "{rule}: {text}");
            new = text.replacen(old, &new, 1);
        }
        fs::create_dir_all(project.join(&path).parent().unwrap()).unwrap();
        fs::write(project.join(&path), new).unwrap();
        let before = files(&project);
        let (number, answer, beside) = check(&project);
        assert_eq!((number, beside.as_str()), (1, ""), "{answer}");
        let begin = format!("{path}, line {line}: {rule} ");
        let lines: Vec<&str> = answer.lines().collect();
        let named = lines.iter().any(|line| line.starts_with(&begin));
        assert!(named, "{begin}\n{answer}");
        for two in lines[..lines.len() - 1].chunks(2) {
            assert!(two[0].contains(&format!(": {rule} ")), "{answer}");
            let fix = two[1].strip_prefix("  fix: ");
            assert!(fix.is_some_and(|fix| fix.len() > 3), "{answer}");
        }
        let count = format!("problems: {}", lines.len() / 2);
        assert_eq!(lines[lines.len() - 1], count);
        assert!(files(&project) == before);
    }
    let newer = write("newer");
    let text = r#"{"format":"project/9","name":"A"}"#;
    fs::write(newer.join("project.json"), text).unwrap();
    for (project, why) in [
        (newer, "newer version"),
        (folder.join("nowhere"), "no project.json"),
    ] {
        let (number, answer, beside) = check(&project);
        assert_eq!((number, answer.as_str()), (2, ""), "{beside}");
        assert!(beside.contains(why) && beside.contains("fix: "), "{beside}");
    }
}

/// Every piece of data that cannot be read is named with whose it is and which one.
#[test]
fn pieces_that_are_gone_or_damaged_are_named() {
    let project = fresh("pieces");
    for (path, bytes) in files(&root().join("tests/projects/every-field")) {
        fs::create_dir_all(project.join(&path).parent().unwrap()).unwrap();
        fs::write(project.join(path), bytes).unwrap();
    }
    let first = "assets/c5/c52e6cf3be167d9581359ed1c852b487ccc55d5dbb3c0bf9d343c420d060e42d.part";
    let second = "assets/2f/2fc5d97a1a5f779f72036bc4c09f6d95c2e902d6f390cc00bce6b685a97db6f4.part";
    let mut bytes = fs::read(project.join(first)).unwrap();
    bytes[3] ^= 1;
    fs::write(project.join(first), bytes).unwrap();
    fs::remove_file(project.join(second)).unwrap();
    let before = files(&project);
    let out = Command::new(env!("CARGO_BIN_EXE_kino"))
        .args([Path::new("check"), &project])
        .output()
        .unwrap();
    let answer = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(1), "{answer}");
    let data = "data/da_00000000000000000000000d01.json";
    for begin in [
        format!(
            "{data}, line 9: V-09 piece 1 of \"Points\" cannot be read: what is in {first} is not \
             what it was\n  fix: put the file back from a copy of the project\n"
        ),
        format!(
            "{data}, line 10: V-09 piece 2 of \"Points\" cannot be read: {second} is missing\n  \
             fix: "
        ),
    ] {
        assert!(answer.contains(&begin), "{begin}\n{answer}");
    }
    // The third is a picture that this project never had.
    assert!(
        answer.ends_with("problems: 3\n") && files(&project) == before,
        "{answer}"
    );
}

#[test]
fn what_another_version_wrote_is_said_and_not_written_over() {
    let folder = fresh("versions");
    let copy = |name: &str| {
        let to = folder.join(name);
        for (path, bytes) in files(&root().join("tests/projects").join(name)) {
            let path = to.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        to
    };
    let info = |project: &Path| {
        let kino = Command::new(env!("CARGO_BIN_EXE_kino"))
            .args([Path::new("info"), project])
            .output();
        String::from_utf8(kino.unwrap().stdout).unwrap()
    };
    let rename = folder.join("rename.txt");
    fs::write(&rename, "project.rename {\"name\":\"Later\"}\n").unwrap();

    let (older, newer) = (copy("format-1"), copy("format-99"));
    let said = info(&older);
    assert!(
        said.contains(
            "older formats: entity/1, film/1, location/1, motion/1, placements/1, project/1, scene/1, shots/1 (files: 12)"
        ),
        "{said}"
    );
    assert!(said.contains("calculated with: path 1, "), "{said}");
    assert!(info(&newer).contains("read only: a newer version wrote scenes/"));

    let before = files(&newer);
    let picture = root().join("tests/same-everywhere.txt");
    for args in [
        [Path::new("run"), &newer, &rename],
        [Path::new("add"), &newer, &picture],
    ] {
        let (number, said) = kino(&args);
        assert_eq!(number, 2, "{said}");
        assert!(said.contains("a newer version wrote scenes/"), "{said}");
    }
    assert!(files(&newer) == before && !newer.join(".history").exists());

    assert_eq!(run(&older, &rename).0, 0);
    assert!(!info(&older).contains("older formats"));
    assert!(older.join(".history/old/project-1/project.json").is_file());
}

#[test]
fn an_empty_file_is_named_and_nothing_is_written_to_it() {
    let folder = fresh("empty");
    let project = folder.join("project");
    let whole = files(&root().join("tests/projects/two-shots"));
    for (path, bytes) in &whole {
        let to = project.join(path);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::write(to, bytes).unwrap();
    }
    let rename = folder.join("rename.txt");
    fs::write(&rename, "project.rename {\"name\":\"Later\"}\n").unwrap();
    let set = folder.join("set.json");
    // Without its film, there are no frames to count.
    for (end, frames) in [
        ("film.json", 1),
        ("shots.jsonl", 0),
        ("placements.jsonl", 0),
    ] {
        let path = whole.keys().find(|path| path.ends_with(end)).unwrap();
        fs::write(project.join(path), "").unwrap();
        let named = path.to_str().unwrap().replace('\\', "/") + ", line 1: this file is empty";
        let says = |wanted: i32, args: &[&str]| {
            let mut args: Vec<_> = args.iter().map(Path::new).collect();
            args.insert(1, &project);
            let (number, said) = kino(&args);
            let mut lines = said.lines().map(|line| line.replace('\\', "/"));
            let named = lines.any(|line| line.starts_with(&named));
            assert!(number == wanted && named, "{args:?}: {number}, {said}");
        };
        says(0, &["info"]);
        says(frames, &["frames"]);
        says(0, &["set", "Scene 1", "-o", set.to_str().unwrap()]);
        if end != "placements.jsonl" {
            says(0, &["ask", "where", "Box", "0s"]);
        } else if pictures::has_card(&folder) {
            says_where_it_draws(&says, &folder);
        }
        says(0, &["run", rename.to_str().unwrap()]);
        assert!(files(&project)[path].is_empty());
        fs::write(project.join(path), &whole[path]).unwrap();
    }
}

/// Also those that make pictures say what is missing.
fn says_where_it_draws(says: &dyn Fn(i32, &[&str]), folder: &Path) {
    let to = |name: &str| folder.join(name).to_str().unwrap().to_string();
    let small = ["--from", "0", "--to", "0", "--size", "64x64", "-o"];
    let one = ["picture", "--frame", "0", "--size", "64x64", "-o"];
    says(0, &[&one[..], &[&to("a.png")]].concat());
    says(0, &[&["video"][..], &small, &[&to("a.mp4")]].concat());
}

#[test]
fn a_file_that_is_missing_is_named_by_every_command() {
    let folder = fresh("missing");
    let project = folder.join("project");
    pictures::changed(&project, &[]);
    let gone = "entities/en_01kdvdna05e008000000000005.json";
    fs::remove_file(project.join(gone)).unwrap();
    let says = |wanted: i32, args: &[&str]| {
        let mut args: Vec<_> = args.iter().map(Path::new).collect();
        args.insert(1, &project);
        let (number, said) = kino(&args);
        let named = said.contains(&format!("{gone}, which is missing"));
        assert!(number == wanted && named, "{args:?}: {number}, {said}");
    };
    says(0, &["info"]);
    says(0, &["frames"]);
    says(0, &["ask", "where", "Ball", "0s"]);
    let set = folder.join("set.json");
    says(1, &["set", "Scene 1", "-o", set.to_str().unwrap()]);
    if pictures::has_card(&folder) {
        says_where_it_draws(&says, &folder);
    }
}

#[test]
fn a_set_never_goes_into_the_place_of_a_folder() {
    let folder = fresh("set-folder");
    let project = root().join("tests/projects/two-shots");
    fs::create_dir_all(folder.join("there")).unwrap();
    for to in ["there", "there/"] {
        let to = PathBuf::from(format!("{}/{to}", folder.display()));
        let (number, said) = kino(&[
            "set".as_ref(),
            &project,
            "Scene 1".as_ref(),
            "-o".as_ref(),
            &to,
        ]);
        assert_eq!(number, 2, "{said}");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        assert_eq!(fs::read_dir(folder.join("there")).unwrap().count(), 0);
    }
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

#[test]
fn it_lists_every_frame_of_a_film() {
    let folder = fresh("frames");
    let project = root().join("tests/projects/two-shots");
    let frames = |project: &Path, film: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_kino"))
            .args([Path::new("frames"), project])
            .args(film)
            .output()
            .unwrap();
        let [table, said] = [out.stdout, out.stderr].map(|text| String::from_utf8(text).unwrap());
        (out.status.code().unwrap(), table, said)
    };
    let (number, table, said) = frames(&project, &[]);
    assert_eq!((number, said.as_str()), (0, ""));
    let lines: Vec<_> = table.lines().collect();
    assert_eq!(lines.len(), 97);
    assert_eq!(lines[0], "frame\tshot\tk\tflicks\tseconds");
    assert_eq!(lines[1], "0\t001-0010\t0\t0\t0.000000");
    assert_eq!(lines[60], "59\t001-0010\t59\t1734600000\t2.458333");
    assert_eq!(lines[61], "60\t001-0020\t0\t1764000000\t2.500000");
    assert_eq!(lines[96], "95\t001-0020\t35\t2793000000\t3.958333");
    let id = "fi_01kdvdna01e008000000000001";
    for film in ["Film", id] {
        assert_eq!(frames(&project, &[film]), (0, table.clone(), String::new()));
    }

    // Another film before it, one more of the same name, and in it a shot of a tenth of a frame.
    let new = folder.join("new");
    let more = folder.join("more.txt");
    let first = root().join("tests/commands/two-shots.txt");
    fs::write(&more, "film.create {\"name\":\"Film\"}\n").unwrap();
    assert_eq!((run(&new, &first).0, run(&new, &more).0), (0, 0));
    let (number, table, said) = frames(&new, &["Film"]);
    assert_eq!((number, table.as_str()), (1, ""));
    assert!(
        said.contains(id) && said.matches("fi_").count() == 2,
        "{said}"
    );
    let shots = new.join("films").join(id).join("shots.jsonl");
    let shot = |id, length, rest: &str| {
        format!(
            "{{\"id\":\"sh_0000000000000000000000000{id}\",\"order\":\"a0\",\"number\":\"{id}\",\"length\":{length},{rest}}}\n"
        )
    };
    let live = r#""kind":"live","scene":"sc_01kdvdna02e008000000000002""#;
    let text = [
        "{\"format\":\"shots/3\"}\n".into(),
        shot(1, 29_400_000, live),
        shot(2, 2_940_000, live),
        shot(3, 29_400_000, r#""kind":"blank""#),
        shot(4, 0, live),
    ];
    fs::write(&shots, text.concat()).unwrap();
    let (number, table, said) = frames(&new, &[id]);
    assert_eq!(number, 0);
    assert!(
        table.ends_with("seconds\n0\t1\t0\t0\t0.000000\n1\t3\t0\t-\t-\n"),
        "{table}"
    );
    assert_eq!(said, "not seen at 24 frames per second: 2, 4\n");

    assert_eq!(frames(&project, &["Films"]).0, 1);
    assert_eq!(frames(&folder.join("nowhere"), &[]).0, 1);
    assert_eq!(frames(&project, &["Film", "Film"]).0, 2);
    assert_eq!(kino(&[Path::new("frames")]).0, 2);
}

#[test]
fn a_scene_becomes_a_set() {
    let folder = fresh("set");
    let project = folder.join("project");
    let commands = root().join("tests/commands/two-shots.txt");
    assert_eq!(run(&project, &commands).0, 0);
    let before = files(&project);
    // The number it ends with, all it says, and the file.
    let set = |project: &Path, scene: &str, name: &str| {
        let file = folder.join(name);
        let out = Command::new(env!("CARGO_BIN_EXE_kino"))
            .args([
                Path::new("set"),
                project,
                Path::new(scene),
                Path::new("-o"),
                &file,
            ])
            .output()
            .unwrap();
        let said = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
        (out.status.code().unwrap(), said, fs::read(file).ok())
    };
    let scene = "sc_01kdvdna02e008000000000002";
    let first = set(&project, scene, "a.json");
    assert_eq!((first.0, first.1.as_str()), (0, "placed: 5, entities: 5\n"));
    assert!(
        first
            .2
            .as_ref()
            .unwrap()
            .starts_with(b"{\n  \"format\": \"set/31\",")
    );
    // One that is there already is replaced.
    fs::write(folder.join("b.json"), "old").unwrap();
    assert_eq!(set(&project, "Scene 1", "b.json"), first);
    assert_eq!(set(&project, "001", "c.json"), first);
    assert!(files(&project) == before);

    let (number, said, file) = set(&project, "Scene 9", "d.json");
    assert_eq!((number, file), (1, None), "{said}");
    let more = folder.join("more.txt");
    fs::write(&more, "seed 1\nscene.create {\"name\":\"Scene 1\"}\n").unwrap();
    assert_eq!(run(&project, &more).0, 0);
    let (number, said, _) = set(&project, "Scene 1", "d.json");
    assert_eq!((number, said.matches("sc_").count()), (1, 2), "{said}");

    let placements = project.join("scenes").join(scene).join("placements.jsonl");
    let mut text = fs::read_to_string(&placements).unwrap();
    text.push_str("{\"id\":\"zz_1\",\"what\":\"smoke\"}\n");
    fs::write(&placements, text).unwrap();
    let (number, said, file) = set(&project, scene, "e.json");
    assert_eq!((number, file), (0, first.2));
    assert!(said.contains("left out 1 line about"), "{said}");

    // The set that comes with the page is made this way.
    let blocks = folder.join("blocks");
    assert_eq!(run(&blocks, &root().join("tests/commands/blocks.txt")).0, 0);
    let (_, _, file) = set(&blocks, "Blocks", "blocks.json");
    let there = fs::read(root().join("packages/editor/src/sets/blocks.json")).unwrap();
    assert!(
        file.unwrap() == there,
        "make packages/editor/src/sets/blocks.json again"
    );

    let start = [Path::new("set"), &project];
    assert_eq!(kino(&start).0, 2);
    assert_eq!(kino(&[&start[..], &[Path::new("001")]].concat()).0, 2);
    let nowhere = folder.join("nowhere/a.json");
    let args = [&start[..], &[Path::new("002"), Path::new("-o"), &nowhere]].concat();
    assert_eq!(kino(&args).0, 2);
}

/// Kills the program in the middle, looks at what is there, and goes on with it.
#[cfg(unix)]
#[allow(clippy::disallowed_methods)]
fn kill_it(times: usize, commands: usize) {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    use kino_engine::{Files, Folder, History, Project, look, run_text};

    let folder = fresh(&format!("killed-{times}"));
    let mut text = String::from("seed 7\n");
    text +=
        "box = entity.create {\"name\":\"Box\",\"kind\":\"shape\",\"body\":{\"shape\":\"box\"}}\n";
    for i in 0..commands {
        text += &match i % 5 {
            0 => format!("scene.create {{\"name\":\"Scene {i}\"}}\n"),
            1 => "history.undo\n".into(),
            _ => format!("entity.rename {{\"entity\":\"$box\",\"name\":\"Box {i}\"}}\n"),
        };
    }
    // The project after each line. Nothing is there before the first command.
    let mut states = vec![Files::new(); 2];
    let after = |_, project: &Project, _: &mut History| {
        states.push(project.to_files());
        Ok(())
    };
    let (mut project, mut history) = Default::default();
    run_text(&mut project, &mut history, &Files::new(), &text, after).unwrap();

    let (commands, next) = (folder.join("commands.txt"), folder.join("next.txt"));
    fs::write(&commands, text).unwrap();
    fs::write(&next, "history.undo\nfilm.create {\"name\":\"Next\"}\n").unwrap();
    let start = Instant::now();
    assert_eq!(run(&folder.join("whole"), &commands).0, 0);
    let whole = start.elapsed();
    let mut middle = 0;
    for i in 0..times {
        let project = folder.join(i.to_string());
        let mut kino = Command::new(env!("CARGO_BIN_EXE_kino"))
            .args([Path::new("run"), &project, &commands])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (mut out, mut said) = (BufReader::new(kino.stdout.take().unwrap()), String::new());
        let mut later = whole * i as u32 / times as u32;
        if i % 2 == 1 {
            // From when something is saved, because after that it does not take long. Every
            // other time at once: the whole may have been measured while the machine was busy.
            out.read_line(&mut said).unwrap();
            later = if i % 4 == 1 {
                Duration::ZERO
            } else {
                later / 4
            };
        }
        std::thread::sleep(later);
        kino.kill().unwrap();
        out.read_to_string(&mut said).unwrap();
        kino.wait().unwrap();
        let last = said
            .lines()
            .rev()
            .find_map(|line| line.strip_prefix("saved up to line "));
        let saved: usize = last.map_or(0, |line| line.parse().unwrap());
        let found = look(&Folder::new(&project)).unwrap().files;
        // A new project may be there already, without any command.
        let begun = saved == 0 && found.len() == 1;
        assert!(begun || states[saved..].contains(&found), "{i}: {saved}");
        middle += usize::from(saved > 0 && !said.contains("commands: "));
        assert_eq!(run(&project, &next), (0, String::new()), "{i}");
        fs::remove_dir_all(&project).unwrap();
    }
    println!("{middle} of {times} were stopped after something was saved");
    assert!(middle > times / 10, "{middle}");
}

#[test]
#[cfg(unix)]
fn a_program_that_is_killed_loses_nothing_it_called_saved() {
    kill_it(20, 500);
}

#[test]
#[cfg(unix)]
#[ignore = "takes minutes: cargo test --release -p kino_cli -- --ignored"]
fn a_program_that_is_killed_two_hundred_times_loses_nothing() {
    kill_it(200, 5000);
}

#[test]
fn what_an_earlier_run_did_can_be_taken_back() {
    let folder = fresh("earlier");
    let project = folder.join("project");
    let good = root().join("tests/commands/two-shots.txt");
    let run_this = |text: &str| {
        fs::write(folder.join("text"), text).unwrap();
        run(&project, &folder.join("text"))
    };
    let rename = "project.rename {\"name\":\"Other\"}";
    assert_eq!(run(&project, &good).0, 0);
    let before = files(&project);
    assert_eq!(run_this(rename), (0, String::new()));
    assert!(files(&project) != before);

    // Whoever only looks, or is refused, writes nothing at all.
    let journal = || fs::read(project.join(".history/journal")).unwrap();
    let written = journal();
    assert_eq!(run_this("history.undo\nno").0, 1);
    assert_eq!(kino(&[Path::new("frames"), &project]).0, 0);
    assert!(journal() == written);
    assert_eq!(run_this("history.undo"), (0, String::new()));
    assert!(files(&project) == before);

    fs::write(
        project.join("project.json"),
        "{\"format\":\"project/1\",\"name\":\"Mine\"}",
    )
    .unwrap();
    let (number, said) = run_this(rename);
    assert!(
        number == 0 && said.contains("changed outside: project.json"),
        "{said}"
    );
    // The text itself lies there.
    let (number, said) = run(&folder, &good);
    assert_eq!(
        (number, said.contains("not a project")),
        (1, true),
        "{said}"
    );
    fs::remove_dir_all(&project).unwrap();
    let (number, said) = run(&folder, &good);
    assert!(
        number == 0 && said.contains("other files are in this folder too"),
        "{said}"
    );
}

#[test]
#[cfg(target_os = "linux")]
fn a_folder_that_cannot_be_written_to_says_so() {
    // Nobody can make a file there, not even the one who may do everything.
    let folder = Path::new("/proc/self/task");
    let folder = folder.join(
        fs::read_dir(folder)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .file_name(),
    );
    let good = root().join("tests/commands/two-shots.txt");
    let (number, said) = run(&folder.join("fdinfo/new"), &good);
    assert_eq!(number, 2, "{said}");
    assert!(
        said.contains("this folder cannot be written to: "),
        "{said}"
    );
}
