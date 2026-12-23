use std::collections::BTreeMap;

use kino_document::{
    At, Body, EntityId, Files, LayerId, Parent, Place, Placement, PlacementId, Project, SceneId,
    ShotId, TakeId, Value,
};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::*;

const TWO_SHOTS: &str = include_str!("../../../tests/commands/two-shots.txt");
const SECOND: i64 = FLICKS_PER_SECOND;

/// Random numbers that are the same in every run (SplitMix64).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }
    fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }
    fn pick<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        (!all.is_empty()).then(|| all[self.below(all.len())])
    }
    fn number(&mut self) -> f64 {
        self.below(40_000) as f64 / 1000.0 - 20.0
    }
    fn point(&mut self) -> String {
        format!("[{},{},{}]", self.number(), self.number(), self.number())
    }
    fn id(&mut self, kind: &str) -> String {
        let id = EntityId::new(self.next(), [7; 10]).to_string();
        format!("\"{kind}{}\"", &id[2..])
    }
}

/// A command that is possible most of the time, and its arguments.
fn some_command(project: &Project, dice: &mut Dice) -> Option<(&'static str, String)> {
    let entities: Vec<_> = project.entities.keys().collect();
    let scenes: Vec<_> = project.scenes.keys().collect();
    let films: Vec<_> = project.films.keys().collect();
    let shots: Vec<_> = project.shots.iter().collect();
    let placements: Vec<_> = project.placements.iter().collect();
    let entity = dice.pick(&entities)?;
    let (scene, film) = (dice.pick(&scenes)?, dice.pick(&films)?);
    let (placement, (stands_in, _)) = dice.pick(&placements)?;
    let (n, p) = (dice.below(1000), dice.point());
    let q = format!("[{},{},0,{}]", dice.number(), dice.number(), dice.number());
    let name = commands::ALL[dice.below(commands::ALL.len())].name;
    let args = match name {
        "project.rename" => format!(r#""name":"Film {n}""#),
        "film.create" => format!(r#""id":{},"name":"Film {n}""#, dice.id("fi")),
        "film.setFormat" => {
            format!(
                r#""film":"{film}","size":[{},1080],"startTimecode":"01:00:00:{:02}""#,
                n + 1,
                n % 24
            )
        }
        "entity.create" if n % 3 == 0 => {
            format!(r#""id":{},"name":"C","kind":"camera""#, dice.id("en"))
        }
        "entity.create" => format!(
            r#""id":{},"name":"Ball","kind":"shape","body":{{"shape":"ball","params":{{"radius":{n}.5}}}}"#,
            dice.id("en")
        ),
        "entity.rename" => format!(r#""entity":"{entity}","name":"Thing {n}""#),
        "entity.setBody" => match project.entities[entity].kind.as_str() {
            "camera" => format!(r#""entity":"{entity}","body":{{"lens":{}}}"#, n + 10),
            _ => format!(
                r#""entity":"{entity}","body":{{"shape":"box","params":{{"size":[{n}.5,1,2]}}}}"#
            ),
        },
        "scene.create" => format!(
            r#""id":{},"name":"Scene {n}","newLocation":{}"#,
            dice.id("sc"),
            dice.id("lo")
        ),
        "placement.drop" => format!(
            r#""id":{},"scene":"{scene}","entity":"{entity}","p":{p},"q":{q}"#,
            dice.id("pl")
        ),
        "placement.move" => format!(r#""placement":"{placement}","p":{p}"#),
        "placement.rotate" => format!(r#""placement":"{placement}","q":{q}"#),
        "placement.delete" => format!(r#""placement":"{placement}""#),
        "motion.setPointAt" => format!(
            r#""placement":"{placement}","t":{},"p":{p},"take":{},"layer":{},"point":{},"start":{}"#,
            (dice.below(200) as i64 - 20) * SECOND / 24,
            dice.id("tk"),
            dice.id("ly"),
            dice.id("pt"),
            dice.id("pt")
        ),
        "motion.clear" => format!(r#""placement":"{placement}""#),
        "shot.add" => {
            let after = dice
                .pick(&shots)
                .filter(|(_, (of, _))| of == film && n % 2 == 0);
            let after = after.map(|(id, _)| format!(r#","after":"{id}""#));
            format!(
                r#""id":{},"film":"{film}","scene":"{stands_in}","length":{}{}"#,
                dice.id("sh"),
                (n as i64 + 1) * 10_000_000,
                after.unwrap_or_default()
            )
        }
        "shot.setCamera" => {
            let (shot, (_, record)) = dice.pick(&shots)?;
            let camera = |entity| {
                project
                    .entities
                    .get(entity)
                    .is_some_and(|e| e.kind == "camera")
            };
            let cameras = placements.iter().filter(|(_, (scene, placement))| {
                Some(*scene) == record.scene && camera(&placement.entity)
            });
            let camera = dice.pick(&cameras.collect::<Vec<_>>());
            let camera = camera.filter(|_| n % 4 > 0);
            let camera = camera.map_or("null".into(), |(id, _)| format!("\"{id}\""));
            format!(r#""shot":"{shot}","camera":{camera}"#)
        }
        _ => {
            let some = (0..1 + dice.below(4)).filter_map(|_| some_command(project, dice));
            let some: Vec<_> = some
                .map(|(name, args)| format!(r#"{{"name":"{name}","args":{args}}}"#))
                .collect();
            format!(r#""name":"Several","commands":[{}]"#, some.join(","))
        }
    };
    Some((name, format!("{{{args}}}")))
}

struct World {
    project: Project,
    history: History,
}

impl World {
    /// The two shots, and in them what a newer version may have written.
    fn new() -> Self {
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
        let world = Self {
            project,
            history: History::default(),
        };
        let written = world.project.to_files();
        let count = |bytes: &Vec<u8>| str::from_utf8(bytes).unwrap().matches("newer").count();
        assert_eq!(written.values().map(count).sum::<usize>(), 3);
        world
    }

    fn run(&mut self, name: &str, args: &str) -> Result<Vec<Place>, Refusal> {
        let text = format!(r#"{{"name":"{name}","args":{args},"by":"pe_me"}}"#);
        self.history.run(&mut self.project, Envelope::read(&text)?)
    }

    fn steps(&self) -> (usize, usize) {
        (self.history.done().len(), self.history.undone().len())
    }
}

#[test]
fn everything_can_be_taken_back_and_done_again() {
    let mut world = World::new();
    let (first, mut dice) = (world.project.to_files(), Dice(1));
    let mut done: BTreeMap<&str, usize> = BTreeMap::new();
    for round in 0..10_000 {
        let (name, args) = some_command(&world.project, &mut dice).unwrap();
        if world.run(name, &args).is_ok() {
            *done.entry(name).or_default() += 1;
        }
        if round % 500 == 0 {
            let again = Project::open(&world.project.to_files()).unwrap().0;
            assert!(again == world.project, "{round}");
        }
    }
    assert_eq!(done.len(), 16);
    assert!(done.values().all(|count| *count > 100), "{done:?}");
    let (last, (steps, _)) = (world.project.to_files(), world.steps());
    for _ in 0..steps {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == first);
    assert_eq!(world.steps(), (0, steps));
    assert_eq!(world.run("history.undo", "{}"), Ok(vec![]));
    for _ in 0..steps {
        world.run("history.redo", "{}").unwrap();
    }
    assert!(world.project.to_files() == last);
    assert_eq!(world.run("history.redo", "{}"), Ok(vec![]));
}

#[test]
fn what_is_refused_leaves_no_trace() {
    let (mut world, mut dice) = (World::new(), Dice(2));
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
    while total < 10_000 {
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
                let cut = cut.or(args.rfind(r#""length":"#).map(|at| (at, at + 9)));
                let Some((at, value)) = cut else { continue };
                let end = value + args[value..].find([']', '}']).unwrap();
                match args.as_bytes()[value] {
                    b'[' => format!("{}[0,0,0,0{}", &args[..value], &args[end..]),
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
        refused.len() == 3 && refused.values().all(|n| *n > 1000),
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
fn after(lines: &str) -> Project {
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
film.setFormat {"film":"$film","startTimecode":"1:00:00:00"} | badValue | "startTimecode" should not be "1:00:00:00"
film.setFormat {"film":"$film","fps":[24,0]} | badValue | "fps" should be a list of 2, each a whole number from 1 to 4294967295
film.setFormat {"film":"fi_00000000000000000000000000"} | unknownId | there is no film fi_00000000000000000000000000
entity.create {"name":"a","kind":"smoke"} | badValue | nothing of the kind "smoke" can be made
entity.create {"name":"a","kind":"shape"} | badValue | "body" is missing
entity.create {"name":"a","kind":"shape","body":{"shape":"torus"}} | badValue | there is no such "shape" in the body
entity.create {"name":"a","kind":"shape","body":{"shape":"ball","params":{"size":1}}} | badValue | "size" is not known in this body
entity.create {"name":"a","kind":"camera","body":{"zoom":1}} | badValue | "zoom" is not known in this body
entity.create {"name":"a","kind":"camera","body":5} | badValue | "body" should be a group in { }
entity.rename {"entity":"en_00000000000000000000000000","name":"a"} | unknownId | there is no entity en_00000000000000000000000000
entity.setBody {"entity":"$box","body":{"radius":1}} | badValue | "radius" is not known in this body
entity.setBody {"entity":"$box","body":{"shape":"torus"}} | badValue | there is no such "shape" in the body
scene.create {"name":"a","newLocation":"lo_00000000000000000000000000","location":"lo_01kdvdna03e008000000000003"} | badValue | a scene needs either "location" or "newLocation"
scene.create {"name":"a","newLocation":null} | badValue | a scene needs either "location" or "newLocation"
scene.create {"name":"a","location":"lo_00000000000000000000000000"} | unknownId | there is no location lo_00000000000000000000000000
placement.drop {"scene":"$set","entity":"$box","s":[1,0,1]} | outOfRange | "s" cannot be 0 in any direction
placement.drop {"scene":"$set","entity":"$box","q":[0,0,0,0]} | outOfRange | "q" needs a length to be a direction
placement.drop {"scene":"$set","entity":"$box","id":"$wide"} | badValue | pl_01kdvdna0ce00800000000000c is already used
placement.move {"placement":"$moving","p":[1e999,0,0]} | badValue | "p" should be a list of 3, each a number below 1.8e308
placement.move {"placement":"$moving","p":[1,2]} | badValue | "p" should be a list of 3, each a number below 1.8e308
placement.rotate {"placement":"$moving","q":[0,0,0,0]} | outOfRange | "q" needs a length to be a direction
placement.delete {"placement":"pl_00000000000000000000000000"} | unknownId | there is no placement pl_00000000000000000000000000
motion.setPointAt {"placement":"$wide","t":705600000,"p":[0,0,0],"point":null} | badValue | "point" is missing
motion.setPointAt {"placement":"$moving","t":705600000,"p":[0,0,0],"point":"pt_01kdvdna0he00800000000000h"} | badValue | pt_01kdvdna0he00800000000000h is already used
shot.add {"film":"$film","scene":"$set","length":0} | outOfRange | "length" has to be more than 0
shot.add {"film":"$film","scene":"$set","length":1,"camera":"$moving"} | badValue | pl_01kdvdna0ae00800000000000a is not a camera
batch {"name":"a","commands":[{"name":"film.create","args":{"name":"a","id":"fi_00000000000000000000000000"}},{"name":"shot.add","args":{"film":"fi_00000000000000000000000000","scene":"$set","length":1,"after":"sh_01kdvdna0pe00800000000000p"}}]} | badValue | command 2: sh_01kdvdna0pe00800000000000p is in another film
batch {"name":"a","commands":[{"name":"scene.create","args":{"name":"a","id":"sc_00000000000000000000000000"}},{"name":"shot.add","args":{"film":"$film","scene":"sc_00000000000000000000000000","length":1,"camera":"$wide"}}]} | badValue | command 2: pl_01kdvdna0ce00800000000000c stands in another scene
shot.setCamera {"shot":"sh_01kdvdna0pe00800000000000p"} | badValue | "camera" is missing
shot.setCamera {"shot":"sh_01kdvdna0pe00800000000000p","camera":"$moving"} | badValue | pl_01kdvdna0ae00800000000000a is not a camera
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
            assert!(refusal.fix.is_some_and(|fix| fix.contains("entity.create")));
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
fn every_command_does_what_it_says() {
    let project = after(
        r##"
        second = film.create {"name":"Tall"}
        film.setFormat {"film":"$second","size":[1080,1920],"fps":[25,1],"startTimecode":"01:00:00;00"}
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
    let film = project.films.values().last().unwrap();
    assert_eq!((film.size, film.fps), ([1080, 1920], [25, 1]));
    assert_eq!(
        (film.name.as_str(), film.start_timecode.as_str()),
        ("Tall", "01:00:00;00")
    );
    let entities: Vec<_> = project.entities.values().collect();
    assert_eq!(entities[1].name, "# not a note");
    assert!(
        matches!(&entities[1].body, Body::Box(it) if it.params.size == Value::Fixed([1.0, 1.0, 1.5]))
    );
    assert!(
        matches!(&entities[2].body, Body::Plane(it) if it.params.size == Value::Fixed([1.0; 2])
            // Nothing is left of the ball.
            && it.params.unknown.is_empty())
    );
    let Body::Camera(camera) = &entities[4].body else {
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
    let at = &project.placements.values().last().unwrap().1.at;
    assert_eq!(at.p.fixed(), Some(&[0.123457, 0.0, 0.0]));
    assert_eq!(at.q.fixed().unwrap().0, [0.0, 0.6, 0.0, 0.8]);
    assert_eq!(at.s.fixed(), Some(&[1.0, 2.0, -3.0]));
    let mut shots: Vec<_> = project.shots.values().map(|(_, shot)| shot).collect();
    shots.sort_by_key(|shot| &shot.order);
    let rate = FrameRate::new(24, 1).unwrap();
    let shots = shots
        .iter()
        .map(|shot| (shot.number.as_str(), rate.frame_at(shot.length)));
    let expected = [
        ("001-0010", 60),
        ("001-0030", 1),
        ("001-0020", 36),
        ("002-0010", 34),
    ];
    assert_eq!(shots.collect::<Vec<_>>(), expected);
    assert_eq!(project.shots.values().last().unwrap().1.camera, None);

    // Nothing is left of the scene but what does not depend on the camera and the box.
    let mut world = World::new();
    let ids: Vec<PlacementId> = world.project.placements.keys().copied().collect();
    let ball = &mut world.project.placements.get_mut(&ids[2]).unwrap().1;
    ball.parent = Some(Parent {
        placement: ids[1],
        ..Parent::default()
    });
    let ball = Placement {
        parent: None,
        ..ball.clone()
    };
    let before = world.project.to_files();
    for id in [ids[1], ids[3]] {
        world
            .run("placement.delete", &format!(r#"{{"placement":"{id}"}}"#))
            .unwrap();
    }
    let left = &world.project;
    assert!(left.motions.is_empty() && left.placements[&ids[2]].1 == ball);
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
    world.run("project.rename", r#"{"name":""}"#).unwrap();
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
    let far = format!(r#"{{"placement":"{id}","p":[1.7e308,0,0]}}"#);
    world.run("placement.move", &far).unwrap();
    let back = format!(r#"{{"placement":"{id}","p":[-1.7e308,0,0]}}"#);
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
        Value::Fixed([-1.7e308, 0.0, 0.0]),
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
    world.project.entities.get_mut(&ball).unwrap().body = Body::default();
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
    assert_eq!(at.q.fixed().unwrap().0, [0.0, 0.001, 0.0, 1.0]);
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
