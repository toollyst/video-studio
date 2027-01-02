//! Whether every answer looks the way its description says. The types of the web side are
//! made from that description.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use kino_commands::{About, Kind, Shape, about};
use kino_document::{Files, Is, Json};

use super::*;

use crate::tests::here::random::{Dice, some_args};

const MOVE: &str = r#"{"args":{"placement":"PL","p":[1,2,3]}}"#;

pub(crate) fn files(project: &str) -> Files {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects");
    let root = root.join(project);
    let (mut files, mut folders) = (Files::new(), vec![PathBuf::new()]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(root.join(&folder)).unwrap() {
            let path = folder.join(entry.unwrap().file_name());
            if root.join(&path).is_dir() {
                folders.push(path);
            } else {
                let name = path.to_string_lossy().replace('\\', "/");
                files.insert(name, std::fs::read(root.join(&path)).unwrap());
            }
        }
    }
    files
}

/// Whether a value looks like this, and which part does not.
fn fits(shape: &Shape, json: &Json) -> Result<(), String> {
    let whole = |text: &str| text.parse::<i64>().is_ok();
    let right = match (shape, &json.is) {
        (Shape::Any, _) | (Shape::OrNull(_), Is::Nothing) => true,
        (Shape::OrNull(of) | Shape::Named(_, of), _) => return fits(of, json),
        (Shape::Text, Is::Text(_)) | (Shape::Yes, Is::Bool(_)) => true,
        (Shape::Id(kind), Is::Text(text)) => text.starts_with(&format!("{kind}_")),
        (Shape::Word(all), Is::Text(text)) => all.contains(&text.as_str()),
        (Shape::Number, Is::Number(_)) => true,
        (Shape::Whole | Shape::Time | Shape::Count, Is::Number(text)) => whole(text),
        (Shape::Row(count, of), Is::List(all)) if all.len() == *count => {
            return all.iter().try_for_each(|one| fits(of, one));
        }
        (Shape::List(of), Is::List(all)) => return all.iter().try_for_each(|one| fits(of, one)),
        (Shape::Group(parts), Is::Object(all)) => {
            for (name, value) in all {
                let part = parts.iter().find(|part| part.name == name);
                let part = part.ok_or_else(|| format!("nobody said there is a \"{name}\""))?;
                fits(&part.is, value).map_err(|why| format!("{name}: {why}"))?;
            }
            let there = |name| all.iter().any(|(other, _)| other == name);
            let missing = parts.iter().find(|part| part.needed && !there(part.name));
            return missing.map_or(Ok(()), |part| Err(format!("no \"{}\"", part.name)));
        }
        (Shape::Either(all), _) => {
            let mut why = Vec::new();
            for one in *all {
                match fits(one, json) {
                    Ok(()) => return Ok(()),
                    Err(not) => why.push(not),
                }
            }
            return Err(why.join(" / "));
        }
        _ => false,
    };
    right
        .then_some(())
        .ok_or_else(|| format!("{json:?} is not {shape}"))
}

