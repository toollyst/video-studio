//! Projects with a number that nothing can have. They are opened, and it is said what is wrong.

use std::collections::BTreeSet;
use std::path::Path;

use kino_document::{Files, Is, Json, Project};
use kino_store::{Folder, look};

use crate::answer::answer;
use crate::problems::{Lines, check, problems};

#[path = "../../../../tests/limits.rs"]
mod limits;
use limits::{TABLE, limits, named};

const DATA: &str = "data/da_00000000000000000000000d01.json";

type Assets = Vec<(String, Vec<u8>)>;

fn every_field() -> (Files, Assets) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects/every-field");
    let files = look(&Folder::new(&folder)).unwrap().files;
    let data = Project::open(&files).unwrap().0.data;
    let parts = data.values().flat_map(|data| &data.parts);
    let mut assets: Assets = parts
        .map(|piece| piece.hash.path())
        .map(|path| (path.clone(), std::fs::read(folder.join(path)).unwrap()))
        .collect();
    // The picture that this project names was never made.
    assets.push(("assets/cd/cd34.png".into(), b"the picture".to_vec()));
    (files, assets)
}

/// What stands there in a record.
fn inside(json: Json, path: &[Json]) -> Option<Json> {
    path.iter().try_fold(json, |json, step| match json.is {
        Is::List(mut all) => Some(all.swap_remove(line(step).parse().ok()?)),
        _ => json.get(step.is.text()?).cloned(),
    })
}

fn line(json: &Json) -> String {
    let mut line = String::new();
    json.write_line(&mut line);
    line.trim_end().into()
}

