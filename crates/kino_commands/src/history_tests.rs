use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use kino_document::{Files, Is, Json, Parent, Place, PlacementId, Project, SceneId};
use kino_math::FLICKS_PER_SECOND;

use crate::random::{Dice, some_command};
use crate::tests::World;
use crate::*;

impl World {
    /// Scene 1 with so many boxes in it, in the order of their ids.
    pub fn with_boxes(count: usize) -> (Self, Vec<PlacementId>) {
        let mut world = Self::new();
        let scene = *world.project.scenes.keys().next().unwrap();
        let entity = *world.project.entities.keys().nth(1).unwrap();
        let mut dice = Dice(count as u64);
        let drops = (0..count).map(|_| {
            let id = dice.id("pl");
            world.did(
                "placement.drop",
                &format!(r#"{{"id":{id},"scene":"{scene}","entity":"{entity}"}}"#),
            );
            PlacementId::parse(id.trim_matches('"')).unwrap()
        });
        let ids = drops.collect();
        (world, ids)
    }

    fn did(&mut self, name: &str, args: &str) {
        self.run(name, args)
            .unwrap_or_else(|refusal| panic!("{name} {args}: {refusal:?}"));
    }

    fn undo_this(&mut self, id: impl ToString) -> Result<Vec<Place>, Refusal> {
        let args = format!(r#"{{"records":["{}"]}}"#, id.to_string());
        self.run("history.undoThis", &args)
    }

    /// It is refused because of a later step with this name, and nothing changes.
    fn is_stopped(&mut self, id: impl ToString, by: &str) {
        let (bytes, steps) = (self.project.to_files(), self.steps());
        let refusal = self.undo_this(id).unwrap_err();
        assert_eq!(refusal.code, Code::LaterChange, "{refusal:?}");
        assert!(refusal.say.starts_with(&format!("\"{by}\" (step ")));
        assert!(self.project.to_files() == bytes && self.steps() == steps);
    }

    /// Someone else than a person asks.
    fn script(&mut self, name: &str, args: &str) -> Result<Vec<Place>, Refusal> {
        let text = format!(r#"{{"name":"{name}","args":{args},"by":"script","when":7}}"#);
        self.history.run(&mut self.project, Envelope::read(&text)?)
    }

    fn asked(&self, question: &str) -> String {
        let mut line = String::new();
        let mut all = Args::new(Json::read(question, 1).unwrap()).unwrap();
        let name: String = all.take("name").unwrap();
        let args = all.raw("args").unwrap_or(Is::Object(Vec::new()).into());
        let answer = self.history.ask(&name, Args::new(args).unwrap());
        answer.unwrap().write_line(&mut line);
        line
    }

    fn at(&self) -> u64 {
        self.history.done().last().map_or(0, |entry| entry.step)
    }
}

fn moves(id: PlacementId, dice: &mut Dice) -> String {
    format!(r#"{{"placement":"{id}","p":{}}}"#, dice.point())
}

#[test]
fn only_the_last_thing_done_to_one_is_taken_back() {
    let (mut world, ids) = World::with_boxes(20);
    let mut dice = Dice(1);
    let scene = world.project.placements[&ids[0]].0;
    let row = |world: &World, id: PlacementId| -> Json {
        let row = world.project.record(&Place::Placement(scene, id));
        row.unwrap()
    };
    let rows = |world: &World| -> Vec<Json> { ids.iter().map(|id| row(world, *id)).collect() };
    for round in 0..200 {
        world.history = History::default();
        // What each looked like before every change to it.
        let mut before: Vec<Vec<Json>> = vec![Vec::new(); 20];
        for _ in 0..100 {
            let one = dice.below(20);
            let was = row(&world, ids[one]);
            let steps = world.steps();
            let args = moves(ids[one], &mut dice);
            if dice.below(2) == 0 {
                world.did("placement.move", &args);
            } else {
                let (id, y) = (ids[one], dice.number());
                let args = format!(r#"{{"placement":"{id}","q":[0,{y},0,1]}}"#);
                world.did("placement.rotate", &args);
            }
            if world.steps() != steps {
                before[one].push(was);
            }
        }
        let one = dice.below(20);
        while let Some(was) = before[one].pop() {
            let mut expected = rows(&world);
            expected[one] = was;
            let steps = world.steps().0;
            world.undo_this(ids[one]).unwrap();
            assert!(rows(&world) == expected, "{round}");
            assert_eq!(world.steps(), (steps + 1, 0));
        }
    }
    // Taking back the last one brings back what it took, and then that can be taken again.
    let (id, before) = (ids[0], world.project.to_files());
    let args = moves(id, &mut dice);
    world.did("placement.move", &args);
    let moved = world.project.to_files();
    world.undo_this(id).unwrap();
    assert!(world.project.to_files() == before);
    world.did("history.undo", "{}");
    assert!(world.project.to_files() == moved);
    world.undo_this(id).unwrap();
    assert!(world.project.to_files() == before);

    for (args, code) in [
        (r#"{"records":[]}"#, Code::BadValue),
        (r#"{"records":["box"]}"#, Code::BadValue),
        ("{}", Code::BadValue),
        (
            r#"{"records":["pl_00000000000000000000000000"]}"#,
            Code::UnknownId,
        ),
    ] {
        assert_eq!(world.run("history.undoThis", args).unwrap_err().code, code);
    }
}

#[test]
fn what_was_changed_again_is_not_lost() {
    let (mut world, ids) = World::with_boxes(2);
    let mut dice = Dice(2);
    let both = |dice: &mut Dice| {
        let [a, b] = [ids[0], ids[1]].map(|id| moves(id, dice));
        let a = format!(r#"{{"name":"placement.move","args":{a}}}"#);
        format!(r#"{{"name":"Both","commands":[{a},{{"name":"placement.move","args":{b}}}]}}"#)
    };
    for round in 0..1000 {
        world.did("batch", &both(&mut dice));
        let p = *world.project.placements[&ids[1]].1.at.p.fixed().unwrap();
        world.did("placement.move", &moves(ids[1], &mut dice));
        if round % 2 == 0 {
            // It looks as if nothing had happened, but somebody wanted it so.
            let args = format!(r#"{{"placement":"{}","p":{p:?}}}"#, ids[1]);
            world.did("placement.move", &args);
        }
        world.is_stopped(ids[0], "placement.move");
    }
    // Another value of the same record is no reason to stop.
    let turn = format!(r#"{{"placement":"{}","q":[0,1,0,1]}}"#, ids[1]);
    world.did("batch", &both(&mut dice));
    world.did("placement.rotate", &turn);
    world.undo_this(ids[0]).unwrap();
}

/// What makes a point of the path of this one, at a second that nobody used.
fn point(id: PlacementId, second: usize, dice: &mut Dice) -> String {
    let t = second as i64 * FLICKS_PER_SECOND;
    // Used when it does not move yet.
    let new = [("take", "tk"), ("layer", "ly"), ("start", "pt")];
    let new = new.map(|(name, kind)| format!(r#""{name}":{}"#, dice.id(kind)));
    let (new, p) = (new.join(","), dice.point());
    format!(
        r#"{{"placement":"{id}","t":{t},"p":{p},{new},"point":{}}}"#,
        dice.id("pt")
    )
}

fn batch(commands: &[(&str, String)]) -> String {
    let all = commands.iter();
    let all = all.map(|(name, args)| format!(r#"{{"name":"{name}","args":{args}}}"#));
    let all = all.collect::<Vec<_>>().join(",");
    format!(r#"{{"name":"Both","commands":[{all}]}}"#)
}

#[test]
fn where_it_stands_and_how_it_moves_are_one_thing() {
    let (mut world, ids) = World::with_boxes(2);
    let (a, b, mut dice) = (ids[0], ids[1], Dice(6));
    let clear = format!(r#"{{"placement":"{a}"}}"#);
    let move_b = ("placement.move", moves(b, &mut dice));
    world.did("placement.move", &moves(a, &mut dice));
    world.did("motion.setPointAt", &point(a, 1, &mut dice));
    let both = batch(&[("motion.clear", clear.clone()), move_b.clone()]);
    world.did("batch", &both);
    // The way it moved would hide where it was put since.
    world.did("placement.move", &moves(a, &mut dice));
    world.is_stopped(b, "placement.move");
    world.undo_this(a).unwrap();
    world.undo_this(b).unwrap();
    assert_eq!(world.project.motions.len(), 2);

    // The other way round.
    world.did("motion.clear", &clear);
    let move_a = ("placement.move", moves(a, &mut dice));
    world.did("batch", &batch(&[move_a, move_b]));
    world.did("motion.setPointAt", &point(a, 1, &mut dice));
    world.is_stopped(b, "motion.setPointAt");
    world.did("history.undo", "{}");
    // Nothing of this is about where it is.
    let turn = format!(r#"{{"placement":"{a}","q":[0,1,0,1]}}"#);
    world.did("placement.rotate", &turn);
    let label = format!(r#"{{"of":"{a}","path":["label"],"to":"left"}}"#);
    world.did("value.set", &label);
    world.undo_this(b).unwrap();
}

#[test]
fn no_later_place_or_motion_is_hidden() {
    let (mut done, mut stopped) = (0, 0);
    for seed in 0..160 {
        let mut dice = Dice(seed);
        let (mut world, ids) = World::with_boxes(2 + seed as usize % 3);
        // For every step, what it put somewhere (false) and what it made move (true).
        let mut about: BTreeMap<u64, Vec<(PlacementId, bool)>> = BTreeMap::new();
        for second in 0..90 {
            let id = dice.pick(&ids).unwrap();
            if dice.below(3) == 0 {
                let steps: Vec<_> = world
                    .history
                    .done()
                    .map(|one| (one.step, one.takes))
                    .collect();
                if world.undo_this(id).is_err() {
                    stopped += 1;
                    continue;
                }
                done += 1;
                let this = world.history.done().last().unwrap().takes.unwrap();
                let what = |step| about.get(&step).map_or(&[][..], Vec::as_slice);
                let taken: Vec<u64> = steps.iter().filter_map(|(_, takes)| *takes).collect();
                for (step, takes) in steps {
                    if step <= this || takes.is_some() || taken.contains(&step) {
                        continue;
                    }
                    let other = |(id, moves): &_| what(this).contains(&(*id, !moves));
                    assert!(!what(step).iter().any(other), "{seed}: {this} hides {step}");
                }
                continue;
            }
            let one = |id: PlacementId, dice: &mut Dice| match dice.below(4) {
                0 => ("motion.clear", format!(r#"{{"placement":"{id}"}}"#)),
                1 => ("motion.setPointAt", point(id, second, dice)),
                _ => ("placement.move", moves(id, dice)),
            };
            let mut both = vec![one(id, &mut dice)];
            let next = dice
                .pick(&ids)
                .filter(|next| *next != id && dice.below(2) == 0);
            both.extend(next.map(|id| one(id, &mut dice)));
            // Taking away a motion that is not there is refused, and so are both.
            if let Ok(touched) = world.run("batch", &batch(&both)) {
                let is = touched.iter().map(|at| match at {
                    Place::Placement(_, id) => (*id, false),
                    Place::Motion(_, id) => (*id, true),
                    _ => panic!("{at:?}"),
                });
                about.insert(world.at(), is.collect());
            }
        }
    }
    assert!(done > 2000 && stopped > 100, "{done} {stopped}");
}

#[test]
fn nothing_is_left_pointing_at_what_went_away() {
    let (mut world, ids) = World::with_boxes(2);
    let mut dice = Dice(3);
    let scene = world.project.placements[&ids[0]].0;
    let drop = |id: &str, scene: SceneId, entity: &str| {
        format!(r#"{{"id":{id},"scene":"{scene}","entity":{entity}}}"#)
    };
    let (entity, placed) = (dice.id("en"), dice.id("pl"));
    let camera = format!(r#"{{"id":{entity},"name":"C","kind":"camera"}}"#);
    let id = |quoted: &str| quoted.trim_matches('"').to_string();

    world.did("entity.create", &camera);
    world.did("placement.drop", &drop(&placed, scene, &entity));
    world.did("project.rename", r#"{"name":"later"}"#);
    world.is_stopped(id(&entity), "placement.drop");

    // Without the placement the entity can go, but then the placement cannot come back.
    let delete = format!(r#"{{"placement":{placed}}}"#);
    world.did("placement.delete", &delete);
    world.undo_this(id(&entity)).unwrap();
    world.is_stopped(id(&placed), "history.undoThis");
    world.did("history.undo", "{}");
    world.undo_this(id(&placed)).unwrap();

    // The camera a shot had before is gone.
    let shot = *world.project.shots.keys().next().unwrap();
    let old = world.project.shots[&shot].1.camera.unwrap();
    let set = |camera: &str| format!(r#"{{"shot":"{shot}","camera":{camera}}}"#);
    world.did("shot.setCamera", &set(&placed));
    world.did("placement.delete", &format!(r#"{{"placement":"{old}"}}"#));
    world.is_stopped(shot, "placement.delete");

    // Its id is in use in another scene now.
    let (other, place) = (dice.id("sc"), dice.id("lo"));
    let args = format!(r#"{{"id":{other},"name":"B","newLocation":{place}}}"#);
    world.did("scene.create", &args);
    world.did("placement.delete", &delete);
    let other = SceneId::parse(&id(&other)).unwrap();
    world.did("placement.drop", &drop(&placed, other, &entity));
    world.is_stopped(shot, "placement.drop");

    // What pointed nowhere before is nobody's fault.
    let gone = PlacementId::new(1, [1; 10]);
    let mut world = World::with_boxes(2).0;
    world.project.shots.get_mut(&shot).unwrap().1.camera = Some(gone);
    let still = &mut world.project.placements.get_mut(&ids[0]).unwrap().1;
    still.parent = Some(Parent {
        placement: gone,
        ..Parent::default()
    });
    world.project.check();
    let (before, step) = (world.project.to_files(), world.at());
    world.did("placement.move", &moves(ids[0], &mut dice));
    world.did("shot.setCamera", &set(&format!("\"{old}\"")));
    world.did("placement.move", &moves(ids[1], &mut dice));
    world.undo_this(ids[0]).unwrap();
    // But nobody makes it so once more, unless all goes back to where it was.
    let refusal = world.undo_this(shot).unwrap_err();
    assert_eq!(refusal.code, Code::UnknownId);
    world.undo_this(ids[1]).unwrap();
    world.did("history.goTo", &format!(r#"{{"step":{step}}}"#));
    assert!(world.project.to_files() == before);
}

#[test]
fn the_list_leads_anywhere_and_back() {
    let (mut world, ids) = World::with_boxes(5);
    let mut dice = Dice(4);
    let mut then: BTreeMap<u64, Files> = BTreeMap::new();
    world.did("history.goTo", r#"{"step":0}"#);
    then.insert(0, world.project.to_files());
    world.did("history.goTo", r#"{"step":5}"#);
    while world.at() < 30 {
        then.insert(world.at(), world.project.to_files());
        let id = dice.pick(&ids).unwrap();
        world.did("placement.move", &moves(id, &mut dice));
    }
    then.insert(30, world.project.to_files());
    let steps: Vec<u64> = then.keys().copied().collect();
    for _ in 0..300 {
        let step = dice.pick(&steps).unwrap();
        world.did("history.goTo", &format!(r#"{{"step":{step}}}"#));
        assert!(world.project.to_files() == then[&step]);
        assert_eq!(world.at(), step);
    }
    world.did("history.goTo", r#"{"step":20}"#);
    assert_eq!(world.run("history.goTo", r#"{"step":20}"#), Ok(vec![]));
    // What was refused, and what changes nothing, does not end what can be done again.
    assert!(world.run("placement.delete", "{}").is_err());
    world.did("project.rename", r#"{"name":"Two shots"}"#);
    assert_eq!(world.steps(), (20, 10));
    world.did("project.rename", r#"{"name":"new"}"#);
    assert_eq!((world.at(), world.steps()), (31, (21, 0)));
    for step in [21, 30, 32, -1] {
        let gone = world.run("history.goTo", &format!(r#"{{"step":{step}}}"#));
        assert_eq!(gone.unwrap_err().code, Code::UnknownId);
    }
    let list = world.asked(r#"{"name":"history.list","args":{"last":2}}"#);
    let mut steps = world.history.done().rev();
    let (last, before) = (steps.next().unwrap(), steps.next().unwrap());
    assert_eq!(last.envelope().unwrap().name, "project.rename");
    let Place::Placement(_, moved) = before.touched[0] else {
        panic!()
    };
    assert_eq!(
        list,
        format!(
            "{{\"at\":31,\"more\":true,\"steps\":[{{\"step\":20,\"name\":\"placement.move\",\"by\":\"pe_me\",\"done\":true,\"records\":[\"{moved}\"],\"turned\":{{\"name\":\"history.goTo\",\"by\":\"pe_me\"}}}},{{\"step\":31,\"name\":\"project.rename\",\"by\":\"pe_me\",\"done\":true,\"records\":[\"project\"]}}]}}\n"
        )
    );
}

#[test]
fn a_program_takes_back_only_what_it_did() {
    let (mut world, ids) = World::with_boxes(2);
    let mut dice = Dice(5);
    world
        .script("placement.move", &moves(ids[0], &mut dice))
        .unwrap();
    let own = world.at();
    world
        .script(
            "history.undoThis",
            &format!(r#"{{"records":["{}"]}}"#, ids[0]),
        )
        .unwrap();
    world.script("history.undo", "{}").unwrap();
    world.script("history.undo", "{}").unwrap();
    let turned = world.history.undone().next().unwrap();
    assert_eq!((turned.step, turned.when), (own, Some(7)));
    let turned = turned.turned.as_ref().unwrap();
    assert_eq!((&*turned.name, &*turned.by), ("history.undo", "script"));
    assert_eq!(turned.when, Some(7));
    world.script("history.redo", "{}").unwrap();

    // The last step is its own, those before it are not.
    let before = world.project.to_files();
    let this = format!(r#"{{"records":["{}"]}}"#, ids[1]);
    for (name, args) in [
        ("history.goTo", r#"{"step":0}"#),
        ("history.undoThis", &this),
    ] {
        let refusal = world.script(name, args).unwrap_err();
        assert_eq!(refusal.code, Code::NotYours, "{refusal:?}");
        assert!(world.project.to_files() == before && world.at() == own);
    }
    world.did("history.goTo", r#"{"step":0}"#);
    assert_eq!(
        world.script("history.redo", "{}").unwrap_err().code,
        Code::NotYours
    );
    world.did("history.redo", "{}");
    let turned = world.history.done().last().unwrap().turned.as_ref();
    assert_eq!(&*turned.unwrap().by, "pe_me");
}

#[test]
fn the_newest_two_hundred_always_stay() {
    let counted = |world: &World| {
        world
            .history
            .entries
            .iter()
            .map(Entry::bytes)
            .sum::<usize>()
    };
    for (limit, left) in [(1000, 200), (1 << 20, 300)] {
        let (mut world, ids) = World::with_boxes(0);
        assert!(ids.is_empty());
        world.history.limit = limit;
        let mut then = Vec::new();
        for n in 0..300 {
            then.push(world.project.to_files());
            world.did("project.rename", &format!(r#"{{"name":"{n}"}}"#));
            assert_eq!(world.history.bytes, counted(&world));
        }
        assert_eq!(world.steps(), (left, 0));
        for files in then.iter().rev().take(left) {
            world.did("history.undo", "{}");
            assert!(world.project.to_files() == *files);
        }
        assert_eq!(world.run("history.undo", "{}"), Ok(vec![]));
        assert_eq!(world.history.bytes, counted(&world));
        let size = format!(
            "{{\"bytes\":{},\"limit\":{limit},\"steps\":{left}}}\n",
            counted(&world)
        );
        assert_eq!(world.asked(r#"{"name":"history.size"}"#), size);
        world.did("project.rename", r#"{"name":"new"}"#);
        assert_eq!(world.history.bytes, counted(&world));
    }
}

/// 10,000 placements of 100 entities in 10 scenes, and 100 shots.
fn big() -> Project {
    let (mut dice, mut text) = (
        Dice(6),
        String::from("film = film.create {\"name\":\"F\"}\n"),
    );
    for n in 0..10 {
        text += &format!("s{n} = scene.create {{\"name\":\"Scene {n}\"}}\n");
    }
    for n in 0..100 {
        let camera = r#""kind":"camera""#;
        let ball = r#""kind":"shape","body":{"shape":"ball"}"#;
        let (is, scene) = (if n % 10 == 0 { camera } else { ball }, n % 10);
        text += &format!("e{n} = entity.create {{\"name\":\"Thing {n}\",{is}}}\n");
        text += &format!(
            "shot.add {{\"film\":\"$film\",\"scene\":\"$s{scene}\",\"length\":{}}}\n",
            n + 1
        );
    }
    for n in 0..10_000 {
        let (scene, entity, p) = (n % 10, dice.below(100), dice.point());
        text += &format!(
            "placement.drop {{\"scene\":\"$s{scene}\",\"entity\":\"$e{entity}\",\"p\":{p}}}\n"
        );
    }
    let files = run_file(&Files::new(), &text).unwrap().files;
    Project::open(&files).unwrap().0
}

#[test]
fn two_hundred_steps_are_small_beside_a_big_project() {
    let project = big();
    let files: usize = project.to_files().values().map(Vec::len).sum();
    for seed in 7..10 {
        let mut world = World {
            project: project.clone(),
            history: History::default(),
        };
        let mut dice = Dice(seed);
        while world.steps().0 < 200 {
            let (name, args) = some_command(&world.project, &mut dice).unwrap();
            _ = world.run(name, &args);
        }
        let share = world.history.bytes as f64 / files as f64;
        println!("{share:.4} of {files} bytes");
        // It was a tenth before shots could be cut and joined and cameras made from a view.
        assert!(share <= 0.11, "{share}");
    }
}

/// Depends on the computer, so it is run by hand:
/// `cargo nextest run -p kino_commands --release --run-ignored only --no-capture`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn a_command_on_a_big_project_takes_less_than_a_millisecond() {
    let mut world = World {
        project: big(),
        history: History::default(),
    };
    let mut dice = Dice(10);
    let mut times: Vec<Duration> = Vec::new();
    while times.len() < 5000 {
        let (name, args) = some_command(&world.project, &mut dice).unwrap();
        let text = format!(r#"{{"name":"{name}","args":{args},"by":"pe_me"}}"#);
        let envelope = Envelope::read(&text).unwrap();
        let start = Instant::now();
        let done = world.history.run(&mut world.project, envelope);
        let time = start.elapsed();
        if done.is_ok() {
            times.push(time);
        }
    }
    times.sort();
    let [half, most, last] = [2500, 4950, 4999].map(|at| times[at]);
    println!("half {half:?}, 99 of 100 {most:?}, all {last:?}");
    assert!(most < Duration::from_millis(1));
}
