mod again;
mod aim;
mod arrange;
mod attached;
mod audio;
mod axes;
mod clock;
mod corners;
mod cut;
mod data;
mod draw;
mod early;
mod facing;
mod film;
mod focus;
mod fog;
mod follow;
mod format;
mod gap;
mod ground;
mod group;
mod history;
mod hour;
mod insert;
mod keys;
mod layer;
mod library;
mod limit;
mod line_up;
mod look;
mod marker;
mod merge;
mod move_keys;
mod pace;
mod parent;
mod part;
mod path;
mod pin;
mod random;
mod rig;
mod ring;
mod rule;
mod set;
mod shape;
mod shared;
mod shot;
mod silent;
mod sky_photo;
mod slip;
mod span;
mod spin;
mod trim;
mod turning;
mod value;
mod whole;
mod world_sky;
use std::collections::BTreeMap;
use std::sync::LazyLock;

use kino_document::{
    At, Body, Field, Files, Json, LayerId, Parent, Place, Placement, PlacementId, Project, SceneId,
    ShotId, TakeId, Value,
};
use kino_evaluate::whereabouts;
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::tests::random::{Dice, envelope, some_command};
use crate::*;

const TWO_SHOTS: &str = include_str!("../../../../tests/commands/two-shots.txt");
const SECOND: i64 = FLICKS_PER_SECOND;

pub struct World {
    pub project: Project,
    pub history: History,
}

impl World {
    /// The two shots, and in them what a newer version may have written.
    pub fn new() -> Self {
        // Thousands of them begin in this way.
        static PROJECT: LazyLock<Project> = LazyLock::new(World::first);
        Self {
            project: PROJECT.clone(),
            history: History::default(),
        }
    }

