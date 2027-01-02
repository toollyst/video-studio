//! A number is taken as it is, or refused with what is possible. Nothing makes another one of it.

use std::collections::BTreeMap;
use std::ops::Range;

use kino_document::{Is, Json};

use crate::tests::World;
use crate::tests::random::{Dice, some_command};
use crate::tests::value::{every_field, line, world};
use crate::*;

/// The way to every number in there.
fn numbers(json: &Json, way: &mut Vec<String>, all: &mut Vec<Vec<String>>) {
    match &json.is {
        Is::Number(_) => all.push(way.clone()),
        Is::List(list) => {
            for (at, one) in list.iter().enumerate() {
                way.push(at.to_string());
                numbers(one, way, all);
                way.pop();
            }
        }
        Is::Object(rows) => {
            for (name, one) in rows {
                way.push(name.clone());
                numbers(one, way, all);
                way.pop();
            }
        }
        _ => {}
    }
}

/// The same with another number there.
fn with(json: &Json, way: &[String], to: &str) -> Json {
    let Some((first, rest)) = way.split_first() else {
        return Is::Number(to.into()).into();
    };
    match json.is.clone() {
        Is::List(mut all) => {
            let at: usize = first.parse().unwrap();
            all[at] = with(&all[at], rest, to);
            Is::List(all).into()
        }
        Is::Object(mut all) => {
            for (name, one) in &mut all {
                if name == first {
                    *one = with(one, rest, to);
                }
            }
            Is::Object(all).into()
        }
        _ => unreachable!(),
    }
}

/// Where two such numbers may do the same, and why.
fn is_said(name: &str, way: &str, args: &Json) -> bool {
    // Before and after everything that happens nothing changes any more.
    let moment = ["t", "T", "now", "own"].contains(&way);
    // Only where it points matters, and not how far.
    let points = ["q.#", "along.#", "around.#"].contains(&way);
    // With nothing to do it for, nothing is done.
    let none = ["placements", "points"].iter().any(|of| {
        let all = args.get(of);
        all.is_some_and(|all| matches!(&all.is, Is::List(all) if all.is_empty()))
    });
    let fits = |what: &str| {
        args.get("fit")
            .is_some_and(|is| is.is == Is::Text(what.into()))
    };
    moment
        || points
        || none
        // As long as it says: it goes from the beginning of the scene then.
        || (name, way) == ("layer.fade", "len")
        // How far along the axis does not matter to a turn.
        || (name, way) == ("placement.turnBy", "about.#")
        // How far aside of that way something is does not matter to growing along it.
        || (name, way) == ("placement.growBy", "about.#") && args.get("along").is_some()
        // After all that happens there is nothing to come later or to go away.
        || name == "scene.insertTime" && way == "d"
        || name == "scene.removeTime" && ["from", "to"].contains(&way)
        // Somebody said that the length of the film counts, or that of the scene.
        || name.starts_with("shot.") && (way == "to" && fits("film") || way == "until" && fits("scene"))
        // It goes as far as it can.
        || args.get("nearest").is_some_and(|is| is.is == Is::Bool(true))
        // What was said at one moment alone does not take longer.
        || name == "motion.stretch" && ["rate", "from"].contains(&way)
        // Nothing is followed any more, however softly.
        || name == "camera.follow" && args.get("kind").is_some_and(|is| is.is == Is::Text("off".into()))
        // A moon that is there already stays as it is.
        || name == "scene.applyLook" && args.get("moon").is_some_and(|is| is.is == Is::Bool(true))
        // What is looked at in a take that somebody brings along is not a number of the picture.
        || (name, way) == ("scene.applySet", "set.motions.#.takes.#.range.#")
}

/// Gives every number of so many commands as two that nobody needs, one much further away than the
/// other. When both of them do the same, whoever gave them hears nothing of what was made of them.
fn shaken(seeds: Range<u64>, commands: usize) {
    let mut silent: BTreeMap<String, String> = BTreeMap::new();
    let mut asked = 0;
    for seed in seeds {
        let mut dice = Dice(seed);
        let mut it = match seed % 2 {
            0 => World::new(),
            _ => world(&every_field()),
        };
        for _ in 0..commands {
            let Some((name, args)) = some_command(&it.project, &mut dice) else {
                continue;
            };
            let json = Json::read(&args, 1).unwrap();
            let (mut all, before) = (Vec::new(), it.project.clone());
            if name != "batch" {
                numbers(&json, &mut Vec::new(), &mut all);
            }
            for way in all {
                let is_place = |s: &&String| s.parse::<usize>().is_ok();
                let short = way.iter().map(|s| if is_place(&s) { "#" } else { s });
                let short = short.collect::<Vec<_>>().join(".");
                if is_said(name, &short, &json) {
                    continue;
                }
                for sign in ["", "-"] {
                    asked += 1;
                    let [a, b] = ["1000000000000", "10000000000000"].map(|to| {
                        let mut one = World {
                            project: before.clone(),
                            history: History::default(),
                        };
                        let args = line(&with(&json, &way, &format!("{sign}{to}")));
                        one.run(name, &args).ok()?;
                        // What it left as it was says why.
                        one.history
                            .take_left()
                            .is_empty()
                            .then(|| one.project.to_files())
                    });
                    if a.is_some() && a == b {
                        silent.insert(format!("{name} {sign}{short}"), args.clone());
                    }
                }
            }
            let _ = it.run(name, &args);
        }
    }
    assert!(silent.is_empty(), "{silent:#?}");
    assert!(asked > commands, "{asked}");
}

#[test]
fn no_number_becomes_another_one_in_silence() {
    shaken(0..10, 100);
}

/// The same for half a minute, when it is made for speed.
#[test]
#[ignore = "takes long"]
fn no_number_becomes_another_one_in_silence_for_long() {
    shaken(0..60, 200);
}
