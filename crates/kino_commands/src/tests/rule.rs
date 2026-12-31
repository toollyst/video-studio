//! No command can break a rule, whatever it is.

use std::collections::{BTreeMap, BTreeSet};
use std::thread;

use kino_document::{Files, Is, Json, Place, Project, ShotId, Step};

use crate::tests::World;
use crate::tests::random::{Dice, envelope, some_command};
use crate::tests::value::{every_field, line, world};
use crate::*;

#[path = "../../../../tests/broken.rs"]
mod broken;
use broken::{TABLE, changed, changes, path_of, place, sets};

const CODES: [(&str, Code); 14] = [
    ("V-01", Code::UnknownId),
    ("V-02", Code::Cycle),
    ("V-03", Code::Pinned),
    ("V-04", Code::TimeOrder),
    ("V-05", Code::NoFirstTime),
    ("V-06", Code::BadNumber),
    ("V-07", Code::NotTheSun),
    ("V-08", Code::BadShot),
    ("V-10", Code::Locked),
    ("V-11", Code::NumberTaken),
    ("V-12", Code::AnchorCycle),
    ("V-13", Code::Released),
    ("V-14", Code::WrongSlot),
    ("V-15", Code::OutOfRange),
];
const POT: &str = "pl_01kdvdna0be00800000000000b";
const SHOT: &str = "sh_01kdvdna0pe00800000000000p";