    fn first() -> Project {
        let mut files = run_file(&Files::new(), TWO_SHOTS).unwrap().files;
        for bytes in files.values_mut() {
            let text = String::from_utf8(bytes.clone()).unwrap();
            let text = text
                .replace(
                    r#""name": "Box","#,
                    r#""name": "Box", "newer": {"b":1.0,"a":[null]},"#,
                )
                .replace(r#""t":0}"#, r#""t":0,"newer":"x"}"#)
                .replace(
                    r#""order":"a2","at""#,
                    r#""order":"a2","newer":1E+400,"at""#,
                );
            *bytes = text.into_bytes();
        }
        let project = Project::open(&files).unwrap().0;
        let written = project.to_files();
        let count = |bytes: &Vec<u8>| str::from_utf8(bytes).unwrap().matches("newer").count();
        assert_eq!(written.values().map(count).sum::<usize>(), 3);
        project
    }

    pub fn run(&mut self, name: &str, args: &str) -> Result<Vec<Place>, Refusal> {
        let text = envelope(&self.project, name, args);
        self.history.run(&mut self.project, Envelope::read(&text)?)
    }

    pub fn steps(&self) -> (usize, usize) {
        (self.history.done().len(), self.history.undone().len())
    }
}

#[test]
fn everything_is_described() {
    let said = |text: &str| !text.trim().is_empty();
    for one in about() {
        let name = one.name;
        assert!(one.title.iter().all(|title| said(title)), "{name}");
        assert!(said(one.help), "{name}");
        for arg in one.args {
            assert!(said(arg.help), "{name} {}", arg.name);
            let free = matches!(arg.is, Shape::Any) && arg.examples.is_empty();
            assert!(!free, "{name} {} needs an example", arg.name);
            for example in arg.examples {
                assert!(Json::read(example, 1).is_ok(), "{name} {example}");
            }
        }
        assert!(Json::read(&one.example(), 1).is_ok(), "{}", one.example());
    }
}

#[test]
fn a_word_that_is_none_of_those_there_are_is_refused() {
    let mut world = World::new();
    let before = world.project.to_files();
    let mut count = 0;
    for one in about().filter(|one| one.kind == Kind::Command) {
        for arg in one.args {
            let Shape::Word(words) = arg.is else {
                continue;
            };
            count += 1;
            for wrong in ["evening", " ", &words[0].to_uppercase()] {
                if words.contains(&wrong) {
                    continue;
                }
                // Nothing else is there, so it is refused before anybody looks for the rest.
                let args = format!(r#"{{"{}":"{wrong}"}}"#, arg.name);
                let why = world.run(one.name, &args).expect_err(one.name);
                let say = format!("\"{}\" cannot be \"{wrong}\"", arg.name);
                assert_eq!((why.code, why.say), (Code::BadValue, say), "{}", one.name);
                let fix = why.fix.unwrap();
                assert!(words.iter().all(|word| fix.contains(word)), "{fix}");
            }
        }
    }
    assert!(count > 40, "{count}");
    assert!(world.project.to_files() == before);
    for name in ["project.setCalc", "project.tryCalc"] {
        let one = about().find(|one| one.name == name).unwrap();
        let Shape::Word(words) = one.args[0].is else {
            panic!("{name}")
        };
        assert_eq!(words, kino_document::WAYS.map(|way| way.name), "{name}");
    }
    // A shot can have its own of those that are about pictures.
    let own = kino_document::WAYS.iter().filter(|way| way.pictures);
    let own: Vec<_> = own.map(|way| way.name).collect();
    for name in ["shot.setCalc", "shot.compareCalc"] {
        let one = about().find(|one| one.name == name).unwrap();
        let Shape::Word(words) = one.args[1].is else {
            panic!("{name}")
        };
        assert_eq!(words, own, "{name}");
    }
}

#[test]
fn what_is_refused_leaves_no_trace() {
    refused_leaves_no_trace(2);
}

/// Two halves, because each takes long and there is more than one core.
#[test]
fn what_else_is_refused_leaves_no_trace() {
    refused_leaves_no_trace(3);
}

fn refused_leaves_no_trace(seed: u64) {
    let (mut world, mut dice) = (World::new(), Dice(seed));
    let scene = *world.project.scenes.keys().next().unwrap();
    while world.project.placements.len() < 50 {
        let entity = *dice
            .pick(&world.project.entities.keys().collect::<Vec<_>>())
            .unwrap();
        let (id, p) = (dice.id("pl"), dice.point());
        let args = format!(r#"{{"id":{id},"scene":"{scene}","entity":"{entity}","p":{p}}}"#);
        world.run("placement.drop", &args).unwrap();
    }
    for _ in 0..2 {
        world.run("history.undo", "{}").unwrap();
    }
    let (before, bytes, steps) = (
        world.project.clone(),
        world.project.to_files(),
        world.steps(),
    );
    let mut refused: BTreeMap<&str, usize> = BTreeMap::new();
    let mut total = 0;
    while total < 24_000 {
        let (name, args) = some_command(&world.project, &mut dice).unwrap();
        // Something in it goes wrong, sometimes only after a part of a batch is done.
        let args = match dice.below(4) {
            0 => args.replacen(r#""p":["#, r#""p":[null,"#, 1),
            1 => {
                let at = args.rfind(r#":"en_"#).or(args.rfind(r#":"pl_"#));
                let Some(at) = at else { continue };
                let kind = &args[at + 2..at + 4];
                format!("{}:{}{}", &args[..at], dice.id(kind), &args[at + 32..])
            }
            2 => {
                let cut = args.rfind(r#""q":["#).map(|at| (at, at + 4));
                let cut = cut.or(args.rfind(r#""e":["#).map(|at| (at, at + 4)));
                let cut = cut.or(args.rfind(r#""length":"#).map(|at| (at, at + 9)));
                let Some((at, value)) = cut else { continue };
                let end = value + args[value..].find([']', '}']).unwrap();
                match args.as_bytes()[value] {
                    b'[' => {
                        let new = if args[..value].ends_with("\"e\":") {
                            "[1e7,0,0"
                        } else {
                            "[0,0,0,0"
                        };
                        format!("{}{new}{}", &args[..value], &args[end..])
                    }
                    _ => format!("{}\"length\":-1{}", &args[..at], &args[end..]),
                }
            }
            _ => args.replacen('{', r#"{"what":1,"#, 1),
        };
        // It may still be possible, for example when only a new id was changed.
        let mut attempt = World {
            project: before.clone(),
            history: History::default(),
        };
        if attempt.run(name, &args).is_ok() {
            continue;
        }
        let refusal = world.run(name, &args).unwrap_err();
        assert!(!refusal.say.is_empty());
        assert!(world.project == before, "{name} {args}");
        assert_eq!(world.steps(), steps);
        *refused.entry(refusal.code.as_str()).or_default() += 1;
        total += 1;
        if total % 500 == 0 {
            assert!(world.project.to_files() == bytes);
        }
    }
    assert!(
        ["badValue", "outOfRange", "unknownId"]
            .iter()
            .all(|code| refused[code] > 500),
        "{refused:?}"
    );
}

#[test]
fn a_batch_is_done_as_a_whole_or_not_at_all() {
    let (mut world, mut dice) = (World::new(), Dice(3));
    let boxes = *world.project.entities.keys().nth(1).unwrap();
    let (placement, (scene, _)) = world.project.placements.iter().nth(1).unwrap();
    let (placement, scene) = (*placement, *scene);
    for round in 0..1000 {
        let good = |dice: &mut Dice| match dice.below(3) {
            0 => format!(
                r#"{{"name":"entity.rename","args":{{"entity":"{boxes}","name":"{round} {}"}}}}"#,
                dice.next()
            ),
            1 => format!(
                r#"{{"name":"placement.move","args":{{"placement":"{placement}","p":{}}}}}"#,
                dice.point()
            ),
            _ => format!(
                r#"{{"name":"placement.drop","args":{{"id":{},"scene":"{scene}","entity":"{boxes}"}}}}"#,
                dice.id("pl")
            ),
        };
        let mut all: Vec<String> = (0..5).map(|_| good(&mut dice)).collect();
        let batch = |all: &[String]| format!(r#"{{"name":"Five","commands":[{}]}}"#, all.join(","));
        let right = batch(&all);
        let at = dice.below(5);
        all[at] = [
            r#"{"name":"motion.clear","args":{"placement":"pl_00000000000000000000000000"}}"#,
            r#"{"name":"history.undo"}"#,
            r#"{"name":"placement.fly","args":{}}"#,
            r#"{"name":"project.rename","args":{"name":5}}"#,
        ][dice.below(4)]
        .into();
        let (before, steps) = (world.project.clone(), world.steps());
        let refusal = world.run("batch", &batch(&all)).unwrap_err();
        assert!(
            refusal.say.starts_with(&format!("command {}: ", at + 1)),
            "{refusal:?}"
        );
        assert!(world.project == before);
        assert_eq!(world.steps(), steps);
        world.run("batch", &right).unwrap();
        assert_eq!(world.steps(), (steps.0 + 1, 0));
    }
}

/// The project after the two shots and these further lines.
pub fn after(lines: &str) -> Project {
    let text = format!("{TWO_SHOTS}{lines}");
    let ran = run_file(&Files::new(), &text).unwrap_or_else(|wrong| panic!("{lines}: {wrong}"));
    Project::open(&ran.files).unwrap().0
}

/// A line after the two shots, the code, and what is said.
const REFUSED: &str = r##"
project.rename {} | badValue | "name" is missing
project.rename {"name":"a","title":"b"} | badValue | "title" is not known here
project.paint {} | badValue | there is no command "project.paint"
film.create {"id":"$film","name":"a"} | badValue | fi_01kdvdna01e008000000000001 is already used
film.create {"id":"$box","name":"a"} | badValue | "id" should be an id that begins with "fi_"
film.setFormat {"film":"$film","startTimecode":"1:00:00:00"} | badValue | "startTimecode" should not be "1:00:00:00": it is hours, minutes, seconds and frames, with two digits each
film.setFormat {"film":"$film","startTimecode":"25:61:61:99"} | badValue | "startTimecode" should not be "25:61:61:99": minutes go to 59
film.setFormat {"film":"$film","startTimecode":"00:00:00:24"} | badValue | "startTimecode" should not be "00:00:00:24": there is no frame 24 at 24 frames per second
film.setFormat {"film":"$film","startTimecode":"00:00:00;00"} | badValue | "startTimecode" should not be "00:00:00;00": drop frame is only for 29.97 and 59.94
film.setFormat {"film":"$film","fps":[30000,1001],"startTimecode":"00:01:00;00"} | badValue | "startTimecode" should not be "00:01:00;00": it is left out in drop frame
film.setFormat {"film":"$film","fps":[24,0]} | badValue | "fps" should be a list of 2, each a whole number from 1 to 4294967295
film.setGrade {"film":"fi_00000000000000000000000000"} | unknownId | there is no film fi_00000000000000000000000000
film.setGrade {"film":"$film","bright":1,"transform":"film"} | badValue | "transform" cannot be "film"
film.setGrade {"film":"$film","transform":"agx","bright":20.1} | outOfRange | "bright" goes from -20 to 20
film.setGrade {"film":"$film","contrast":-0.1} | outOfRange | "contrast" goes from 0 to 10
film.setGrade {"film":"$film","temperature":999} | outOfRange | "temperature" goes from 1000 to 1000000
film.setGrade {"film":"$film","tint":151} | outOfRange | "tint" goes from -150 to 150
film.setFormat {"film":"fi_00000000000000000000000000"} | unknownId | there is no film fi_00000000000000000000000000
entity.create {"name":"a","kind":"smoke"} | badValue | "kind" cannot be "smoke"
entity.create {"name":"a","kind":"shape"} | badValue | "body" is missing
entity.create {"name":"a","kind":"shape","body":{"shape":"torus"}} | badValue | there is no such "shape" in the body
entity.create {"name":"a","kind":"shape","body":{"shape":"ball","params":{"size":1}}} | badValue | "size" is not known in this body
entity.create {"name":"a","kind":"camera","body":{"zoom":1}} | badValue | "zoom" is not known in this body
entity.create {"name":"a","kind":"camera","body":5} | badValue | "body" should be a group in { }
entity.rename {"entity":"en_00000000000000000000000000","name":"a"} | unknownId | there is no entity en_00000000000000000000000000
entity.setBody {"entity":"$box","body":{"radius":1}} | badValue | "radius" is not known in this body
entity.setBody {"entity":"$box","body":{"shape":"torus"}} | badValue | there is no such "shape" in the body
entity.create {"name":"a","kind":"shape","body":{"shape":"box","params":{"size":[1,0,1]}}} | outOfRange | "size" has to be more than 0
entity.create {"name":"a","kind":"light","body":{"shape":"sun","params":{"power":-1}}} | outOfRange | "power" cannot be below 0
entity.setBody {"entity":"$ball","body":{"params":{"radius":-1}}} | outOfRange | "radius" has to be more than 0
entity.setBody {"entity":"$b","body":{"lens":0}} | outOfRange | "lens" goes from 0.001 to 1000000
entity.setMaterial {"entity":"$b","values":{}} | badValue | a "camera" of this sort has no surface
entity.resetMaterial {"entity":"$b"} | badValue | a "camera" of this sort has no surface
entity.resetMaterial {"entity":"en_00000000000000000000000000"} | unknownId | there is no entity en_00000000000000000000000000
entity.setMaterial {"entity":"$box","slot":"lid","values":{}} | badValue | no shape in it looks like a material "lid"
entity.setMaterial {"entity":"$box","maps":{"glow":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"}}} | badValue | "glow" is not known in "maps"
entity.setMaterial {"entity":"$box","maps":{"base_color":{"space":"srgb"}}} | badValue | "asset" should be the SHA-256 of a picture, 64 digits from 0 to f
entity.setMaterial {"entity":"$box","maps":{"base_color":{"asset":"9F86"}}} | badValue | "asset" should be the SHA-256 of a picture, 64 digits from 0 to f
entity.setMaterial {"entity":"$box","maps":{"base_color":5}} | badValue | a picture should be a group in { } or null
entity.setMaterial {"entity":"$box","maps":{"base_color":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","bright":1}}} | badValue | a picture has no "bright"
entity.setMaterial {"entity":"$box","maps":{"base_color":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","space":"rec709"}}} | badValue | "space" cannot be "rec709"
entity.setMaterial {"entity":"$box","maps":{"base_color":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","channel":"x"}}} | badValue | "channel" cannot be "x"
entity.setMaterial {"entity":"$box","maps":{"base_color":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","repeat":"no"}}} | badValue | "repeat" cannot be "no"
entity.setMaterial {"entity":"$box","maps":{"base_color":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","lay":"top"}}} | badValue | "lay" cannot be "top"
entity.setMaterial {"entity":"$box","maps":{"base_color":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","green":"left"}}} | badValue | "green" cannot be "left"
entity.setMaterial {"entity":"$box","maps":{"base_color":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","size":[1,0]}}} | outOfRange | "size" cannot be 0
entity.setMaterial {"entity":"$box","maps":{"base_color":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","turn":1e999}}} | badValue | "turn" should be a number below 1.8e308
entity.setMaterial {"entity":"$box","values":{"coat_color2":1}} | badValue | "coat_color2" is not known in "values"
entity.setMaterial {"entity":"$box","values":{"specular_roughness":{"space":"srgb","v":[0,0,0]}}} | badValue | "specular_roughness" should be a number
entity.setMaterial {"entity":"$box","values":{"specular_roughness":1e999}} | badValue | "specular_roughness" should be a number
entity.setMaterial {"entity":"$box","values":{"specular_roughness":1.1}} | outOfRange | "specular_roughness" goes from 0 to 1
entity.setMaterial {"entity":"$box","values":{"emission_luminance":-1}} | outOfRange | "emission_luminance" goes from 0 up
entity.setMaterial {"entity":"$box","values":{"emission_color":{"space":"srgb","v":[0,0,2]}}} | outOfRange | each number of "emission_color" goes from 0 to 1
entity.setMaterial {"entity":"$box","values":{"geometry_thin_walled":0.5}} | badValue | "geometry_thin_walled" should be 1 or 0
entity.setMaterial {"entity":"$box","values":{"geometry_thin_walled":2}} | outOfRange | "geometry_thin_walled" goes from 0 to 1
entity.setMaterial {"entity":"$box","values":{"coat_weight":0.5,"base_color":0.5}} | badValue | "base_color" cannot be read
entity.setMaterial {"entity":"$box","values":{"base_color":{"space":"lab","v":[0,0,0]}}} | badValue | "base_color" cannot be read
entity.setMaterial {"entity":"$box","values":{"base_color":{"space":"linear","v":[0,0,2]}}} | outOfRange | each number of "base_color" goes from 0 to 1
entity.setMaterial {"entity":"$box","values":{"base_color":{"space":"p3","v":[0,0,1],"nits":9}}} | badValue | "nits" in "base_color" is how bright a color on the screen is, and more than 0
entity.setMaterial {"entity":"$box","values":{"base_color":{"space":"srgb","v":[0,0]}}} | badValue | "base_color" cannot be read
entity.setMaterial {"entity":"$box","values":{"base_color":{"space":"srgb","v":[0,0,1.1]}}} | outOfRange | each number of "base_color" goes from 0 to 1
camera.createFromView {"scene":"sc_00000000000000000000000000","name":"a","view":{"p":[0,0,0]}} | unknownId | there is no scene sc_00000000000000000000000000
camera.createFromView {"scene":"$set","name":"a","view":{"q":[0,0,0,1]}} | badValue | "p" is missing
camera.createFromView {"scene":"$set","name":"a","view":{"p":[0,0,0],"zoom":1}} | badValue | "zoom" is not known in "view"
camera.createFromView {"scene":"$set","name":"a","view":{"p":[0,0,0],"q":[0,0,0,0]}} | outOfRange | "q" needs a length to be a direction
camera.createFromView {"scene":"$set","name":"a","view":{"p":[0,0,0],"lens":0}} | outOfRange | "lens" goes from 0.001 to 1000000
camera.createFromView {"scene":"$set","name":"a","view":{"p":[0,0,0],"sensor":[0,1]}} | outOfRange | "sensor" goes from 0.001 to 1000000
scene.setSky {"scene":"$set"} | badValue | "sky" is missing
scene.setSky {"scene":"$set","sky":{"kind":"color","color":{"space":"p3","v":[0,0,2]}}} | outOfRange | each number of "color" goes from 0 to 1
scene.setSky {"scene":"$set","sky":{"kind":"color","color":{"space":"p3","v":[0,0,1],"nits":0}}} | badValue | "nits" in "color" is how bright a color on the screen is, and more than 0
scene.setSky {"scene":"$set","sky":{"kind":"dusk"}} | badValue | there is no sky of the "kind" "dusk"
scene.create {"name":"a","newLocation":"lo_00000000000000000000000000","location":"lo_01kdvdna03e008000000000003"} | badValue | a scene needs either "location" or "newLocation"
scene.create {"name":"a","newLocation":null} | badValue | a scene needs either "location" or "newLocation"
scene.create {"name":"a","location":"lo_00000000000000000000000000"} | unknownId | there is no location lo_00000000000000000000000000
placement.drop {"scene":"$set","entity":"$box","s":[1,0,1]} | outOfRange | "s" cannot be 0 in any direction
placement.drop {"scene":"$set","entity":"$box","q":[0,0,0,0]} | outOfRange | "q" needs a length to be a direction
placement.drop {"scene":"$set","entity":"$box","id":"$wide"} | badValue | pl_01kdvdna0ce00800000000000c is already used
placement.move {"placement":"$moving","p":[1e999,0,0]} | badValue | "p" should be a list of 3, each a number below 1.8e308
placement.move {"placement":"$moving","p":[1,2]} | badValue | "p" should be a list of 3, each a number below 1.8e308
placement.rotate {"placement":"$moving","q":[0,0,0,0]} | outOfRange | "q" needs a length to be a direction
placement.scale {"placement":"$moving","s":[1,0,1]} | outOfRange | "s" cannot be 0 in any direction
placement.scale {"placement":"$moving"} | badValue | neither "s" nor "flip" is there, so nothing would change
placement.scale {"placement":"$moving","flip":"w"} | badValue | "flip" cannot be "w"
placement.delete {"placement":"pl_00000000000000000000000000"} | unknownId | there is no placement pl_00000000000000000000000000
motion.setPointAt {"placement":"$wide","t":705600000,"p":[0,0,0],"point":null} | badValue | "point" is missing
motion.setPointAt {"placement":"$moving","t":705600000,"p":[0,0,0],"point":"pt_01kdvdna0he00800000000000h"} | badValue | pt_01kdvdna0he00800000000000h is already used
shot.add {"film":"$film","scene":"$set","length":0} | outOfRange | "length" has to be more than 0
shot.add {"film":"$film","scene":"$set","length":1,"camera":"$moving"} | badValue | pl_01kdvdna0ae00800000000000a is not a camera
batch {"name":"a","commands":[{"name":"film.create","args":{"name":"a","id":"fi_00000000000000000000000000"}},{"name":"shot.add","args":{"film":"fi_00000000000000000000000000","scene":"$set","length":1,"after":"sh_01kdvdna0pe00800000000000p"}}]} | badValue | command 2: sh_01kdvdna0pe00800000000000p is in another film
batch {"name":"a","commands":[{"name":"scene.create","args":{"name":"a","id":"sc_00000000000000000000000000"}},{"name":"shot.add","args":{"film":"$film","scene":"sc_00000000000000000000000000","length":1,"camera":"$wide"}}]} | badValue | command 2: pl_01kdvdna0ce00800000000000c stands in another scene
shot.setCamera {"shot":"sh_01kdvdna0pe00800000000000p"} | badValue | "camera" is missing
shot.setCamera {"shot":"sh_01kdvdna0pe00800000000000p","camera":"$moving"} | badValue | pl_01kdvdna0ae00800000000000a is not a camera
batch {"name":"a","commands":[{"name":"film.create","args":{"name":"a","id":"fi_00000000000000000000000000"}},{"name":"shot.add","args":{"id":"sh_00000000000000000000000000","film":"fi_00000000000000000000000000","scene":"$set","length":1}},{"name":"shot.duplicate","args":{"shot":"sh_01kdvdna0pe00800000000000p","after":"sh_00000000000000000000000000"}}]} | badValue | command 3: sh_00000000000000000000000000 is in another film
batch {"name":"a","commands":[{"name":"film.create","args":{"name":"a","id":"fi_00000000000000000000000000"}},{"name":"shot.add","args":{"id":"sh_00000000000000000000000000","film":"fi_00000000000000000000000000","scene":"$set","length":1}},{"name":"shot.reorder","args":{"shot":"sh_01kdvdna0pe00800000000000p","after":"sh_00000000000000000000000000"}}]} | badValue | command 3: sh_00000000000000000000000000 is in another film
shot.reorder {"shot":"sh_01kdvdna0pe00800000000000p"} | badValue | "after" is missing
shot.reorder {"shot":"sh_01kdvdna0pe00800000000000p","after":"sh_00000000000000000000000000"} | unknownId | there is no shot sh_00000000000000000000000000
shot.delete {"shot":"sh_00000000000000000000000000"} | unknownId | there is no shot sh_00000000000000000000000000
shot.rename {"shot":"sh_00000000000000000000000000","name":""} | unknownId | there is no shot sh_00000000000000000000000000
shot.setNote {"shot":"sh_01kdvdna0pe00800000000000p"} | badValue | "note" is missing
shot.setEnabled {"shot":"sh_01kdvdna0pe00800000000000p","enabled":1} | badValue | "enabled" should be true or false
shot.setNumber {"shot":"sh_01kdvdna0pe00800000000000p","number":" "} | badValue | "number" should be a text in one line that is not empty
shot.setNumber {"shot":"sh_01kdvdna0pe00800000000000p","number":"a\nb"} | badValue | "number" should be a text in one line that is not empty
shot.setNumber {"shot":"sh_01kdvdna0pe00800000000000p","number":"001-0020"} | numberTaken | "001-0020" is the number of shot 2 already
batch {"name":"a","commands":[{"name":"shot.setNumber","args":{"shot":"sh_01kdvdna0qe00800000000000q","number":"Hero"}},{"name":"shot.setNumber","args":{"shot":"sh_01kdvdna0qe00800000000000q","number":"2"}},{"name":"shot.setNumber","args":{"shot":"sh_01kdvdna0pe00800000000000p","number":"hero"}}]} | numberTaken | command 3: "hero" was the number of a shot before
scene.setNumber {"scene":"$set","number":""} | badValue | "number" should be a text in one line that is not empty
scene.setNumber {"scene":"sc_00000000000000000000000000","number":"1"} | unknownId | there is no scene sc_00000000000000000000000000
project.setShotNumbers {"style":"roman"} | badValue | "style" cannot be "roman"
batch {"name":"a","commands":[{"name":"batch","args":{"name":"b","commands":[{"name":"history.undo"}]}}]} | badValue | command 1: command 1: history.undo cannot be part of a batch
history.undo {"steps":2} | badValue | "steps" is not known here
entity.rename {"entity":"$nobody","name":"a"} | unknownId | no line before this one makes "nobody"
box = entity.create {"name":"a","kind":"camera"} | badValue | "box" is already the name of something
new = entity.rename {"entity":"$box","name":"a"} | badValue | entity.rename makes nothing that could have a name
new = history.undo | badValue | history.undo makes nothing that could have a name
new = entity.make {"name":"a","kind":"camera"} | badValue | there is no command "entity.make"
new = entity.create {"id":5,"name":"a","kind":"camera"} | badValue | "id" should be an id that begins with "en_"
a-b = entity.create {"name":"a","kind":"camera"} | badValue | "a-b" is not a name
project.rename "a" | badValue | this is not a command
project.rename {"name":"a"} b | badValue | trailing characters
seed 5 | badValue | the seed has to come once, before the first command
"##;

#[test]
fn what_cannot_be_done_says_why_and_where() {
    let last = TWO_SHOTS.lines().count() as u32;
    for row in REFUSED.trim().lines() {
        let row: Vec<&str> = row.split(" | ").collect();
        let [line, code, say] = row[..] else {
            panic!("{row:?}")
        };
        // Notes, empty lines and the line ends of another system do not move the number.
        let text = format!("\u{feff}{TWO_SHOTS}\n# a note\n{line} # another\n");
        let text = text.replace('\n', "\r\n");
        let Err(Wrong::Command { line, refusal }) = run_file(&Files::new(), &text) else {
            panic!("{line} was not refused")
        };
        assert_eq!((refusal.code.as_str(), refusal.say.as_str()), (code, say));
        if say.contains("there is no command") {
            assert!(
                refusal
                    .fix
                    .as_ref()
                    .is_some_and(|fix| fix.contains("entity.create"))
            );
        }
        if say.contains("\"coat_color2\"") {
            let near = "there are coat_weight, coat_color, coat_roughness, coat_roughness_anisotropy, coat_ior, coat_darkening";
            assert_eq!(refusal.fix.as_deref(), Some(near));
        }
        assert_eq!(line, last + 3);
    }
    let seed = run_file(&Files::new(), "seed 281474976710656").unwrap_err();
    assert_eq!(
        seed.to_string(),
        "line 1: the seed should be a whole number from 0 to 281474976710655"
    );
    for (envelope, why) in [
        (r#"{"by":"pe_me"}"#, "\"name\" is missing"),
        (r#"{"name":"batch"}"#, "\"by\" is missing"),
        (r#"{"name":"batch","by":"me"}"#, "\"by\" should be script"),
        (
            r#"{"name":"batch","by":"agent","base":-1}"#,
            "\"base\" should not be below 0",
        ),
        (
            r#"{"name":"batch","by":"agent","seen":1}"#,
            "\"seen\" is not known here",
        ),
        (r#"{"name":"batch""#, "EOF while parsing an object"),
    ] {
        let said = Envelope::read(envelope).unwrap_err().say;
        assert!(said.starts_with(why), "{said}");
    }
}

#[test]
fn a_picture_changes_one_field_at_a_time() {
    let mut world = World::new();
    let shape =
        |(_, one): &(_, &kino_document::Entity)| matches!(one.main().unwrap().body, Body::Box(_));
    let entity = *world.project.entities.iter().find(shape).unwrap().0;
    let mut states = vec![world.project.to_files()];
    let fields = r#""name":"a.png"|"uv":1|"channel":"g"|"space":"p3"|"move":[0.5,-1]|"size":[-2,0.5]|"turn":90|"repeat":"mirror"|"lay":"sides"|"green":"down""#;
    let asset = format!(r#""asset":"{}""#, "0a".repeat(32));
    for field in std::iter::once(asset.as_str()).chain(fields.split('|')) {
        let maps = format!(r#"{{"geometry_normal":{{{field}}}}}"#);
        let one = format!(r#"{{"entity":"{entity}","maps":{maps}}}"#);
        world.run("entity.setMaterial", &one).unwrap();
        states.push(world.project.to_files());
        // What is said to be the same again is no step.
        world.run("entity.setMaterial", &one).unwrap();
        assert_eq!(world.steps().0, states.len() - 1, "{field}");
        assert!(Project::open(states.last().unwrap()).unwrap().0 == world.project);
        assert_eq!(world.project.broken()[..], [], "{field}");
    }
    let map = &world.project.entities[&entity].materials["main"].maps["geometry_normal"];
    let mut line = String::new();
    map.write().write_line(&mut line);
    for field in fields.split('|').chain([asset.as_str()]) {
        assert!(line.contains(field), "{line} without {field}");
    }
    // One step puts a value there and takes the picture out.
    let both =
        r#""values":{"base_color":{"space":"linear","v":[1,0,0]}},"maps":{"geometry_normal":null}"#;
    let both = format!(r#"{{"entity":"{entity}",{both}}}"#);
    world.run("entity.setMaterial", &both).unwrap();
    let material = &world.project.entities[&entity].materials["main"];
    assert_eq!((material.maps.len(), material.base.len()), (0, 1));
    for before in states.iter().rev() {
        world.run("history.undo", "{}").unwrap();
        assert!(world.project.to_files() == *before);
    }
}

/// One that was there before may be turned by hand, and a new one stands as its file says.
#[test]
fn only_a_new_file_stands_upright_by_itself() {
    let mut world = World::new();
    let shape =
        |(_, one): &(_, &kino_document::Entity)| matches!(one.main().unwrap().body, Body::Box(_));
    let entity = *world.project.entities.iter().find(shape).unwrap().0;
    let [a, b] = ["0a", "0b"].map(|two| format!(r#""asset":"{}""#, two.repeat(32)));
    let args = |given: &str| format!(r#"{{"entity":"{entity}","maps":{{"base_color":{given}}}}}"#);
    let mut states = vec![world.project.to_files()];
    for (given, way, turn) in [
        (format!(r#"{{{a}}}"#), 2, 0.0),
        (r#"{"way":1,"turn":-90}"#.into(), 1, -90.0),
        (format!(r#"{{{a},"name":"found.jpg"}}"#), 1, -90.0),
        (r#"{"size":[2,2]}"#.into(), 1, -90.0),
        (format!(r#"{{{b},"way":1}}"#), 1, -90.0),
        (format!(r#"{{{a}}}"#), 2, -90.0),
        (r#"{"turn":5}"#.into(), 2, 5.0),
        (r#"{"way":1}"#.into(), 1, 5.0),
        (r#"{"way":2}"#.into(), 2, 5.0),
    ] {
        world.run("entity.setMaterial", &args(&given)).unwrap();
        let map = &world.project.entities[&entity].materials["main"].maps["base_color"];
        assert_eq!((map.way, map.turn.fixed()), (way, Some(&turn)), "{given}");
        let files = world.project.to_files();
        let text = String::from_utf8_lossy(&files[&format!("entities/{entity}.json")]).into_owned();
        assert_eq!(text.contains("\"way\""), way != 1, "{text}");
        states.push(files);
    }
    for (way, why) in [
        ("3", "cannot be 3"),
        ("0", "cannot be 0"),
        ("\"up\"", "\"way\""),
    ] {
        let no = world.run("entity.setMaterial", &args(&format!(r#"{{"way":{way}}}"#)));
        let no = no.unwrap_err();
        assert!(no.code == Code::BadValue && no.say.contains(why), "{no:?}");
        assert!(world.project.to_files() == *states.last().unwrap());
    }
    for (name, back) in [("history.undo", true), ("history.redo", false)] {
        for n in 1..states.len() {
            world.run(name, "{}").unwrap();
            let n = if back { states.len() - 1 - n } else { n };
            assert!(world.project.to_files() == states[n], "{name} {n}");
        }
    }
}

#[test]
fn a_surface_takes_all_that_openpbr_has() {
    let mut world = World::new();
    let shape =
        |(_, one): &(_, &kino_document::Entity)| matches!(one.main().unwrap().body, Body::Box(_));
    let entity = *world.project.entities.iter().find(shape).unwrap().0;
    let before = world.project.to_files();
    let args = |more: &str| format!(r#"{{"entity":"{entity}"{more}}}"#);
    // There is nothing to take out.
    let nothing = world.run("entity.resetMaterial", &args("")).unwrap();
    assert_eq!((nothing.len(), world.steps()), (0, (0, 0)));
    let all = include_str!("../../../../tests/values/every-material-value.json");
    let all = Json::read(all, 1).unwrap();
    let kino_document::Is::Object(rows) = &all.is else {
        panic!()
    };
    assert_eq!(rows.len(), 41);
    for (name, value) in rows {
        let mut text = String::new();
        value.write_line(&mut text);
        let one = args(&format!(r#","values":{{"{name}":{text}}}"#));
        world.run("entity.setMaterial", &one).unwrap();
    }
    let base = &world.project.entities[&entity].materials["main"].base;
    let same = |(name, value): &(String, Json)| base[name].write() == *value;
    assert!(rows.iter().all(same));
    let full = world.project.to_files();
    world.run("entity.resetMaterial", &args("")).unwrap();
    assert!(world.project.to_files() == before);
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == full);
    for _ in 0..41 {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == before);
}

#[test]
fn what_a_hand_makes_keeps_everything_else() {
    let mut world = World::new();
    let (id, (scene, _)) = world.project.placements.iter().nth(1).unwrap();
    let (id, scene, entity) = (*id, *scene, world.project.placements[id].1.entity);
    let metal = r#"{"main":{"base":{"x":1,"base_color":"?"},"y":[2]},"z":{}}"#;
    world.project.entities.get_mut(&entity).unwrap().materials =
        Json::read(metal, 1).unwrap().to().unwrap();
    let (before, motions) = (world.project.to_files(), world.project.motions.clone());

    let args = format!(r#"{{"placement":"{id}","s":[1,-2,3]}}"#);
    world.run("placement.scale", &args).unwrap();
    assert!(world.project.motions == motions);
    let size = &world.project.placements[&id].1.at.s;
    assert_eq!(size.fixed(), Some(&[1.0, -2.0, 3.0]));
    // Its own mirror image is as large as it, and with another size it comes after that.
    for (flip, is) in [
        (r#""flip":"y""#, [1.0, 2.0, 3.0]),
        (r#""flip":"y""#, [1.0, -2.0, 3.0]),
        (r#""flip":"x","s":[4,5,6]"#, [-4.0, 5.0, 6.0]),
        (r#""s":[1,-2,3]"#, [1.0, -2.0, 3.0]),
    ] {
        let args = format!(r#"{{"placement":"{id}",{flip}}}"#);
        world.run("placement.scale", &args).unwrap();
        assert_eq!(world.project.placements[&id].1.at.s.fixed(), Some(&is));
    }

    let red = r#"{"space":"srgb","v":[0.8,0.2,0.1]}"#;
    let args = format!(r#"{{"entity":"{entity}","values":{{"base_color":{red}}}}}"#);
    world.run("entity.setMaterial", &args).unwrap();
    let is = world.project.entities[&entity].materials.clone();
    let wanted = Json::read(&metal.replace("\"?\"", red), 1).unwrap();
    assert!(is == wanted.to().unwrap());

    let view = r#"{"p":[4,3,6.0000004],"q":[0,3,0,4],"lens":50}"#;
    let args = format!(
        r#"{{"id":"pl_00000000000000000000000001","newEntity":"en_00000000000000000000000001","scene":"{scene}","name":"Eye","view":{view}}}"#
    );
    world.run("camera.createFromView", &args).unwrap();
    let (stands_in, camera) = world.project.placements.values().next().unwrap();
    let Body::Camera(body) = &world.project.entities[&camera.entity].main().unwrap().body else {
        panic!()
    };
    assert_eq!((*stands_in, body.lens.fixed()), (scene, Some(&50.0)));
    assert_eq!(camera.at.p.fixed(), Some(&[4.0, 3.0, 6.0]));
    assert_eq!(camera.at.q.fixed().unwrap().q(), [0.0, 0.6, 0.0, 0.8]);

    let args = format!(r#"{{"scene":"{scene}","sky":{{"kind":"color","color":{red}}}}}"#);
    world.run("scene.setSky", &args).unwrap();
    assert!(world.project.scenes[&scene].sky.color.is_some());

    assert_eq!(world.steps(), (8, 0));
    for _ in 0..8 {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == before);
}

#[test]
fn every_command_does_what_it_says() {
    let project = after(
        r##"
        second = film.create {"name":"Tall"}
        film.setFormat {"film":"$second","size":[1080,1920],"fps":[25,1],"startTimecode":"25:00:00:24"}
        entity.rename {"entity":"$box","name":"# not a note"}
        entity.setBody {"entity":"$box","body":{"params":{"size":[1,1,1.5]}}}
        entity.setBody {"entity":"$ball","body":{"shape":"plane"}}
        entity.setBody {"entity":"$b","body":{"sensor":[24,18]}}
        more = scene.create {"name":"$$5","location":"lo_01kdvdna03e008000000000003"}
        batch {"name":"Third scene","commands":[{"name":"scene.create","args":{"name":"Street"}}]}
        there = placement.drop {"scene":"$more","entity":"$b","p":[0.12345678,0,0],"q":[0,3,0,4],"s":[1,2,-3]}
        x = shot.add {"film":"$film","scene":"$more","camera":"$there","length":1000000000}
        shot.setCamera {"shot":"$x","camera":null}
        shot.add {"film":"$film","scene":"$set","length":1,"after":"sh_01kdvdna0pe00800000000000p"}
        "##,
    );
    let film = project.films.values().next_back().unwrap();
    assert_eq!((film.size, film.fps), ([1080, 1920], [25, 1]));
    assert_eq!(
        (film.name.as_str(), film.start_timecode.as_str()),
        ("Tall", "25:00:00:24")
    );
    let entities: Vec<_> = project.entities.values().collect();
    assert_eq!(entities[1].name, "# not a note");
    assert!(
        matches!(&entities[1].main().unwrap().body, Body::Box(it) if it.params.size == Value::Fixed([1.0, 1.0, 1.5]))
    );
    assert!(
        matches!(&entities[2].main().unwrap().body, Body::Plane(it) if it.params.size == Value::Fixed([1.0; 2])
            // Nothing is left of the ball.
            && it.params.unknown.is_empty())
    );
    let Body::Camera(camera) = &entities[4].main().unwrap().body else {
        panic!()
    };
    assert_eq!(
        (camera.sensor, camera.lens.fixed()),
        ([24.0, 18.0], Some(&50.0))
    );
    let scenes = project
        .scenes
        .values()
        .map(|s| (s.number.as_str(), s.name.as_str()));
    let scenes: Vec<_> = scenes.collect();
    assert_eq!(
        scenes,
        [("001", "Scene 1"), ("002", "$5"), ("003", "Street")]
    );
    let places = project.locations.values().map(|l| l.name.as_str());
    assert_eq!(places.collect::<Vec<_>>(), ["Stage", "Street"]);
    let at = &project.placements.values().next_back().unwrap().1.at;
    assert_eq!(at.p.fixed(), Some(&[0.123457, 0.0, 0.0]));
    assert_eq!(at.q.fixed().unwrap().q(), [0.0, 0.6, 0.0, 0.8]);
    assert_eq!(at.s.fixed(), Some(&[1.0, 2.0, -3.0]));
    let mut shots: Vec<_> = project.shots.values().map(|(_, shot)| shot).collect();
    shots.sort_by_key(|shot| &shot.order);
    let rate = FrameRate::new(24, 1).unwrap();
    let shots = shots
        .iter()
        .map(|shot| (shot.number.as_str(), rate.frame_at(shot.length)));
    let expected = [
        ("001-0010", 60),
        ("001-0015", 1),
        ("001-0020", 36),
        ("002-0010", 34),
    ];
    assert_eq!(shots.collect::<Vec<_>>(), expected);
    assert_eq!(project.shots.values().next_back().unwrap().1.camera, None);

    // Nothing is left of the scene but what does not depend on the camera and the box.
    let mut world = World::new();
    let ids: Vec<PlacementId> = world.project.placements.keys().copied().collect();
    let ball = &mut world.project.placements.get_mut(&ids[2]).unwrap().1;
    ball.parent = Some(Parent {
        placement: ids[1],
        ..Parent::default()
    });
    let ball = ball.clone();
    let there = |project: &Project| whereabouts(project, ids[2], Time::default()).unwrap();
    let stood = there(&world.project);
    let before = world.project.to_files();
    for id in [ids[1], ids[3]] {
        world
            .run("placement.delete", &format!(r#"{{"placement":"{id}"}}"#))
            .unwrap();
    }
    let left = &world.project;
    let ball = Placement {
        parent: None,
        at: left.placements[&ids[2]].1.at.clone(),
        ..ball
    };
    assert!(left.motions.is_empty() && left.placements[&ids[2]].1 == ball);
    let [was, is] = [stood, there(left)].map(|is| [is.p, is.facing]);
    let mut both = was.as_flattened().iter().zip(is.as_flattened());
    assert!(
        both.all(|(was, is)| (was - is).abs() < 1e-12),
        "{was:?} {is:?}"
    );
    let cameras = left.shots.values().map(|(_, shot)| shot.camera);
    assert_eq!(cameras.collect::<Vec<_>>(), [None, Some(ids[4])]);
    for _ in 0..2 {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == before);

    // What is so already makes no step, and what is new ends what was taken back.
    world
        .run("project.rename", r#"{"name":"Two shots"}"#)
        .unwrap();
    assert_eq!(world.steps(), (0, 2));
    world.run("project.rename", r#"{"name":"Two"}"#).unwrap();
    assert_eq!(world.steps(), (1, 0));

    // The number of a shot that was taken out is not used again.
    let film = world.project.films.values_mut().next().unwrap();
    film.retired_numbers.insert("001-0500".into());
    let (film, scene) = (film.id, *world.project.scenes.keys().next().unwrap());
    let id = Dice(5).id("sh");
    let args = format!(r#"{{"id":{id},"film":"{film}","scene":"{scene}","length":1}}"#);
    world.run("shot.add", &args).unwrap();
    let mut shots = world.project.shots.values();
    assert!(shots.any(|(_, shot)| shot.number == "001-0510"));
}

#[test]
fn what_would_go_nowhere_or_was_calculated_is_refused() {
    let mut world = World::new();
    let id = *world.project.placements.keys().nth(1).unwrap();
    let far = format!(r#"{{"placement":"{id}","p":[9e15,0,0]}}"#);
    world.run("placement.move", &far).unwrap();
    let back = format!(r#"{{"placement":"{id}","p":[-1e300,0,0]}}"#);
    assert_eq!(
        world.run("placement.move", &back).unwrap_err().code,
        Code::OutOfRange
    );
    world.project.placements.get_mut(&id).unwrap().1.at.p = Value::Formula(Default::default());
    let said = world.run("placement.move", &far).unwrap_err();
    assert_eq!(
        (said.code, said.say.contains("changes with time")),
        (Code::BadValue, true)
    );
    let turn = format!(r#"{{"placement":"{id}","q":[0,1,0,0]}}"#);
    let said = world.run("placement.rotate", &turn).unwrap_err();
    assert!(said.code == Code::BadValue && said.say.contains("changes with time"));
    // The path is at the other end of everything, seen from here.
    let at = |world: &mut World, p, q| {
        world.project.placements.get_mut(&id).unwrap().1.at = At {
            p,
            q,
            ..At::default()
        };
    };
    at(
        &mut world,
        Value::Fixed([-9e15, 0.0, 0.0]),
        Value::default(),
    );
    let said = world.run("placement.rotate", &turn).unwrap_err();
    assert_eq!(said.code, Code::OutOfRange);
    let calculated = Value::Formula(Default::default());
    at(&mut world, Value::Fixed([0.0; 3]), calculated);
    let said = world.run("placement.rotate", &turn).unwrap_err();
    assert!(said.code == Code::BadValue && said.say.contains("changes with time"));
    // Without a path, its place would have to be the first point of one.
    let still = *world.project.placements.keys().nth(2).unwrap();
    let ball = &mut world.project.placements.get_mut(&still).unwrap().1;
    ball.at.p = Value::Formula(Default::default());
    let mut dice = Dice(6);
    let [take, layer, point, start] = ["tk", "ly", "pt", "pt"].map(|kind| dice.id(kind));
    let args = format!(
        r#"{{"placement":"{still}","t":{SECOND},"p":[1,0,0],"take":{take},"layer":{layer},"point":{point},"start":{start}}}"#
    );
    let said = world.run("motion.setPointAt", &args).unwrap_err();
    assert!(said.code == Code::BadValue && said.say.contains("changes with time"));
    // A body of a shape that only a newer version knows.
    let ball = *world.project.entities.keys().nth(2).unwrap();
    let entity = world.project.entities.get_mut(&ball).unwrap();
    entity.parts.get_mut("main").unwrap().body = Body::default();
    let args = format!(r#"{{"entity":"{ball}","body":{{"shape":"ball"}}}}"#);
    let said = world.run("entity.setBody", &args).unwrap_err();
    assert!(said.say.contains("does not know"), "{said:?}");
    // A camera of another scene.
    let shot = *world.project.shots.keys().next().unwrap();
    world.project.shots.get_mut(&shot).unwrap().1.scene = Some(SceneId::default());
    let camera = *world.project.placements.keys().nth(3).unwrap();
    let args = format!(r#"{{"shot":"{shot}","camera":"{camera}"}}"#);
    assert!(
        world
            .run("shot.setCamera", &args)
            .unwrap_err()
            .say
            .contains("another scene")
    );
    world.project.shots.get_mut(&shot).unwrap().1.scene = None;
    assert!(
        world
            .run("shot.setCamera", &args)
            .unwrap_err()
            .say
            .contains("no scene")
    );
}

type Points = Vec<(f64, [f64; 3])>;

/// The points of the path, with the seconds they have.
fn path(project: &Project, id: PlacementId) -> Points {
    let motion = project.motions.iter().find(|((_, of), _)| *of == id);
    let layers = motion
        .iter()
        .flat_map(|(_, motion)| &motion.takes[0].layers);
    let paths = layers.filter_map(|layer| layer.position.as_ref()?.path.as_ref());
    let points = paths.flat_map(|path| &path.points);
    points
        .map(|point| (point.t.map_or(f64::NAN, Time::seconds), point.p))
        .collect()
}

#[test]
fn a_point_at_a_moment_keeps_what_was_there() {
    let zero = [0.0; 3];
    let one = [1.0, 0.0, 0.0];
    // What is asked for in turn, each seen from which shot, and the path it makes.
    let check = |moments: &[(Option<usize>, i64)], expected: &[(f64, [f64; 3])]| {
        let mut world = World::new();
        let mut dice = Dice(4);
        // A camera, moved to the origin.
        let id = *world.project.placements.keys().nth(3).unwrap();
        world
            .run(
                "placement.move",
                &format!(r#"{{"placement":"{id}","p":[0,0,0]}}"#),
            )
            .unwrap();
        for (shot, t) in moments {
            let shot = shot.map(|shot| *world.project.shots.keys().nth(shot).unwrap());
            let ids = ["take", "layer", "point", "start"]
                .into_iter()
                .zip(["tk", "ly", "pt", "pt"]);
            let ids = ids.map(|(name, kind)| format!(r#","{name}":{}"#, dice.id(kind)));
            let ids: String = ids.collect();
            let seen = shot.map(|id: ShotId| format!(r#","seenShot":"{id}""#));
            let text = format!(
                r#"{{"name":"motion.setPointAt","by":"pe_me","args":{{"placement":"{id}","t":{t},"p":[1,0,0]{ids}}}{}}}"#,
                seen.unwrap_or_default()
            );
            world
                .history
                .run(&mut world.project, Envelope::read(&text).unwrap())
                .unwrap();
        }
        assert_eq!(path(&world.project, id), expected, "{moments:?}");
        let motion = world
            .project
            .motions
            .values()
            .find(|motion| motion.placement == id);
        if let Some(take) = motion.map(|motion| &motion.takes[0]) {
            let range = [expected[0].0, expected.last().unwrap().0];
            assert_eq!(take.range.map(Time::seconds), range);
            // The camera keeps its direction.
            assert_eq!(take.layers[0].facing, None);
        } else {
            let at = &world.project.placements[&id].1.at;
            assert_eq!(at.p.fixed(), Some(&one));
        }
    };
    check(&[(None, 2 * SECOND)], &[(0.0, zero), (2.0, one)]);
    check(&[(None, -2 * SECOND)], &[(-2.0, one), (0.0, zero)]);
    check(&[(None, 0)], &[]);
    // A third of a frame is the same moment on a screen, and not without one.
    let (first, second) = (Some(0), Some(1));
    let third = 2 * SECOND + SECOND / 72;
    check(
        &[(first, 2 * SECOND), (first, third)],
        &[(0.0, zero), (2.0, one)],
    );
    check(
        &[(None, 2 * SECOND), (None, third)],
        &[(0.0, zero), (2.0, one), (2.0 + 1.0 / 72.0, one)],
    );
    // The second shot begins at 2.5 s, and until then nobody has seen it move.
    check(&[(second, 3 * SECOND)], &[(2.5, zero), (3.0, one)]);
    // Before the path began it stood where the path began. So it does until the new point.
    check(
        &[(second, 3 * SECOND), (second, SECOND)],
        &[(1.0, one), (2.5, zero), (3.0, one)],
    );
    check(
        &[(None, -2 * SECOND), (None, -SECOND)],
        &[(-2.0, one), (-1.0, one), (0.0, zero)],
    );
    check(
        &[(None, -2 * SECOND), (second, -3 * SECOND)],
        &[(-3.0, one), (-2.0, one), (0.0, zero)],
    );
    // Seen from a shot that begins earlier than the path, it stood there from that beginning on.
    check(
        &[(second, 3 * SECOND), (first, SECOND)],
        &[(0.0, zero), (1.0, one), (2.5, zero), (3.0, one)],
    );
    // That is where the path began, and not where it is without one.
    check(
        &[
            (second, 3 * SECOND),
            (second, 5 * SECOND / 2),
            (first, SECOND),
        ],
        &[(0.0, one), (1.0, one), (2.5, one), (3.0, one)],
    );

    // Points without a time only bend the path. They stay between the same moments.
    let bent = |times: &[&str], t: f64| {
        let mut files = run_file(&Files::new(), TWO_SHOTS).unwrap().files;
        for bytes in files.values_mut() {
            let mut text = String::from_utf8(bytes.clone()).unwrap();
            for time in times {
                text = text.replace(&format!(r#"],"t":{time}}}"#), "]}");
            }
            *bytes = text.into_bytes();
        }
        let id = "pl_01kdvdna0ae00800000000000a";
        let t = (t * SECOND as f64) as i64;
        let line = format!(r#"motion.setPointAt {{"placement":"{id}","t":{t},"p":[1,0,0]}}"#);
        let project = Project::open(&run_file(&files, &line).unwrap().files)
            .unwrap()
            .0;
        let points = path(&project, PlacementId::parse(id).unwrap());
        points
            .iter()
            .map(|(t, _)| format!("{t} "))
            .collect::<String>()
    };
    assert_eq!(bent(&["1411200000"], 3.0), "0 NaN 3 4 ");
    assert_eq!(bent(&["1411200000"], 5.0), "0 NaN 4 5 ");
    assert_eq!(
        bent(&["0", "1411200000", "2822400000"], 1.0),
        "0 NaN NaN NaN 1 "
    );
}

#[test]
fn the_path_comes_along() {
    let moving = |lines: &str| {
        let project = after(lines);
        let id = *project.placements.keys().nth(1).unwrap();
        (path(&project, id), project.placements[&id].1.at.clone())
    };
    let near = |is: &Points, expected: [[f64; 3]; 3]| {
        let far = is
            .iter()
            .zip(expected)
            .flat_map(|((_, a), b)| [0, 1, 2].map(|i| (a[i] - b[i]).abs()));
        assert!(is.len() == 3 && far.fold(0.0, f64::max) < 1e-6, "{is:?}");
    };
    let (points, at) = moving("placement.move {\"placement\":\"$moving\",\"p\":[-9,2.7,3]}");
    near(
        &points,
        [[-9.0, 2.7, 3.0], [1.0, 2.7, 5.0], [11.0, 2.7, 1.0]],
    );
    assert_eq!(at.p.fixed(), Some(&[-9.0, 2.7, 3.0]));
    // A quarter turn around the vertical: x goes to -z, and z to x.
    let quarter = "placement.rotate {\"placement\":\"$moving\",\"q\":[0,5,0,5]}";
    let (points, at) = moving(quarter);
    near(
        &points,
        [[-10.0, 0.7, 0.0], [-8.0, 0.7, -10.0], [-12.0, 0.7, -20.0]],
    );
    assert_eq!(at.p.fixed(), Some(&[-10.0, 0.7, 0.0]));
    let far = "motion.setPointAt {\"placement\":\"$moving\",\"t\":2822400000,\"p\":[990,0.7,0]}\n";
    near(
        &moving(&format!("{far}{quarter}")).0,
        [[-10.0, 0.7, 0.0], [-8.0, 0.7, -10.0], [-10.0, 0.7, -1000.0]],
    );
    // Taken from a turn that is there already, only the difference counts.
    let (points, _) = moving(&format!(
        "{quarter}\n{}",
        quarter.replace("[0,5,0,5]", "[0,0,0,1]")
    ));
    near(
        &points,
        [[-10.0, 0.7, 0.0], [0.0, 0.7, 2.0], [10.0, 0.7, -2.0]],
    );
    // A direction that is as good as one stays as it was given.
    let (_, at) = moving("placement.rotate {\"placement\":\"$moving\",\"q\":[0,0.001,0,1]}");
    assert_eq!(at.q.fixed().unwrap().q(), [0.0, 0.001, 0.0, 1.0]);
    let (points, at) = moving("motion.clear {\"placement\":\"$moving\",\"p\":[1,2,3]}");
    assert_eq!((points.len(), at.p.fixed()), (0, Some(&[1.0, 2.0, 3.0])));
    let (points, at) = moving("motion.clear {\"placement\":\"$moving\"}");
    assert_eq!((points.len(), at.p.fixed()), (0, Some(&[-10.0, 0.7, 0.0])));
}

#[test]
fn all_takes_come_along_but_not_what_is_added_to_them() {
    let mut world = World::new();
    let motion = world.project.motions.values_mut().next().unwrap();
    let id = motion.placement;
    let mut added = motion.takes[0].layers[0].clone();
    (added.id, added.mode) = (LayerId::new(1, [1; 10]), "add".into());
    motion.takes[0].layers.push(added);
    let mut other = motion.takes[0].clone();
    other.id = TakeId::new(1, [1; 10]);
    motion.takes.push(other);

    let points = |world: &World| -> Vec<Vec<[f64; 3]>> {
        let motion = world.project.motions.values().next().unwrap();
        let layers = motion.takes.iter().flat_map(|take| &take.layers);
        let paths = layers.map(|layer| layer.position.as_ref().unwrap().path.as_ref().unwrap());
        paths
            .map(|path| path.points.iter().map(|point| point.p).collect())
            .collect()
    };
    let old = points(&world)[0].clone();
    let args = format!(r#"{{"placement":"{id}","p":[-9,2.7,3]}}"#);
    world.run("placement.move", &args).unwrap();
    let moved = vec![[-9.0, 2.7, 3.0], [1.0, 2.7, 5.0], [11.0, 2.7, 1.0]];
    assert_eq!(
        points(&world),
        [&moved, &old, &moved, &old].map(Clone::clone)
    );
}

#[test]
fn the_same_text_makes_the_same_ids() {
    let ran = |text: &str| run_file(&Files::new(), text).unwrap();
    let first = ran(TWO_SHOTS);
    let noted = TWO_SHOTS.replace('\n', " # and\r\n\r\n");
    assert!(ran(&format!("\u{feff}{noted}")) == first);
    let unseeded = TWO_SHOTS.replace("seed 1767225600000", "");
    assert!(ran(&unseeded) == ran(&unseeded.replace('\n', "\r\n")) && ran(&unseeded) != first);
    // On a project that has these ids already, new ones are found.
    let twice = run_file(&first.files, TWO_SHOTS).unwrap().files;
    let project = Project::open(&twice).unwrap().0;
    assert_eq!((project.entities.len(), project.placements.len()), (10, 10));
}
