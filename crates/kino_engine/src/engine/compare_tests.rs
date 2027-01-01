//! What another way of calculating would change, before it is used.

use std::path::Path;

use kino_document::{Field, Is};

use super::choose_tests::engine;
use super::*;
use crate::differ::difference;
use crate::{Folder, look};

const A: &str = "sh_01kdvdna0pe00800000000000p";
const B: &str = "sh_01kdvdna0qe00800000000000q";

fn open() -> Option<Engine> {
    let mut engine = engine()?;
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/projects/two-shots"
    );
    engine
        .open(&look(&Folder::new(Path::new(folder))).unwrap().files)
        .unwrap();
    Some(engine)
}

fn compared(engine: &mut Engine, shot: &str, name: &str, to: i64) -> Json {
    let asked = format!(
        r#"{{"name":"shot.compareCalc","args":{{"shot":"{shot}","name":"{name}","to":{to}}}}}"#
    );
    Json::read(&pollster::block_on(engine.ask_drawn(&asked)).unwrap(), 1).unwrap()
}

fn of<T: Field + Default>(json: &Json, name: &str) -> T {
    json.get(name).unwrap().clone().to().unwrap()
}

fn frames(json: &Json) -> Vec<(i64, f64)> {
    let Is::List(all) = &json.get("frames").unwrap().is else {
        panic!("{json:?}")
    };
    all.iter()
        .map(|one| (of(one, "n"), of(one, "far")))
        .collect()
}

fn small(engine: &mut Engine, shot: &str, n: i64, calc: &str) -> Picture {
    let of = format!(r#"{{"shot":"{shot}","n":{n}{calc}}}"#);
    let drawn = engine.small_picture(Small::read(&of).unwrap(), None);
    pollster::block_on(drawn).unwrap().unwrap().1
}

fn run(engine: &mut Engine, name: &str, args: &str) {
    let said = engine.run(&format!(
        r#"{{"name":"{name}","by":"pe_me","args":{args}}}"#
    ));
    assert!(!said.contains("refused"), "{said}");
}

#[test]
fn it_says_what_the_pictures_say_and_changes_nothing() {
    let Some(mut engine) = open() else { return };
    let degree = engine.project.usual.work().compare.degree;
    let before = engine.project.clone();
    for (shot, all) in [(A, [0, 30, 59]), (B, [0, 18, 35])] {
        let said = compared(&mut engine, shot, "light", 2);
        assert_eq!(
            (of::<i64>(&said, "is"), of::<bool>(&said, "own")),
            (1, false)
        );
        assert!(!of::<bool>(&said, "waits"));
        let frames = frames(&said);
        assert!(frames.iter().map(|(n, _)| *n).eq(all));
        let mut most = 0.0_f64;
        for (n, far) in frames {
            let now = small(&mut engine, shot, n, "");
            let other = small(&mut engine, shot, n, r#","calc":{"light":2}"#);
            assert_eq!((now.width, now.height), (480, 270));
            let is = difference(&now, &other, degree);
            assert!((is - far).abs() < 1e-6 && is > 0.01, "{n}: {is} {far}");
            most = most.max(is);
        }
        assert!((of::<f64>(&said, "far") - most).abs() < 1e-6);
        // What is calculated as it is now looks as it does now.
        let said = compared(&mut engine, shot, "light", 1);
        assert_eq!(of::<f64>(&said, "far"), 0.0);
    }
    assert_eq!(engine.project, before);
}

#[test]
fn a_shot_with_its_own_number_looks_as_before_and_no_other() {
    let Some(mut engine) = open() else { return };
    let all = [(A, 0), (A, 30), (B, 0), (B, 18)];
    let film = *engine.project.films.keys().next().unwrap();
    let look = |engine: &mut Engine| {
        let small = all.map(|(shot, n)| small(engine, shot, n, ""));
        let frames = FilmFrames::of(&engine.project, film).unwrap();
        let whole = [0, 30, 60, 78].map(|n| {
            let picture = engine.picture_of_film(&frames, n, None, 320, 180);
            pollster::block_on(picture).unwrap().unwrap().0
        });
        (small, whole)
    };
    let (small, whole) = look(&mut engine);
    let own = format!(r#"{{"shot":"{A}","name":"light","to":1}}"#);
    run(&mut engine, "shot.setCalc", &own);
    assert!(look(&mut engine) == (small.clone(), whole.clone()));
    run(&mut engine, "project.setCalc", r#"{"name":"light","to":2}"#);
    let (now, film_now) = look(&mut engine);
    for i in 0..4 {
        let is_own = i < 2;
        assert_eq!(now[i] == small[i], is_own, "{i}");
        assert_eq!(film_now[i] == whole[i], is_own, "{i}");
    }
    // It is told, and what would change if it went along.
    let said = engine.ask(r#"{"name":"project.calc"}"#);
    let own = format!(r#""pictures":true,"shots":[{{"shot":"{A}","is":1}}]"#);
    assert!(said.contains(&own), "{said}");
    for (shot, is, own) in [(A, 1, true), (B, 2, false)] {
        let said = compared(&mut engine, shot, "light", 2);
        assert_eq!(
            (of::<i64>(&said, "is"), of::<bool>(&said, "own")),
            (is, own)
        );
        assert_eq!(of::<f64>(&said, "far") > 0.01, own);
    }
    // Without its own it is as all others.
    let none = format!(r#"{{"shot":"{A}","name":"light"}}"#);
    run(&mut engine, "shot.setCalc", &none);
    let (now, _) = look(&mut engine);
    assert!(now[0] != small[0]);
}

#[test]
fn what_cannot_be_compared_is_refused_with_the_reason() {
    let Some(mut engine) = open() else { return };
    let gone = A.replace("0p", "9p");
    for (shot, name, to, why) in [
        (A, "light", 7, "\"light\" 7 is not known here"),
        (A, "facing", 1, "\"name\" cannot be \"facing\""),
        (A, "smell", 1, "\"name\" cannot be \"smell\""),
        (&*gone, "light", 2, "there is no shot"),
    ] {
        let said = compared(&mut engine, shot, name, to);
        let why_not: String = of(said.get("refused").unwrap(), "say");
        assert!(why_not.contains(why), "{why_not}");
    }
    // A shot has nothing of its own that moves things.
    for (name, why) in [("lens", "cannot be"), ("light", "known is 1, 2")] {
        let said = engine.run(&format!(
            r#"{{"name":"shot.setCalc","by":"pe_me","args":{{"shot":"{A}","name":"{name}","to":9}}}}"#
        ));
        assert!(said.contains("refused") && said.contains(why), "{said}");
    }
}
