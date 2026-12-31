//! Whatever a command does not take cannot be written in another way either.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use kino_document::range::LIMITS;
use kino_document::{Change, Files, Project, Rule};

use crate::tests::World;
use crate::tests::value::{every_field, world};
use crate::*;

#[path = "../../../../tests/limits.rs"]
mod limits;
use limits::{TABLE, limits, named};

/// Which commands keep to which limits.
const WHO: &str = "
entity.create entity.attach entity.setBody: power size.box size.plane radius sensor lens exposure shutter motionBlur opens filter
entity.create entity.attach entity.setBody: brighter height length round count
entity.create entity.attach entity.setBody: size.lamp unit temperature cone soft disc
entity.create entity.attach entity.setBody: value.color value.nits value.least value.most
camera.createFromView: sensor lens
camera.setExposure: exposure shutter motionBlur opens filter brighter
scene.setExposure: ev
scene.setDaylight: daylight
scene.setHour: sky.time sky.date sky.haze sky.cover
scene.setSkyPhoto: sky.turn sky.lux sky.finds world.part world.size
scene.setPlainDay: sky.toward world.light world.size
sky.setWorld sky.addSun sky.setSun: world.light world.warm world.size world.angle world.long world.every
sky.setWorld: world.suns world.far world.takes world.ahead world.part world.darker
scene.setCorners: corners.reach corners.amount
scene.setFog: fog.density fog.height fog.falloff fog.start fog.glow fog.max fog.dims fog.ahead
location.setEarth: earth.lat earth.long earth.north earth.zone
audio.addClip audio.setClip: loud
audio.setClip: fade
scene.create scene.setSky scene.setSkyPhoto scene.setFog marker.add marker.set: sky.color sky.nits sky.least sky.most
entity.setMaterial: value.color value.nits value.least value.most value.number value.switch
entity.setMaterial: value.factor value.direction value.range picture
motion.setValueKey: temperature
motion.setValueKey: power sensor lens size.keys exposure shutter motionBlur opens filter brighter
motion.setValueKey: value.color value.nits value.least value.most value.number value.range
film.setGrade: grade.bright grade.contrast grade.temperature grade.tint grade.middle
film.setFormat: timecode
motion.setFacing: reach
camera.follow: follow far
motion.movePoints motion.insertPoint motion.setPointShape: far
placement.move placement.rotate entity.create entity.attach entity.setBody: far
motion.setStay: stay.least stay.most
data.create: word item
data.swap: item
clock.set: hold.len step.every
clock.hold: hold.len
";

/// What is not as it should be in the table, if anything.
fn missing(table: &str) -> Result<(), String> {
    let (mut said, mut pairs, mut ranges) = (BTreeSet::new(), BTreeSet::new(), BTreeMap::new());
    for line in table.lines() {
        let [first, second, third] = line.split(" | ").collect::<Vec<_>>()[..] else {
            return Err(format!("{line} has not three parts"));
        };
        if let Some(file) = first.strip_prefix("@ ") {
            ranges.insert(file.to_string(), second.parse::<usize>().unwrap());
            continue;
        }
        assert!(third.len() > 9, "{line} says nothing");
        let command = second.split(' ').next().unwrap();
        said.insert(command);
        if first != "-" && !pairs.insert((first, command)) {
            return Err(format!("{first} is there twice for {command}"));
        }
    }
    if let Some(name) = names().find(|name| !said.contains(name)) {
        return Err(format!("{name} is not in tests/limits.txt"));
    }
    let who = WHO.trim().lines().flat_map(|line| {
        let (commands, limits) = line.split_once(": ").unwrap();
        let commands = commands.split(' ');
        commands.flat_map(|command| limits.split(' ').map(move |limit| (limit, command)))
    });
    let who: BTreeSet<_> = who.collect();
    let known: BTreeSet<_> = who.iter().map(|(limit, _)| *limit).collect();
    assert_eq!(known, LIMITS.into_iter().collect());
    if pairs != who {
        let differ: Vec<_> = who.symmetric_difference(&pairs).collect();
        return Err(format!("only in one of both: {differ:?}"));
    }

    // Nobody compares by himself what a rule could look at.
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = std::fs::read_dir(src.join("commands")).unwrap();
    let files = files.map(|file| file.unwrap().file_name().into_string().unwrap());
    let mut files: Vec<_> = files.map(|name| format!("commands/{name}")).collect();
    files.extend(["args.rs", "work.rs"].map(String::from));
    let mut there = BTreeMap::new();
    for file in files {
        let text = std::fs::read_to_string(src.join(&file)).unwrap();
        let count = text.matches("Refusal::range(").count();
        if count > 0 {
            there.insert(file, count);
        }
    }
    if there != ranges {
        return Err(format!("{there:?} say outOfRange, not {ranges:?}"));
    }
    Ok(())
}

