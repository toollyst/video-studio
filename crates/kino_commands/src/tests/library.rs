//! What things are called, what they count as, copies of them, and taking them away.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::time::Instant;

use kino_document::{EntityId, Field, Files, PlacementId, Project, SceneId, is_id};
use kino_evaluate::whereabouts;
use kino_math::Time;

use crate::tests::World;
use crate::tests::random::Dice;
use crate::tests::value::{every_field, line, world};
use crate::{Code, run_file};

const BOX: &str = "en_01kdvdna05e008000000000005";

fn id<T>(text: &str, parse: impl Fn(&str) -> Option<T>) -> T {
    parse(text).unwrap_or_else(|| panic!("{text}"))
}

fn go(world: &mut World, name: &str, args: &str) {
    if let Err(why) = world.run(name, args) {
        panic!("{name} {args}: {why:?}");
    }
}

/// A scene in which the entity "Many" stands `count` times: every third one moves, and every
/// tenth one goes along with the one before. A box goes along with one of them, a camera looks at
/// another one and follows a third, and a shot is filmed by "Many" too when it is a camera.
fn many(count: usize) -> (World, Vec<PlacementId>) {
    let mut text = String::from(
        r#"seed 1767225600000
film = film.create {"name":"Film"}
set = scene.create {"name":"S","locationName":"L"}
many = entity.create {"name":"Many","kind":"camera"}
box = entity.create {"name":"Box","kind":"shape","body":{"shape":"box"}}
other = entity.create {"name":"Other","kind":"camera"}
"#,
    );
    for n in 0..count {
        let drop = format!(r#""scene":"$set","entity":"$many","p":[{n},0,2],"q":[0,1,0,0]"#);
        _ = writeln!(text, "m{n} = placement.drop {{{drop}}}");
        if n % 3 == 1 {
            let at = |t: u32, x: usize| {
                format!(r#"motion.setPointAt {{"placement":"$m{n}","t":{t},"p":[{x},1,0]}}"#)
            };
            _ = writeln!(text, "{}\n{}", at(0, n), at(705_600_000, n + 5));
        }
        if n % 10 == 9 {
            let on = n - 1;
            _ = writeln!(
                text,
                r#"placement.setParent {{"placement":"$m{n}","parent":"$m{on}"}}"#
            );
        }
    }
    text.push_str(
        r#"on = placement.drop {"scene":"$set","entity":"$box","p":[0,3,0]}
placement.setParent {"placement":"$on","parent":"$m4"}
eye = placement.drop {"scene":"$set","entity":"$other","p":[0,1,9]}
motion.setFacing {"placement":"$eye","kind":"at","target":"$m7"}
behind = placement.drop {"scene":"$set","entity":"$other","p":[0,1,12]}
camera.follow {"placement":"$behind","target":"$m1"}
shot.add {"film":"$film","scene":"$set","camera":"$m2","length":705600000}
shot.add {"film":"$film","scene":"$set","camera":"$eye","length":705600000}
"#,
    );
    let ran = run_file(&Files::new(), &text).unwrap_or_else(|why| panic!("{why:?}"));
    let project = Project::open(&ran.files).unwrap().0;
    let named = |name: &str| {
        let entity = project.entities.values().find(|one| one.name == name);
        let entity = entity.unwrap().id;
        let all = project.placements.iter();
        all.filter(move |(_, (_, one))| one.entity == entity)
            .map(|(id, _)| *id)
            .collect::<Vec<_>>()
    };
    let others = [named("Box"), named("Other")].concat();
    (world(&ran.files), others)
}

fn delete_many(world: &mut World, more: &str) {
    let entities = world.project.entities.values();
    let id = entities.clone().find(|one| one.name == "Many").unwrap().id;
    go(
        world,
        "entity.delete",
        &format!(r#"{{"entity":"{id}"{more}}}"#),
    );
}

#[test]
fn what_is_deleted_goes_everywhere_and_comes_back_as_it_was() {
    let (mut world, others) = many(30);
    let before = world.project.to_files();
    let broken = world.project.broken().clone();
    let time = Time::from_flicks(352_800_000);
    let places = |world: &World| {
        let all = others.iter().map(|id| {
            let is = whereabouts(&world.project, *id, time).unwrap();
            (is.p, is.facing)
        });
        all.collect::<Vec<_>>()
    };
    let was = places(&world);
    delete_many(&mut world, &format!(r#","t":{}"#, time.flicks()));
    assert_eq!(world.project.placements.len(), 3);
    assert!(world.project.motions.len() <= 2);
    assert!(*world.project.broken() == broken);
    let cameras = world.project.shots.values();
    let cameras: Vec<_> = cameras.map(|(_, shot)| shot.camera.is_some()).collect();
    assert_eq!(cameras.iter().filter(|there| **there).count(), 1);
    // The box is where it was then. Whoever looks or follows has come to where that ended.
    for (axis, was) in places(&world)[0].0.iter().zip(was[0].0) {
        assert!((axis - was).abs() < 1e-9, "{axis} {was}");
    }
    let text = |files: &Files| {
        let all = files.values().map(|bytes| String::from_utf8_lossy(bytes));
        all.collect::<String>()
    };
    assert!(!text(&world.project.to_files()).contains("Many"));
    assert_eq!(world.steps(), (1, 0));
    go(&mut world, "history.undo", "{}");
    assert!(world.project.to_files() == before);
    go(&mut world, "history.redo", "{}");
    assert_eq!(world.project.placements.len(), 3);
}

/// One after another they come to the same: what stays does not know how the others went.
#[test]
fn all_at_once_is_the_same_as_one_after_another() {
    let (mut at_once, _) = many(12);
    let (mut each, _) = many(12);
    delete_many(&mut at_once, "");
    let all = each.project.placements.iter();
    let many: Vec<_> = all
        .filter(|(_, (_, one))| each.project.entities[&one.entity].name == "Many")
        .map(|(id, _)| *id)
        .collect();
    for id in many {
        go(
            &mut each,
            "placement.delete",
            &format!(r#"{{"placement":"{id}"}}"#),
        );
    }
    delete_many(&mut each, "");
    let near = |a: &World, b: &World| {
        let all = a.project.placements.keys().zip(b.project.placements.keys());
        all.for_each(|(one, other)| {
            let is = |world: &World| whereabouts(&world.project, *one, Time::default()).unwrap();
            assert_eq!(one, other);
            let (a, b) = (is(a), is(b));
            for (a, b) in a.p.iter().zip(b.p).chain(a.facing.iter().zip(b.facing)) {
                assert!((a - b).abs() < 1e-9, "{one}: {a} {b}");
            }
        });
    };
    near(&at_once, &each);
}

#[test]
fn what_others_still_need_is_not_deleted() {
    let mut world = world(&every_field());
    let entity = |name: &str| {
        let all = world.project.entities.values();
        all.clone().find(|one| one.name == name).unwrap().id
    };
    let group = world.project.within.values().next().unwrap();
    let (group, inside) = (group.0, group.1.entity);
    assert_ne!(entity("Truck"), group);
    let before = world.project.clone();
    let why = world.run("entity.delete", &format!(r#"{{"entity":"{inside}"}}"#));
    let why = why.unwrap_err();
    assert_eq!(why.code, Code::UnknownId);
    assert!(
        why.say.contains(&format!("{inside}, which is not there")),
        "{why:?}"
    );
    assert!(world.project == before);
    // A group goes with all that stands in it.
    go(
        &mut world,
        "entity.delete",
        &format!(r#"{{"entity":"{group}"}}"#),
    );
    assert!(world.project.within.iter().all(|(_, (of, _))| *of != group));
    assert!(world.project.within.len() < before.within.len());
    assert!(
        world.project.broken().is_empty(),
        "{:?}",
        world.project.broken()
    );
    go(&mut world, "history.undo", "{}");
    assert!(world.project == before);
    let args = format!(r#"{{"id":"{}","entity":"{group}"}}"#, NEW);
    let why = world.run("entity.duplicate", &args).unwrap_err();
    assert!(why.say.contains("is a group"), "{why:?}");
}

const NEW: &str = "en_00000000000000000000000077";

#[test]
fn a_copy_has_everything_and_shares_nothing() {
    let mut world = world(&every_field());
    let truck = world.project.entities.values();
    let truck = truck.clone().find(|one| one.name == "Truck").unwrap();
    let (old, order) = (truck.id, truck.order.clone());
    let written = line(&truck.write());
    let ids = |project: &Project| {
        let mut all = Vec::new();
        for bytes in project.to_files().values() {
            let text = String::from_utf8_lossy(bytes);
            let own = text.split("\"id\":").skip(1);
            all.extend(own.filter_map(|rest| {
                let id = rest.trim_start().get(1..30)?;
                is_id(id).then(|| id.to_string())
            }));
        }
        all
    };
    let before = ids(&world.project);
    let args = format!(r#"{{"id":"{NEW}","entity":"{old}"}}"#);
    go(&mut world, "entity.duplicate", &args);
    let new = id(NEW, EntityId::parse);
    let copy = world.project.entities[&new].clone();
    assert_eq!(copy.name, "Truck 2");
    let next = world.project.entities.values().map(|one| &one.order);
    assert_eq!(next.filter(|one| **one > order).min(), Some(&copy.order));
    // The same text but for the ids, the name and the place in the row.
    let hidden = |text: &str| {
        let mut out = text.to_string();
        for at in text.match_indices("_").map(|(at, _)| at) {
            if let Some(id) = at.checked_sub(2).and_then(|at| text.get(at..at + 29))
                && is_id(id)
            {
                out = out.replace(id, &format!("{}_", &id[..2]));
            }
        }
        out
    };
    let same = line(&copy.write())
        .replace("Truck 2", "Truck")
        .replace(&*format!(r#""order":{}"#, line(&copy.order.write())), "")
        .replace(NEW, &old.to_string());
    let was = written.replace(&*format!(r#""order":{}"#, line(&order.write())), "");
    assert_eq!(hidden(&same), hidden(&was));
    let after = ids(&world.project);
    let all: BTreeSet<_> = after.iter().collect();
    assert!(
        after.len() > before.len() + 5,
        "{} {}",
        after.len(),
        before.len()
    );
    assert_eq!(
        all.len() - before.iter().collect::<BTreeSet<_>>().len(),
        after.len() - before.len()
    );
    // The programs came along, each with the text it had.
    let codes = |of: EntityId| {
        let all = world.project.codes.iter();
        let all = all.filter(move |((is, _), _)| *is == of);
        all.map(|(_, text)| text.clone()).collect::<Vec<_>>()
    };
    let mut texts = [codes(old), codes(new)];
    texts.iter_mut().for_each(|all| all.sort());
    assert!(!texts[0].is_empty() && texts[0] == texts[1]);
    let opened = Project::open(&world.project.to_files()).unwrap().0;
    assert!(opened == world.project);
    let args = format!(r#"{{"entity":"{old}","by":"Somebody","license":"MIT"}}"#);
    go(&mut world, "entity.setSourceInfo", &args);
    assert_eq!(world.project.entities[&new], copy);
}

#[test]
fn the_next_name_has_the_next_number() {
    let mut world = World::new();
    let mut dice = Dice(5);
    let mut copy = |world: &mut World, of: &str| {
        let all = world.project.entities.values();
        let old = all.clone().find(|one| one.name == of).unwrap().id;
        let new = dice.id("en");
        go(
            world,
            "entity.duplicate",
            &format!(r#"{{"id":{new},"entity":"{old}"}}"#),
        );
        let new = id(new.trim_matches('"'), EntityId::parse);
        world.project.entities[&new].name.clone()
    };
    for (of, is) in [
        ("Box", "Box 2"),
        ("Box", "Box 3"),
        ("Box 2", "Box 4"),
        ("Camera A", "Camera A 2"),
    ] {
        assert_eq!(copy(&mut world, of), is);
    }
}

#[test]
fn names_are_one_line_and_composed() {
    let mut world = World::new();
    let mut named = |name: &str| {
        let args = format!(r#"{{"entity":"{BOX}","name":"{name}"}}"#);
        world.run("entity.rename", &args)?;
        let id = id(BOX, EntityId::parse);
        Ok::<_, crate::Refusal>(world.project.entities[&id].name.clone())
    };
    for (given, is) in [
        ("\u{1106}\u{116e}\u{11ab}", "문"),
        ("e\u{301}te\u{301} か\u{3099}", "été が"),
        ("a\\nb\\tc", "a b c"),
        ("a\\r\\nb", "a b"),
        ("  문  짝 ", "문  짝"),
        ("한　칸", "한　칸"),
    ] {
        assert_eq!(named(given).unwrap(), is);
    }
    for given in ["", "  ", "\\n\\t"] {
        let why = named(given).unwrap_err();
        assert_eq!(why.say, "a name has at least one letter");
    }
    let long = "문".repeat(200);
    assert_eq!(named(&long).unwrap(), long);
    let why = named(&format!("{long}짝")).unwrap_err();
    assert_eq!(why.code, Code::OutOfRange);
    assert_eq!(why.say, "\"name\" has 201 letters");
    // As it is counted when it is put together.
    assert!(named(&"\u{1106}\u{116e}\u{11ab}".repeat(200)).is_ok());
}

#[test]
fn a_name_is_only_a_name() {
    let (mut world, _) = many(80);
    let before = world.project.to_files();
    let entity = world.project.entities.values();
    let entity = entity.clone().find(|one| one.name == "Many").unwrap().id;
    for n in 0..500 {
        let args = format!(r#"{{"entity":"{entity}","name":"Name {n}"}}"#);
        go(&mut world, "entity.rename", &args);
    }
    let after = world.project.to_files();
    let other: Vec<_> = before
        .iter()
        .filter(|(path, is)| after[*path] != **is)
        .collect();
    assert_eq!(other.len(), 1);
    assert_eq!(*other[0].0, format!("entities/{entity}.json"));
    assert!(world.project.broken().is_empty());
}

#[test]
fn it_counts_as_what_somebody_says() {
    let mut world = World::new();
    let set = |category: &str| format!(r#"{{"entity":"{BOX}","category":"{category}"}}"#);
    go(&mut world, "entity.setCategory", &set("vehicle"));
    let id = id(BOX, EntityId::parse);
    assert_eq!(world.project.entities[&id].category, "vehicle");
    let why = world.run("entity.setCategory", &set("car")).unwrap_err();
    assert!(why.fix.unwrap().contains("vehicle, prop"), "{}", why.say);
    let args = format!(r#"{{"id":"{NEW}","name":"A","kind":"point","category":"thing"}}"#);
    assert!(world.run("entity.create", &args).is_err());
}

/// Ten thousand of them go at once. Looking through everything for each of them would take
/// minutes.
#[test]
#[allow(clippy::disallowed_methods)]
fn thousands_are_deleted_at_once() {
    let (mut world, _) = many(30);
    let all = world.project.entities.values();
    let entity = all.clone().find(|one| one.name == "Many").unwrap().id;
    let scene: SceneId = *world.project.scenes.keys().next().unwrap();
    let mut dice = Dice(9);
    let mut files = world.project.to_files();
    let path = format!("scenes/{scene}/placements.jsonl");
    let mut text = String::from_utf8(files[&path].clone()).unwrap();
    for n in 0..10_000 {
        let id = dice.id("pl");
        _ = writeln!(
            text,
            r#"{{"id":{id},"entity":"{entity}","order":"b{n:05}V"}}"#
        );
    }
    files.insert(path, text.into_bytes());
    world.project = Project::open(&files).unwrap().0;
    let before = world.project.to_files();
    let start = Instant::now();
    delete_many(&mut world, "");
    let took = start.elapsed();
    assert_eq!(world.project.placements.len(), 3);
    go(&mut world, "history.undo", "{}");
    assert!(world.project.to_files() == before);
    println!("10,000 deleted in {took:?}");
    assert!(took.as_secs() < 5, "{took:?}");
}

/// Nobody finds what has no name in a list.
#[test]
fn nothing_gets_an_empty_name() {
    let mut world = World::new();
    let before = world.project.to_files();
    let location = *world.project.locations.keys().next().unwrap();
    for name in ["", "   ", "\u{200b}", "\u{2060}\u{feff} ", "\u{3164}"] {
        for (command, rest) in [
            ("project.rename", String::new()),
            (
                "film.create",
                r#","id":"fi_00000000000000000000000001""#.into(),
            ),
            (
                "scene.create",
                format!(r#","id":"sc_00000000000000000000000001","location":"{location}""#),
            ),
            ("entity.rename", format!(r#","entity":"{BOX}""#)),
        ] {
            let args = format!(r#"{{"name":"{name}"{rest}}}"#);
            let why = world.run(command, &args).unwrap_err();
            assert_eq!(why.say, "a name has at least one letter", "{command}");
        }
    }
    assert!(world.project.to_files() == before);
}