#[test]
fn what_nothing_can_be_is_said_with_its_line_and_can_be_corrected() {
    let (files, assets) = every_field();
    let fine = Project::open(&files).unwrap().0;
    assert_eq!(check(&fine, &files, assets.iter().cloned()).1, 0);
    let mut seen = BTreeSet::new();
    for (name, _, _, set) in limits(TABLE) {
        if !seen.insert(name) {
            continue;
        }
        let args = Json::read(&set, 1).unwrap();
        let of = args.get("of").unwrap().is.text().unwrap();
        let at = fine.place(of).unwrap();
        let path: Vec<Json> = args.get("path").unwrap().clone().to().unwrap();
        let mut project = fine.clone();
        let change = project.change_of(at, &path, args.get("to").cloned());
        project.apply(change.unwrap()).unwrap();
        let files = project.to_files();
        let mut project = Project::open(&files).unwrap().0;
        assert!(project.to_files() == files, "{name}");

        let lines = Lines::of(&project, &files);
        let said = |project: &Project| {
            let all: Vec<Json> = problems(project, &lines, &[])
                .get("problems")
                .unwrap()
                .clone()
                .to()
                .unwrap();
            let rule = |one: &Json| one.get("rule").and_then(|rule| rule.is.text()) == Some("V-15");
            all.into_iter().filter(rule).collect::<Vec<_>>()
        };
        let [one] = &said(&project)[..] else {
            panic!("{name}: {:?}", project.broken())
        };
        let is = |field: &str| one.get(field).unwrap();
        let word = |field: &str| is(field).is.text().unwrap().to_string();
        let (file, number) = (word("file"), line(is("line")));
        assert_eq!((word("of"), line(is("stops"))), (of.into(), "false".into()));
        let begin = format!("{file}, line {number}: V-15 {}\n", word("say"));
        let there = str::from_utf8(&files[&file]).unwrap();
        let there = there.lines().nth(number.parse::<usize>().unwrap() - 1);
        let steps: Vec<Json> = is("path").clone().to().unwrap();
        let last = steps.iter().rev().find_map(|step| step.is.text()).unwrap();
        let last = format!("\"{last}\"");
        assert!(there.unwrap().contains(&last), "{name}: {there:?} {last}");

        let mut present = assets.clone();
        if name == "picture" {
            let path = named("assets/c5/$asset.png");
            present.push((path, assets[0].1.clone()));
        }
        let (text, count) = check(&project, &files, present.into_iter());
        let whole = format!("{begin}  fix: {}\nproblems: 1\n", word("fix"));
        assert_eq!((text, count), (whole, 1), "{name}");

        // As it was.
        let was = inside(fine.record(&at).unwrap(), &path);
        let was = was.map_or(String::new(), |was| format!(r#","to":{}"#, line(&was)));
        let way = line(args.get("path").unwrap());
        let command = format!(
            r#"{{"name":"value.set","by":"pe_me","scope":"all","args":{{"of":"{of}","path":{way}{was}}}}}"#
        );
        let (mut history, mut drag) = Default::default();
        let answer = answer(&mut project, &mut history, &mut drag, &command);
        assert!(answer.starts_with(r#"{"changed""#), "{name}: {answer}");
        assert!(said(&project).is_empty() && project.broken().is_empty());
    }
    assert_eq!(seen, kino_document::range::LIMITS.into_iter().collect());
}

/// One reason is one line, and it says what helps.
#[test]
fn what_is_wrong_with_data_is_said_once() {
    let (files, assets) = every_field();
    let (first, second) = (&assets[0].0, &assets[1].0);
    let back = "put the file back from a copy of the project";
    let whole = "piece 1 of \"Points\" is whole, but not 36 bytes come out of it";
    let torn = "bytes would tear apart something, each has";
    let known = "in \"Points\" (da_00000000000000000000000d01)";
    let divides = "correct \"full\", or give \"item\" a number that divides all of them";
    for (old, new, broken, wanted) in [
        (
            "\"word\": 12",
            "\"word\": 300",
            None,
            format!(
                "{DATA}, line 7: V-15 \"word\" goes from 1 to 255, {known}\n  fix: write a number from 1 to 255\n"
            ),
        ),
        (
            "\"item\": 12",
            "\"item\": 7",
            None,
            format!("{DATA}, line 9: V-15 a piece of 24 {torn} 7, {known}\n  fix: {divides}\n"),
        ),
        (
            "\"full\":12",
            "\"full\":13",
            None,
            format!("{DATA}, line 10: V-15 a piece of 13 {torn} 12, {known}\n  fix: {divides}\n"),
        ),
        (
            "\"full\":24",
            "\"full\":36",
            None,
            format!("{DATA}, line 9: V-09 {whole}\n  fix: correct its \"full\" to 24\n"),
        ),
        (
            "",
            "",
            Some(first),
            format!(
                "{DATA}, line 9: V-09 piece 1 of \"Points\" cannot be read: what is in {first} is not what it was\n  fix: {back}\n"
            ),
        ),
        // Nobody knows this one.
        (
            "2fc5d97a",
            "2fc5d97b",
            Some(second),
            format!(
                "{second}, line 1: V-09 what is in {second} is not what it was: its SHA-256 is SUM\n  fix: put it back from a copy of the project, or delete it when nothing needs it\n\
             {DATA}, line 10: V-09 piece 2 of \"Points\" cannot be read: {} is missing\n  fix: {back}\n",
                second.replace("2fc5d97a", "2fc5d97b")
            ),
        ),
    ] {
        let (mut files, mut assets) = (files.clone(), assets.clone());
        let text = String::from_utf8(files[DATA].clone()).unwrap();
        assert!(text.contains(old));
        files.insert(DATA.into(), text.replace(old, new).into());
        let mut sum = String::new();
        for (path, bytes) in &mut assets {
            if Some(&*path) == broken {
                bytes[3] ^= 1;
                sum = kino_store::sum(bytes);
            }
        }
        let project = Project::open(&files).unwrap().0;
        let (text, count) = check(&project, &files, assets.into_iter());
        let count = format!("problems: {count}\n");
        assert_eq!(text, wanted.replace("SUM", &sum) + &count);
    }
}
