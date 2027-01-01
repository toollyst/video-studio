//! What a film looks like stays as it is, also in a newer version. Each way of calculating
//! pictures has one small picture for every number it ever had.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use kino_document::WAYS;
use kino_engine::{Engine, Files, FilmFrames, Picture, Project, run_file, sum};

use crate::pictures::{compared, engine, root, write};

const COMMANDS: &str = include_str!("../../../../tests/commands/ways.txt");
/// The numbers that were in a version somebody could get, each with the sum of its picture.
/// Nothing but a new version writes here, and no line of it changes again.
const RELEASED: &str = include_str!("../../../../tests/images/ways/released.txt");

fn file(name: &str, number: i64) -> PathBuf {
    root().join(format!("tests/images/ways/{name}-{number}.png"))
}

/// The film of that way, with that number for its only shot.
fn picture(engine: &mut Engine, name: &str, number: i64) -> Picture {
    let own = format!(
        "\nshot.setCalc {{\"shot\":\"${name}_shot\",\"name\":\"{name}\",\"to\":{number}}}\n"
    );
    let files = run_file(&Files::new(), &(COMMANDS.to_owned() + &own));
    let files = files.unwrap().files;
    engine.open(&files).unwrap();
    let project = Project::open(&files).unwrap().0;
    let film = project.films.iter().find(|(_, film)| film.name == name);
    let frames = FilmFrames::of(&project, *film.unwrap().0).unwrap();
    let drawn = engine.picture_of_film(&frames, 0, None, 320, 180);
    pollster::block_on(drawn).unwrap().unwrap().0
}

/// What to say about the ways that changed, each with whether somebody has that number already.
fn advice(changed: &BTreeMap<(&str, i64), bool>) -> String {
    let is = |name: &str| changed.keys().any(|(one, _)| *one == name);
    let mut text = String::new();
    for ((name, number), released) in changed {
        // What changes every color changes everything, and what gives light all that is in it.
        if *name != "color" && is("color") || *name == "shadow" && is("light") {
            continue;
        }
        text += &format!("\n\"{name}\" {number} looks different. ");
        text += &if *released {
            format!(
                "There are films that were made with it, so {number} has to stay as it was. \
                 Give the new way a number of its own, in WAYS in kino_document/src/calc.rs"
            )
        } else {
            "Nobody has it yet. If the new one is right: cargo xtask test --accept".to_owned()
        };
    }
    text
}

#[test]
fn every_number_of_a_way_looks_as_it_always_did() {
    let Some(mut engine) = engine() else { return };
    let card = engine.card_name().to_owned();
    let released = kino_math::map(RELEASED.lines().filter_map(|line| {
        let (what, sum) = line.rsplit_once(' ')?;
        Some((what.to_owned(), sum.to_owned()))
    }));
    let mut changed = BTreeMap::new();
    let mut numbers = 0;
    for way in WAYS.iter().filter(|way| way.pictures) {
        for &number in way.knows {
            let is = picture(&mut engine, way.name, number);
            let (file, known) = (
                file(way.name, number),
                released.get(&format!("{} {number}", way.name)),
            );
            numbers += usize::from(known.is_some());
            if known.is_none() && std::env::var_os("KINO_ACCEPT").is_some() {
                write(&file, &is);
                continue;
            }
            if let Some(known) = known {
                let there = fs::read(&file).unwrap();
                assert_eq!(sum(&there), *known, "{}", file.display());
            }
            if let Some(why) = compared(&file, &is, &card) {
                let now = root().join(format!("target/pictures/{}-{number}.png", way.name));
                write(&now, &is);
                eprintln!("{} {number}: {why}, {}", way.name, now.display());
                changed.insert((way.name, number), known.is_some());
            }
        }
    }
    assert!(changed.is_empty(), "{}", advice(&changed));
    assert_eq!(numbers, released.len(), "one that was there is gone");
}

#[test]
fn it_says_which_number_to_raise() {
    let all = |names: &[(&'static str, bool)]| {
        advice(&kino_math::map(
            names.iter().map(|&(name, there)| ((name, 1), there)),
        ))
    };
    let light = all(&[("light", true), ("shadow", true)]);
    assert!(light.contains("\"light\" 1 looks different"), "{light}");
    assert!(light.contains("number of its own"), "{light}");
    assert!(!light.contains("shadow"), "{light}");
    let color = all(&[("color", false), ("light", false), ("sky", false)]);
    assert!(color.contains("\"color\"") && color.contains("--accept"));
    assert_eq!(color.matches("looks different").count(), 1);
}