/// Everything that is changed in a text like in the table, as one command.
fn command(text: &str) -> (&'static str, String) {
    let all = sets(text).into_iter().map(|(of, path, to)| {
        if of.starts_with("sh_") && path == [Step::Field("number")] {
            let args = format!(r#"{{"shot":"{of}","number":{}}}"#, to.unwrap());
            return format!(r#"{{"name":"shot.setNumber","args":{args}}}"#);
        }
        let path = path.iter().map(|step| match step {
            Step::At(at) => at.to_string(),
            Step::Field(name) => format!("\"{name}\""),
            Step::Name(name) => format!("\"{name}\""),
        });
        let path = path.collect::<Vec<_>>().join(",");
        let to = to.map_or(String::new(), |to| format!(r#","to":{to}"#));
        format!(r#"{{"name":"value.set","args":{{"of":"{of}","path":[{path}]{to}}}}}"#)
    });
    let all = all.collect::<Vec<_>>().join(",");
    ("batch", format!(r#"{{"name":"All","commands":[{all}]}}"#))
}

/// `every-field` after some changes that no command would make.
fn damaged(text: &str) -> World {
    let mut project = Project::open(&every_field()).unwrap().0;
    for change in changes(&project, text) {
        project.apply(change).unwrap();
    }
    world(&project.to_files())
}

#[test]
fn what_would_break_a_rule_is_not_done() {
    let mut world = world(&every_field());
    let before = world.project.clone();
    let mut seen = BTreeSet::new();
    for line in TABLE.lines() {
        // This number only goes back by itself.
        if line.contains("retiredNumbers") {
            continue;
        }
        let (name, args) = command(&changed(line));
        let refusal = world.run(name, &args).expect_err(line);
        let code = CODES
            .iter()
            .find(|(rule, _)| line.starts_with(rule))
            .unwrap()
            .1;
        assert_eq!(refusal.code, code, "{line}: {}", refusal.say);
        assert!(refusal.fix.is_some_and(|fix| !fix.is_empty()), "{line}");
        assert!(world.project == before && world.steps() == (0, 0), "{line}");
        seen.insert(refusal.code.as_str());
    }
    assert_eq!(seen.len(), 12);
}

/// Everything that is pinned and how it moves, but whether it is and what it is called.
fn pinned(project: &Project) -> BTreeMap<Place, (Json, Option<Json>)> {
    let all = project.placements.iter();
    let all =
        all.map(|(id, (scene, _))| (Place::Placement(*scene, *id), Place::Motion(*scene, *id)));
    let all = all.filter_map(|(at, motion)| {
        let mut is = project.record(&at)?;
        let Is::Object(fields) = &mut is.is else {
            return None;
        };
        let pinned = fields
            .iter()
            .any(|(name, is)| name == "pinned" && is.is == Is::Bool(true));
        fields.retain(|(name, _)| !["pinned", "label", "order"].contains(&&**name));
        pinned.then(|| (at, (is, project.record(&motion))))
    });
    all.collect()
}

#[test]
fn whatever_is_done_nothing_is_broken() {
    let run = |part: u64| {
        let (mut dice, mut refused, mut done) = (Dice(part), BTreeMap::new(), 0);
        let lines: Vec<&str> = TABLE.lines().collect();
        for round in 0..6 {
            let mut world = match round % 3 {
                0 => world(&every_field()),
                more => {
                    // One of them stays, one goes along with it, one follows, and the cut is locked.
                    let mut world = World::with_boxes(2 + more).0;
                    let mut ids = world.project.placements.keys();
                    let [a, b] = [ids.next_back().unwrap(), ids.next_back().unwrap()];
                    let film = world.project.films.keys().next().unwrap();
                    let text = format!(
                        r#"{b} parent {{"placement":"{a}"}} & {a} pinned true & {film} lock {{"what":["length"]}}"#
                    );
                    assert_eq!(set(&mut world, &text), Ok(0));
                    world
                }
            };
            for n in 0..2_500 {
                let steps = world.steps().0;
                let (name, args) = match dice.below(20) {
                    0 => ("history.undo", "{}".to_string()),
                    1 => ("history.redo", "{}".to_string()),
                    2 => (
                        "history.goTo",
                        format!(r#"{{"step":{}}}"#, dice.below(steps + 1)),
                    ),
                    3 => {
                        let at = dice.pick(&world.project.pointing()).unwrap();
                        (
                            "history.undoThis",
                            format!(r#"{{"records":["{}"]}}"#, at.id()),
                        )
                    }
                    4 if round % 3 == 0 => command(&changed(lines[dice.below(lines.len())])),
                    _ => some_command(&world.project, &mut dice)
                        .unwrap_or(("history.undo", "{}".into())),
                };
                let fixed = pinned(&world.project);
                let text = envelope(&world.project, name, &args);
                let said = world
                    .history
                    .run(&mut world.project, Envelope::read(&text).unwrap());
                match said {
                    Ok(_) => done += 1,
                    Err(refusal) => *refused.entry(refusal.code.as_str()).or_insert(0) += 1,
                }
                // These lead to where it was before, which is always fine.
                if !["history.undo", "history.redo", "history.goTo"].contains(&name) {
                    for (at, is) in fixed {
                        let motion = match at {
                            Place::Placement(scene, id) => Place::Motion(scene, id),
                            _ => at,
                        };
                        let Some(mut now) = world.project.record(&at) else {
                            // It went away with what it was.
                            let of = is.0.get("entity").and_then(|is| is.is.text());
                            let of = of.and_then(kino_document::EntityId::parse).unwrap();
                            assert!(!world.project.entities.contains_key(&of), "{text}");
                            continue;
                        };
                        if let Is::Object(fields) = &mut now.is {
                            fields.retain(|(name, _)| {
                                !["pinned", "label", "order"].contains(&&**name)
                            });
                        }
                        assert!((now, world.project.record(&motion)) == is, "{text}");
                    }
                }
                let broken = world.project.broken().clone();
                assert!(broken.is_empty(), "{text}: {broken:?}");
                if n % 100 == 99 {
                    world.project.check();
                    let broken = &world.project.broken();
                    assert!(broken.is_empty(), "{text}: {broken:?}");
                }
            }
        }
        (refused, done)
    };
    let parts: Vec<_> = (0..4)
        .map(|part| thread::spawn(move || run(part)))
        .collect();
    let (mut refused, mut done) = (BTreeSet::new(), 0);
    for part in parts {
        let (codes, count) = part.join().unwrap();
        refused.extend(codes.into_keys());
        done += count;
    }
    assert!(done >= 20_000, "{done}");
    let missing: Vec<_> = CODES
        .iter()
        .filter(|(_, code)| !refused.contains(code.as_str()))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

/// Does what a text like in the table says, and counts what is broken then.
fn set(world: &mut World, text: &str) -> Result<usize, Code> {
    let (name, args) = command(text);
    let done = world.run(name, &args).map_err(|refusal| refusal.code)?;
    assert!(!done.is_empty(), "{text}");
    Ok(world.project.broken().len())
}

/// What was broken before stops nobody, and can be repaired one after another.
#[test]
fn a_damaged_project_can_be_repaired() {
    let mut world = damaged(&format!(
        "{POT} entity \"en_00000000000000000000000009\" & {SHOT} length 0 & \
         sc_01kdvdna02e008000000000002 location \"lo_00000000000000000000000009\""
    ));
    for (text, left) in [
        ("en_01kdvdna05e008000000000005 name \"Chest\"", Ok(3)),
        (&format!("{POT} label \"Pot\""), Ok(3)),
        (&format!("{SHOT} length 1764000000"), Ok(2)),
        (&format!("{SHOT} length -1"), Err(Code::BadShot)),
    ] {
        assert_eq!(set(&mut world, text), left, "{text}");
    }
    for (name, left) in [("history.undo", 3), ("history.redo", 2)] {
        world.run(name, "{}").unwrap();
        assert_eq!(world.project.broken().len(), left);
    }
}

/// The rules do not stop the way back. When something else does, nothing is different, and what
/// is broken neither.
#[test]
fn many_steps_lead_back_to_a_damaged_project_or_none_does() {
    let pot = format!("{POT} entity \"en_00000000000000000000000009\"");
    let mut world = damaged(&format!("{pot} & {SHOT} length 0"));
    let first = world.project.clone();
    assert_eq!(first.broken().len(), 2);
    for (text, left) in [
        (format!("{SHOT} length 1764000000"), 1),
        (format!("{POT} entity \"en_01kdvdna05e008000000000005\""), 0),
        (format!("{POT} label \"Pot\""), 0),
    ] {
        assert_eq!(set(&mut world, &text), Ok(left), "{text}");
    }
    let last = world.project.clone();
    // Somebody else took the shot out, so the first step cannot be taken back.
    world.project.shots.remove(&ShotId::parse(SHOT).unwrap());
    let before = world.project.clone();
    let go = |world: &mut World, to| world.run("history.goTo", &format!(r#"{{"step":{to}}}"#));
    go(&mut world, 0).unwrap_err();
    assert!(world.project == before);

    world.project = last.clone();
    go(&mut world, 0).unwrap();
    assert!(world.project == first);
    go(&mut world, 3).unwrap();
    assert!(world.project == last);
}

/// Whatever the table breaks, one command can put it right again.
#[test]
fn whatever_is_broken_can_be_repaired() {
    let fine = Project::open(&every_field()).unwrap().0;
    for row in TABLE.lines() {
        let text = changed(row);
        let (project, history) = (fine.clone(), History::default());
        let mut world = World { project, history };
        for change in changes(&fine, &text) {
            world.project.apply(change).unwrap();
        }
        world.project.check();
        assert!(!world.project.broken().is_empty(), "{row}");
        let as_it_was = text.split(" & ").map(|one| {
            let mut words = one.trim().split(' ');
            let (of, path) = (words.next().unwrap(), words.next().unwrap());
            if path == "retiredNumbers" {
                // This only grows, so the shot has to have another one.
                return format!("{SHOT} number \"900\"");
            }
            let record = fine.record(&place(&fine, of)).unwrap();
            let is = path_of(path);
            let is = is
                .iter()
                .try_fold(&record, |is, step| match (step, &is.is) {
                    (Step::At(at), Is::List(all)) => all.get(*at),
                    (Step::Field(name), _) => is.get(name),
                    (Step::Name(name), _) => is.get(name),
                    _ => None,
                });
            format!("{of} {path} {}", is.map_or("-".into(), line))
        });
        let as_it_was = as_it_was.collect::<Vec<_>>().join(" & ");
        assert_eq!(set(&mut world, &as_it_was), Ok(0), "{row}");
        world.project.check();
        assert!(world.project.broken().is_empty(), "{row}");
    }
}

/// A release without a number of its own can get one or go away, as the check says. All others
/// stay as they are, also then.
#[test]
fn a_release_with_a_wrong_number_can_be_repaired() {
    // `1a 5c` is the first with the hash `a` and the fifth with `c`.
    let list = |all: &str| {
        let one = |one: &str| format!(r#"{{"number":{},"hash":"{}"}}"#, &one[..1], &one[1..]);
        format!(
            "releases [{}]",
            all.split(' ').map(one).collect::<Vec<_>>().join(",")
        )
    };
    let no = Err(Code::Released);
    let location = "lo_01kdvdna03e008000000000003";
    for of in ["en_01kdvdna20e008000000000020", location] {
        for (before, repair) in [
            ("1a 0b 5c", "releases.1.number 2"),
            ("1a 5b 5c", "releases.1.number 2"),
            ("1a 5b 5c", "releases.2.number 2"),
            ("1a 0b 5c", &list("1a 5c")),
            ("1a 5b 5c", &list("1a 5b")),
            ("1a 5b 5c", &list("1a 2b 3c")),
        ] {
            let mut world = damaged(&format!("{of} {}", list(before)));
            let own = |one: &kino_document::Broken| one.fix.contains("a number of its own");
            assert!(world.project.broken().iter().map(own).eq([true]));
            // Nor can a wrong one take the number of another one.
            for wrong in ["0.hash \"d\"", "0.number 2", "1.number 1"] {
                let text = format!("{of} releases.{wrong}");
                assert_eq!(set(&mut world, &text), no, "{before} {text}");
            }
            let gone = format!("{of} {}", list("3b 5c"));
            assert_eq!(set(&mut world, &gone), no, "{before}");
            let text = format!("{of} {repair}");
            assert_eq!(set(&mut world, &text), Ok(0), "{before} {text}");
            // From now on nothing in it changes.
            let text = format!("{of} releases.1.hash \"d\"");
            assert_eq!(set(&mut world, &text), no);
        }
    }
    // Also when somebody holds on to it, one step after another.
    let pin = "sh_01kdvdna0qe00800000000000q pins.1.release";
    let mut world = damaged(&format!("{location} releases.0.number 0 & {pin} 0"));
    for (text, left) in [
        (format!("{location} {}", list("0a 1b")), 1),
        (format!("{pin} 1"), 1),
        (format!("{location} {}", list("1b")), 0),
    ] {
        assert_eq!(set(&mut world, &text), Ok(left), "{text}");
    }
}

/// Two shots with one number are repaired as the check says: each of them can have another one,
/// or go away. The other one keeps the number, and nobody gets it again after that.
#[test]
fn a_number_that_two_shots_have_can_be_given_up_by_either() {
    let other = "sh_01kdvdna0qe00800000000000q";
    let twice = format!(
        "{SHOT} number \"A-7\" & {other} number \"a-7\" & fi_01kdvdna01e008000000000001 lock -"
    );
    for (first, second) in [(SHOT, other), (other, SHOT)] {
        for delete in [false, true] {
            let mut world = damaged(&twice);
            let fix = |one: &kino_document::Broken| one.fix.contains("shot.setNumber");
            assert!(world.project.broken().iter().map(fix).eq([true, true]));
            let retired = |world: &World| {
                let films = world.project.films.values();
                let mut all = films.flat_map(|film| &film.retired_numbers);
                all.any(|number| number.eq_ignore_ascii_case("a-7"))
            };
            if delete {
                let args = format!(r#"{{"shot":"{first}"}}"#);
                world.run("shot.delete", &args).unwrap();
                assert!(world.project.broken().is_empty());
            } else {
                assert_eq!(set(&mut world, &format!("{first} number \"900\"")), Ok(0));
            }
            assert!(!retired(&world));
            assert_eq!(set(&mut world, &format!("{second} number \"901\"")), Ok(0));
            assert!(retired(&world));
            let again = set(&mut world, &format!("{second} number \"A-7\""));
            assert_eq!(again, Err(Code::NumberTaken));
            world.project.check();
            assert!(world.project.broken().is_empty());
        }
    }
}

/// What a command says is about what it would break, and not about what was broken before.
#[test]
fn the_new_one_is_said() {
    let (q, s) = (
        format!("{POT} at.q [0,0,0,2]"),
        format!("{POT} at.s [0,0,1]"),
    );
    for (before, then) in [(&q, &s), (&s, &q)] {
        let (name, args) = command(then);
        let say = damaged(before).run(name, &args).unwrap_err().say;
        assert_eq!(say.contains("size"), then == &s, "{say}");
    }
}

/// What only looks as if it broke something can be done.
#[test]
fn what_people_have_to_be_able_to_do_is_done() {
    const DONE: &str = r#"
shot.delete {"shot":"SECOND"}
history.undoThis {"records":["SECOND"]}
shot.setNumber {"shot":"SECOND","number":"7"}
history.undoThis {"records":["SECOND"]}
film.setFormat {"film":"FILM","fps":[1000,1]}
motion.setPointAt {"placement":"MOVING","point":"pt_00000000000000000000000001","t":705700000,"p":[0,900,0]}
motion.setPointAt {"placement":"MOVING","point":"pt_00000000000000000000000002","t":706100000,"p":[0,1,0]}
placement.rotate {"placement":"CAMERA","q":[0.0000005,0.6,0,0.8000005]}
value.set {"of":"FIRST","path":["skip"],"to":-705600000}
shot.split {"id":"sh_00000000000000000000000009","film":"FILM","t":352800000}
shot.join {"front":"FIRST","back":"sh_00000000000000000000000009"}
value.set {"of":"FIRST","path":["camera"]}"#;
    let mut world = World::new();
    let project = &world.project;
    let shots: Vec<_> = project.shots.iter().collect();
    let mut done = DONE.to_string();
    for (name, id) in [
        ("FIRST", shots[0].0.to_string()),
        ("SECOND", shots[1].0.to_string()),
        ("FILM", shots[0].1.0.to_string()),
        ("CAMERA", shots[0].1.1.camera.unwrap().to_string()),
        (
            "MOVING",
            project.motions.keys().next().unwrap().1.to_string(),
        ),
    ] {
        done = done.replace(name, &id);
    }
    for line in done.trim().lines() {
        let (name, args) = line.split_once(' ').unwrap();
        if let Err(why) = world.run(name, args) {
            panic!("{line}: {why:?}");
        }
        assert!(world.project.broken().is_empty(), "{line}");
    }
    let again = Project::open(&world.project.to_files()).unwrap().0;
    assert!(again.broken().is_empty());
    assert!(run_file(&Files::new(), "a = film.create {\"name\":\"Empty\"}\n").is_ok());
}

/// Ten thousand placements, of which a third goes along with another one and a tenth moves, and
/// two thousand shots. Only what a check needs is measured, not the command itself:
/// `cargo nextest run -p kino_commands --release --run-ignored only --no-capture -E 'test(looked_at)'`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn a_change_is_looked_at_at_once() {
    // The command, the kind and the number of the first record, how far on the next one is, and
    // the rest. Nothing goes along with those from the second half on that are not a third.
    const DONE: &str = r#"
placement.move pl 0 7 {"placement":"ID","p":[N,1,2]}
motion.setPointAt pl 0 10 {"placement":"ID","point":"pt_00000000000000000000090NNN","t":70560000,"p":[N,0,1]}
value.set pl 0 9 {"of":"ID","path":["label"],"to":"N"}
placement.delete pl 5000 3 {"placement":"ID"}
shot.delete sh 0 5 {"shot":"ID"}
batch pl 5000 3 {"placement":"ID"}"#;
    let mut files = run_file(
        &Files::new(),
        include_str!("../../../../tests/commands/two-shots.txt"),
    )
    .unwrap()
    .files;
    let (scene, film) = (
        "sc_01kdvdna02e008000000000002",
        "fi_01kdvdna01e008000000000001",
    );
    let id = |kind: &str, n: usize| format!("{kind}_{n:026}");
    let mut placed = "{\"format\":\"placements/6\"}\n".to_string();
    for n in 0..10_000 {
        let parent = format!(r#","parent":{{"placement":"{}"}}"#, id("pl", n / 2));
        let parent = if n % 3 == 1 { &parent } else { "" };
        let id = id("pl", n);
        placed += &format!(
            "{{\"id\":\"{id}\",\"entity\":\"en_01kdvdna05e008000000000005\",\"order\":\"a{n:05}V\"{parent}}}\n"
        );
        if n % 10 == 0 {
            let [take, layer, a, b] = [("tk", 0), ("ly", 0), ("pt", 0), ("pt", 1)]
                .map(|(kind, more)| format!("{kind}_{:026}", n * 2 + more));
            let motion = format!(
                r#"{{"format":"motion/13","placement":"{id}","active":"{take}","takes":[{{"id":"{take}","range":[0,9],"layers":[{{"id":"{layer}","position":{{"path":{{"points":[{{"id":"{a}","p":[0,0,0],"t":0}},{{"id":"{b}","p":[1,0,0],"t":705600000}}]}}}}}}]}}]}}"#
            );
            files.insert(format!("scenes/{scene}/motion/{id}.json"), motion.into());
        }
    }
    files.insert(format!("scenes/{scene}/placements.jsonl"), placed.into());
    let mut shots = "{\"format\":\"shots/2\"}\n".to_string();
    for n in 0..2_000 {
        shots += &format!(
            "{{\"id\":\"{}\",\"order\":\"a{n:05}V\",\"number\":\"{n}\",\"kind\":\"live\",\"scene\":\"{scene}\",\"length\":705600000}}\n",
            id("sh", n)
        );
    }
    files.insert(format!("films/{film}/shots.jsonl"), shots.into());
    files.retain(|path, _| !path.contains("/motion/pl_01"));
    let mut world = world(&files);
    assert_eq!(
        (world.project.placements.len(), world.project.shots.len()),
        (10_000, 2_000)
    );
    let start = std::time::Instant::now();
    world.project.check();
    println!(
        "everything: {:?}, broken: {}",
        start.elapsed(),
        world.project.broken().len()
    );

    let mut slow = Vec::new();
    for line in DONE.trim().lines() {
        let [what, kind, first, every, args] = line.splitn(5, ' ').collect::<Vec<_>>()[..] else {
            panic!("{line}")
        };
        let [first, every]: [usize; 2] = [first, every].map(|number| number.parse().unwrap());
        let args = |n: usize| {
            let args = args.replace("ID", &id(kind, first + n * every));
            let args = args.replace("NNN", &format!("{n:03}"));
            args.replace('N', &n.to_string())
        };
        let mut times = Vec::new();
        for n in 0..if what == "batch" { 20 } else { 200 } {
            let mut text = args(n);
            if what == "batch" {
                let all = (200 + n * 50..300 + n * 50).map(args);
                let all = all.map(|args| format!(r#"{{"name":"placement.delete","args":{args}}}"#));
                let all = all.collect::<Vec<_>>().join(",");
                text = format!(r#"{{"name":"All","commands":[{all}]}}"#);
            }
            let before = world.project.clone();
            let touched = world.run(what, &text).expect(&text);
            let was: Vec<_> = touched.iter().map(|at| (*at, before.was(at))).collect();
            let start = std::time::Instant::now();
            world.project.check_changed(&was, &BTreeSet::new());
            times.push(start.elapsed());
            if what == "batch" {
                world.run("history.undo", "{}").unwrap();
            }
        }
        times.sort();
        let half = times[times.len() / 2];
        println!("{what}: half {half:?}, all {:?}", times[times.len() - 1]);
        if what != "batch" && half > std::time::Duration::from_micros(200) {
            slow.push(what);
        }
    }
    assert!(slow.is_empty(), "{slow:?}");
}