#[test]
fn every_command_and_every_limit_is_in_the_table() {
    assert_eq!(missing(TABLE), Ok(()));
    let lines: Vec<&str> = TABLE.lines().collect();
    for at in 0..lines.len() {
        let without = [&lines[..at], &lines[at + 1..]].concat().join("\n");
        assert!(missing(&without).is_err(), "nobody misses {}", lines[at]);
    }
}

/// `every-field` where the path has a point and a handle that are very far away.
fn far_away() -> World {
    let mut world = world(&every_field());
    for (path, to) in [
        (r#"0,"p""#, "[9e15,0,9e15]"),
        (r#"2,"in""#, "[9e15,0,0]"),
        (r#"2,"shape""#, r#""free""#),
    ] {
        let args = format!(
            r#"{{"of":"$moving/motion","path":[$layer,"position","path","points",{path}],"to":{to}}}"#
        );
        world.run("value.set", &named(&args)).unwrap();
    }
    world.history = History::default();
    world
}

fn in_batch(all: &[&str]) -> String {
    let all = all.iter();
    let all = all.map(|args| format!(r#"{{"name":"value.set","args":{args}}}"#));
    let all = all.collect::<Vec<_>>().join(",");
    format!(r#"{{"name":"All","commands":[{all}]}}"#)
}

#[test]
fn what_a_command_does_not_take_is_refused_everywhere() {
    let mut world = far_away();
    let before = world.project.clone();
    let files = world.project.to_files();
    for (name, command, own, set) in limits(TABLE) {
        let mut refused = |command: &str, args: &str| {
            let refusal = world.run(command, args).expect_err(args);
            assert!(world.project == before, "{command} {args}");
            assert_eq!(world.steps(), (0, 0));
            let fix = refusal.fix.as_ref().is_some_and(|fix| fix.len() > 5);
            assert!(fix, "{args}: {refusal:?}");
            refusal
        };
        let own = refused(command, &own);
        for (command, args) in [("value.set", &set), ("batch", &in_batch(&[&set]))] {
            let refusal = refused(command, args);
            assert_eq!(refusal.code, Code::OutOfRange, "{args}: {refusal:?}");
            // Another record has the value, so its numbers can be other ones.
            let same = |say: &str| say.replace("of 24 bytes", "of 12 bytes");
            let (say, own) = (same(&refusal.say), same(&own.say));
            assert!(
                say.starts_with(&format!("{own}, in ")),
                "{name}: {say} {own}"
            );
        }
    }
    assert!(world.project.to_files() == files);
}

/// What a file says that somebody wrote by hand.
fn written(all: &[&str]) -> Files {
    let mut project = Project::open(&every_field()).unwrap().0;
    for args in all {
        let mut args = Args::new(kino_document::Json::read(&named(args), 1).unwrap()).unwrap();
        let at = project.place(&args.take::<String>("of").unwrap()).unwrap();
        let (path, to) = (args.take::<Vec<_>>("path").unwrap(), args.raw("to"));
        let change: Change = project.change_of(at, &path, to).unwrap();
        project.apply(change).unwrap();
    }
    project.to_files()
}

/// The names of the limits that something is beyond.
fn beyond(project: &Project) -> Vec<&'static str> {
    let all = project
        .broken()
        .iter()
        .filter(|one| one.rule == Rule::Range);
    all.map(|one| one.name).collect()
}

const POWER: &str =
    r#"{"of":"$sun","path":["parts","main","body"],"to":{"shape":"sun","params":{"power":-1}}}"#;
const SIZE: &str = r#"{"of":"$box","path":["parts","main","body"],"to":{"shape":"box","params":{"size":[0,0,1]}}}"#;
const VALUES: &str =
    r#"{"of":"$box","path":["materials","main","base"],"to":{"base_weight":2,"coat_weight":3}}"#;

#[test]
fn what_is_wrong_already_can_be_corrected_one_after_another() {
    let files = written(&[POWER, SIZE, VALUES]);
    let mut world = world(&files);
    assert!(world.project.to_files() == files);
    let every = ["value.range", "value.range", "size.box", "power"];
    assert_eq!(beyond(&world.project), every);
    let set = |of: &str, path: &str, to: &str| {
        named(&format!(r#"{{"of":"{of}","path":[{path}],"to":{to}}}"#))
    };
    let body = |of: &str, shape: &str, params: String| {
        let body = format!(r#"{{"shape":"{shape}","params":{{{params}}}}}"#);
        set(of, r#""parts","main","body""#, &body)
    };
    let power = |to: &str| body("$sun", "sun", format!(r#""power":{to}"#));
    let size = |to: &str| body("$box", "box", format!(r#""size":{to}"#));
    let value = |name: &str, to: &str| {
        let path = format!(r#""materials","main","base","{name}""#);
        set("$box", &path, to)
    };
    for (command, args, fine) in [
        ("value.set", set("$sun", r#""name""#, r#""Moon""#), true),
        ("value.set", power("-2"), false),
        ("value.set", size("[0,-1,1]"), false),
        ("value.set", value("coat_weight", "4"), false),
        // Another one becomes wrong while this one is corrected.
        (
            "batch",
            in_batch(&[&power("5"), &value("base_metalness", "2")]),
            false,
        ),
        ("value.set", value("base_metalness", "7"), false),
        ("value.set", size("[0,1,1]"), true),
        ("value.set", size("[1,0,1]"), true),
        ("value.set", value("base_weight", "0.5"), true),
        ("value.set", value("coat_weight", "0.5"), true),
        ("value.set", size("[1,2,1]"), true),
        ("value.set", power("5"), true),
        ("value.set", power("-1"), false),
    ] {
        let was = world.project.clone();
        let did = world.run(command, &args);
        assert_eq!(did.is_ok(), fine, "{args}: {did:?}");
        assert!(fine || did.unwrap_err().code == Code::OutOfRange && world.project == was);
        let now = beyond(&world.project);
        world.project.check();
        assert_eq!(beyond(&world.project), now);
    }
    assert_eq!(beyond(&world.project), [""; 0]);

    // Steps lead to where it was, whatever that is. One alone is work like any other.
    for _ in 0..world.steps().0 {
        world.run("history.undo", "{}").unwrap();
    }
    assert_eq!(beyond(&world.project), every);
    assert!(world.project.to_files() == files);
    while world.steps().1 > 0 {
        world.run("history.redo", "{}").unwrap();
    }
    assert_eq!(beyond(&world.project), [""; 0]);
    let sun = named(r#"{"records":["$sun"]}"#);
    let refusal = world.run("history.undoThis", &sun).unwrap_err();
    assert_eq!(refusal.code, Code::OutOfRange);
}

#[test]
fn what_a_newer_version_may_have_written_is_left_alone() {
    let color = r#"{"space":"rec2020","v":[9,9,9],"nits":-1}"#;
    let sky = format!(r#"{{"of":"$scene","path":["sky","color"],"to":{color}}}"#);
    let base = format!(
        r#"{{"of":"$box","path":["materials","main","base"],"to":{{"base_color":{color},"base_shine":-9,"coat_weight":{{"keys":[{{"t":0,"v":-9}}]}}}}}}"#
    );
    let world = world(&written(&[&sky, &base]));
    assert_eq!(beyond(&world.project), [""; 0]);
}

/// What belongs together can only change together.
#[test]
fn how_data_is_cut_changes_at_once() {
    let mut world = world(&every_field());
    let item = named(r#"{"of":"$data","path":["item"],"to":5}"#);
    let parts = named(r#"{"of":"$data","path":["parts"],"to":[]}"#);
    let refusal = world.run("value.set", &item).unwrap_err();
    assert_eq!(refusal.code, Code::OutOfRange);
    // It is as it was, so what fits still fits.
    let hash = named("$asset");
    let swap = format!(
        r#"{{"data":"$data","swaps":[{{"index":2,"to":{{"hash":"{hash}","bytes":25,"full":24}}}}]}}"#
    );
    world.run("data.swap", &named(&swap)).unwrap();
    world.run("batch", &in_batch(&[&item, &parts])).unwrap();
    assert_eq!(world.project.data.values().next().unwrap().item, 5);
}