/// Calls it the way the page does. Says whether it was done or answered.
fn call(engine: &mut Engine, of: &About, args: &str) -> bool {
    let text = format!(r#"{{"name":"{}","args":{args}}}"#, of.name);
    let said = match of.kind {
        // It has to be waited for.
        Kind::Question
            if ["view.inBox", "shot.seen", "view.meter", "shot.compareCalc"].contains(&of.name) =>
        {
            pollster::block_on(engine.ask_drawn(&text)).unwrap()
        }
        Kind::Question => engine.ask(&text),
        Kind::App => engine.play(&text),
        // Only the first is that of the command itself, and others are inside a list of commands.
        _ => engine.run(&text.replacen(r#","args""#, r#","by":"pe_me","args""#, 1)),
    };
    let json = Json::read(&said, 1).unwrap();
    if let Err(why) = fits(&of.returns, &json) {
        panic!("{} {args}: {why}\n{said}", of.name);
    }
    for what in ["command", "question"] {
        let unknown = format!("there is no {what} \\\"{}\\\"", of.name);
        assert!(!said.contains(&unknown), "{said}");
    }
    !said.starts_with(r#"{"refused""#)
}

#[test]
fn every_answer_looks_as_described() {
    let mut engine = match pollster::block_on(Engine::start()) {
        Ok(engine) => engine,
        Err(GpuError::NoCard(_)) if std::env::var_os("KINO_GPU").is_none() => return,
        Err(e) => panic!("{e}"),
    };
    // The page itself does these, and the engine only hears where it went.
    let page = ["step", "toShot", "toPoint", "toStart", "toEnd", "setSound"];
    let page = page.map(|name| format!("play.{name}"));
    let here = |one: &&About| {
        let plays = one.name.starts_with("play.") && page.iter().all(|name| name != one.name);
        one.kind != Kind::App || plays
    };
    let all: Vec<&About> = about().filter(here).collect();
    let find = |name: &str| *all.iter().find(|one| one.name == name).unwrap();
    let mut done: BTreeMap<&str, usize> = all.iter().map(|one| (one.name, 0)).collect();
    let mut dice = Dice(19);
    for round in 0..15 {
        engine
            .open(&files(["two-shots", "eight-placed"][round % 2]))
            .unwrap();
        let placement = engine.project.placements.keys().next().unwrap().to_string();
        let (first, (film, shot)) = engine.project.shots.iter().next().unwrap();
        let half = format!("sh_{:026}", 100 + round);
        let camera = shot.camera.unwrap();
        let held = engine.project.entities.keys().next().unwrap();
        let key = format!(r#""of":"{placement}","field":"at.s","t":0"#);
        let of = format!(r#""placement":"{camera}""#);
        let new = format!(r#"{of},"take":"tk_{0:026}","layer":"ly_{0:026}""#, 200);
        let some = [
            // By chance a camera hardly ever follows something else that is there.
            (
                "camera.follow",
                &format!(r#"{{{new},"target":"{placement}"}}"#)[..],
            ),
            // By chance hardly any camera has a part to take away.
            (
                "camera.setRig",
                &format!(r#"{{{new},"level":"arm","values":{{"length":2}}}}"#)[..],
            ),
            // By chance nearly all that one could be sharp on is somewhere else.
            (
                "camera.setFocus",
                &format!(r#"{{"camera":"{camera}","distance":3}}"#),
            ),
            (
                "camera.deleteSpan",
                &format!(r#"{{{of},"level":"arm","span":0}}"#),
            ),
            (
                "motion.setPointAt",
                &format!(r#"{{{new},"t":0,"p":[1,2,3],"point":"pt_{:026}"}}"#, 200),
            ),
            // By chance hardly any moment is one at which something has a size.
            (
                "placement.growBy",
                &format!(r#"{{"placement":"{placement}","by":1.5,"t":0}}"#),
            ),
            ("drag.begin", r#"{"name":"placement.move"}"#),
            ("drag.update", &MOVE.replace("PL", &placement)),
            [("drag.commit", "{}"), ("drag.cancel", "{}")][round / 2 % 2],
            (
                "history.undoThis",
                &format!(r#"{{"records":["{placement}"]}}"#),
            ),
            // By chance no text is a time.
            (
                "time.read",
                &format!(
                    r#"{{"text":"705","as":"{}","film":"{film}"}}"#,
                    ["film", "start"][round / 2 % 2]
                ),
            ),
            ("amount.read", r#"{"text":"3.2+50cm","as":"length"}"#),
            (
                "camera.lens",
                r#"{"sensor":[36,24],"aspect":1.8,"angle":40}"#,
            ),
            (
                "camera.exposure",
                &format!(r#"{{"camera":"{camera}","t":0,"shot":"{first}"}}"#),
            ),
            // By chance the scene, the moment and from where it is seen hardly ever go together.
            (
                "view.landing",
                &format!(
                    r#"{{"entity":"{held}","film":"{film}","n":0,"point":[0.5,0.5],"aspect":1.8}}"#
                ),
            ),
            // By chance two shots hardly ever belong together.
            (
                "shot.split",
                &format!(r#"{{"id":"{half}","film":"{film}","t":352800000}}"#),
            ),
            (
                "shot.roll",
                &format!(r#"{{"front":"{first}","back":"{half}","by":35280000}}"#),
            ),
            // The half stands between two others now and then, and only where it was made it goes
            // on with the first one.
            if round % 2 == 0 {
                (
                    "shot.slide",
                    &format!(r#"{{"shot":"{half}","by":-29400000}}"#),
                )
            } else {
                (
                    "shot.join",
                    &format!(r#"{{"front":"{first}","back":"{half}"}}"#),
                )
            },
            // By chance nothing has keys that these could be about.
            (
                "motion.setValueKey",
                &format!(r#"{{{key},"take":"tk_{round:026}","layer":"ly_{round:026}"}}"#),
            ),
            (
                "motion.setKeyShape",
                &format!(r#"{{{key},"shape":"line"}}"#),
            ),
            (
                "motion.goWith",
                &format!(
                    r#"{{"of":"{placement}","keys":[{{"field":"at.s","at":[0]}}],"marker":null}}"#
                ),
            ),
            (
                "motion.moveKeys",
                &format!(r#"{{"of":"{placement}","from":0,"by":35280000}}"#),
            ),
            (
                "motion.copyKeys",
                &format!(
                    r#"{{"from":"{placement}","keys":[{{"field":"at.s","at":[35280000]}}],"to":"{placement}","t":0}}"#
                ),
            ),
            ("motion.deleteKeys", &format!("{{{key}}}")),
            // By chance the shots or the cameras are mostly gone before.
            (
                "shot.cutTo",
                &format!(r#"{{"id":"sh_{round:026}","film":"{film}","t":0,"camera":"{camera}"}}"#),
            ),
        ];
        // Only the first project has a path, and by chance it is mostly gone before too.
        let path = r#""placement":"pl_01kdvdna0ae00800000000000a""#;
        let point = "pt_01kdvdna0ge00800000000000g";
        let bent = [
            (
                "motion.setPointShape",
                format!(r#"{{{path},"point":"{point}","shape":"corner"}}"#),
            ),
            (
                "motion.setPointName",
                format!(r#"{{{path},"point":"{point}","name":"Corner"}}"#),
            ),
            (
                "motion.movePoints",
                format!(r#"{{{path},"points":["{point}"],"by":[1,0,0]}}"#),
            ),
            (
                "motion.insertPoint",
                format!(r#"{{{path},"after":"{point}","u":0.5,"point":"pt_{round:026}"}}"#),
            ),
            (
                "motion.deletePoints",
                format!(r#"{{{path},"points":["{point}"]}}"#),
            ),
        ];
        let layers = [
            ("layer.add", ""),
            ("layer.set", r#","weight":0.5"#),
            ("layer.reorder", r#","index":0"#),
            ("layer.fade", r#","t":705600000,"len":352800000"#),
            ("layer.delete", ""),
        ];
        let layers = layers.map(|(name, more)| {
            let id = format!("ly_{:026}", 100 + round);
            (name, format!(r#"{{{path},"layer":"{id}"{more}}}"#))
        });
        let turned = [
            ("motion.setFacing", r#","kind":"along""#),
            ("motion.tryAs", r#","as":"axes""#),
            ("motion.toAxes", ""),
            ("motion.toPath", ""),
        ];
        let turned = turned.map(|(name, more)| (name, format!("{{{path}{more}}}")));
        let bent = bent.into_iter().chain(layers).chain(turned);
        let paced = [
            ("setPointTime", r#""point":"PT","t":1000000000"#),
            ("setSpeed", r#""from":"PT","speed":5"#),
            ("setStay", r#""point":"PT","stay":9000000"#),
            ("setArrive", r#""point":"PT","to":900"#),
            ("setLeave", r#""point":"PT","to":"slow""#),
            ("evenSpeed", ""),
            ("clearPointTime", r#""point":"PT""#),
        ];
        let paced = paced.map(|(name, args)| {
            let args = [path, &args.replace("PT", point)].join(",");
            let args = format!("{{{}}}", args.trim_end_matches(','));
            (format!("motion.{name}"), args)
        });
        let paced = paced
            .iter()
            .map(|(name, args)| (name.as_str(), args.as_str()));
        let some = some.into_iter().chain(paced);
        let some = some.map(|(name, args)| (name, args.to_string()));
        for (name, args) in some.chain(bent) {
            let one = find(name);
            *done.entry(one.name).or_default() += usize::from(call(&mut engine, one, &args));
        }
        for one in &all {
            for _ in 0..20 {
                let Some(args) = some_args(one, &engine.project, &mut dice, 0) else {
                    break;
                };
                *done.entry(one.name).or_default() += usize::from(call(&mut engine, one, &args));
            }
        }
    }
    assert!(done.values().all(|times| *times > 0), "{done:?}");
}
