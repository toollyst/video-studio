use std::collections::BTreeMap;

use kino_document::{Json, Override, Place, PlacementId, Project, ShotId, View};
use kino_evaluate::{FilmMoment, evaluate_shot};
use kino_math::{FLICKS_PER_SECOND, FrameRate};

use crate::tests::World;
use crate::tests::random::{Dice, some_command};
use crate::*;

const SEED: &str = "sd_01kdvdna0se00800000000000s";

/// A film whose three shots are all taken with the first camera, the last two at the same moments.
/// Something goes along with the camera, and in the first shot it has a layer of its own.
fn three() -> (World, PlacementId, Vec<ShotId>) {
    let mut world = World::new();
    let shots: Vec<ShotId> = world.project.shots.keys().copied().collect();
    let camera = world.project.shots[&shots[0]].1.camera.unwrap();
    let args = format!(r#"{{"shot":"{}","camera":"{camera}"}}"#, shots[1]);
    world.run("shot.setCamera", &args).unwrap();
    let third = "sh_01kdvdna0re00800000000000r";
    let args = format!(
        r#"{{"id":"{third}","shot":"{}","camera":"{camera}"}}"#,
        shots[1]
    );
    world.run("shot.again", &args).unwrap();
    let mut shots = shots;
    shots.push(ShotId::parse(third).unwrap());
    (world, camera, shots)
}

fn envelope(name: &str, args: &str, seen: Option<ShotId>, scope: &str) -> Envelope {
    let seen = seen
        .map(|id| format!(r#","seenShot":"{id}""#))
        .unwrap_or_default();
    let scope = match scope {
        "" => String::new(),
        scope => format!(r#","scope":"{scope}","seed":"{SEED}""#),
    };
    let text = format!(r#"{{"name":"{name}","args":{args},"by":"pe_me"{seen}{scope}}}"#);
    Envelope::read(&text).unwrap()
}

/// A few pictures of a shot.
fn pictures(project: &Project, id: ShotId) -> Vec<FilmMoment> {
    let rate = FrameRate::new(24, 1).unwrap();
    let at = [0, 1, 17, 35];
    at.map(|k| evaluate_shot(project, id, rate, k, 0.0).unwrap())
        .into()
}

/// All that a picture is made of. A new camera only moves the numbers of the things.
fn drawn(all: &[FilmMoment]) -> Vec<String> {
    let one = |is: &FilmMoment| {
        let (at, moment) = (&is.at, &is.at.moment);
        let things = moment
            .all()
            .map(|one| (one.mesh, &one.place, &one.surface, one.seen));
        let things: Vec<_> = things.collect();
        let around = (&moment.lights, &moment.camera, &moment.background, &at.sky);
        format!("{things:?} {around:?} {:?}", at.camera)
    };
    all.iter().map(one).collect()
}

fn views(all: &[FilmMoment]) -> Vec<Option<View>> {
    all.iter().map(|one| one.at.camera.clone()).collect()
}

/// Whether nothing but this camera and what it is was changed.
fn only_the_camera(touched: &[Place], project: &Project, camera: PlacementId) -> bool {
    let entity = project.placements.get(&camera).map(|(_, one)| one.entity);
    touched.iter().all(|at| match at {
        Place::Placement(_, id) | Place::Motion(_, id) => *id == camera,
        Place::Entity(id) => Some(*id) == entity,
        _ => false,
    })
}

impl World {
    fn for_all(&mut self, name: &str, args: &str) {
        let envelope = envelope(name, args, None, "all");
        self.history.run(&mut self.project, envelope).unwrap();
    }
}

/// Any command that is about this camera.
fn about_it(project: &Project, camera: PlacementId, dice: &mut Dice) -> (&'static str, String) {
    let (is, scene) = (
        &project.placements[&camera].1,
        project.placements[&camera].0,
    );
    loop {
        let Some((name, mut args)) = some_command(project, dice) else {
            continue;
        };
        // Whoever says another camera for a shot, or takes one out, says which shot it is about.
        if ["shot.setCamera", "scene.applySet", "shot.delete"].contains(&name) {
            continue;
        }
        let other = project
            .placements
            .iter()
            .find(|(id, (at, _))| **id != camera && *at == scene && args.contains(&id.to_string()));
        if let Some((id, _)) = other {
            args = args.replace(&id.to_string(), &camera.to_string());
        }
        let entity = is.entity.to_string();
        if let Some(id) = project
            .entities
            .keys()
            .find(|id| args.contains(&id.to_string()))
        {
            args = args.replace(&id.to_string(), &entity);
        }
        if args.contains(&camera.to_string()) || args.contains(&entity) {
            return (name, args);
        }
    }
}

/// Ten thousand commands about a camera that three shots are taken with, with one of them on
/// screen and also without any.
#[test]
fn no_other_shot_changes_before_somebody_said_so() {
    let (mut world, camera, shots) = three();
    let mut dice = Dice(68);
    // It goes somewhere, and there is something on top of that.
    for (t, x, point) in [(0, 0, 'a'), (1, 4, 'b'), (3, 9, 'c')] {
        let t = t * FLICKS_PER_SECOND;
        let new = |kind| format!("{kind}_01kdvdna1{point}e00800000000000{point}");
        let [take, layer, point] = ["tk", "ly", "pt"].map(new);
        let start = new("pt").replace('8', "9");
        let new =
            format!(r#""take":"{take}","layer":"{layer}","point":"{point}","start":"{start}""#);
        let args = format!(r#"{{"placement":"{camera}","t":{t},"p":[{x},2,14],{new}}}"#);
        world.for_all("motion.setPointAt", &args);
    }
    let layer = r#""layer":"ly_01kdvdna0te00800000000000t""#;
    let args = format!(r#"{{"placement":"{camera}",{layer}}}"#);
    world.for_all("layer.add", &args);
    let (mut asked, mut done, mut alone, mut all) = (0, 0, 0, 0);
    let mut names: BTreeMap<&str, usize> = BTreeMap::new();
    let before_all = world.project.clone();
    for round in 0..10_000 {
        // The camera and its shots stay, and it does not grow forever.
        if round % 40 == 0 {
            world.project = before_all.clone();
            world.history = History::default();
        }
        let (name, args) = about_it(&world.project, camera, &mut dice);
        let seen = dice
            .pick(&[None, Some(shots[0]), Some(shots[1]), Some(shots[2])])
            .flatten();
        let was = world.project.clone();
        let others = was.shots.keys().copied().filter(|id| Some(*id) != seen);
        let others: Vec<ShotId> = others.collect();
        let run = |project: &mut Project, scope| {
            History::default().run(project, envelope(name, &args, seen, scope))
        };
        let refusal = match run(&mut world.project, "") {
            Ok(touched) => {
                done += 1;
                if only_the_camera(&touched, &was, camera) {
                    let stays = |id: &&ShotId| world.project.shots.contains_key(*id);
                    for id in others.iter().filter(stays) {
                        let [then, now] = [&was, &world.project].map(|is| pictures(is, *id));
                        assert_eq!(views(&then), views(&now), "{name} {args}");
                    }
                }
                continue;
            }
            Err(refusal) => refusal,
        };
        if refusal.code != Code::SharedCamera {
            continue;
        }
        asked += 1;
        *names.entry(name).or_default() += 1;
        assert!(world.project.to_files() == was.to_files(), "{name} {args}");
        let shared = refusal.shared.unwrap();
        // Then one of them has another camera already.
        if args.contains("camera.forkForShot") {
            assert_eq!(shared.cameras, [camera], "{name} {args}");
            continue;
        }
        let its = |one: &&ShotId| was.shots[*one].1.camera == Some(camera);
        let its = was.shots.keys().filter(its).count();
        // A shot that was deleted before that is none of them any more.
        let fewer = args.contains("shot.delete") && shared.shots.len() < its;
        assert!(
            shared.cameras == [camera] && (shared.shots.len() == its || fewer),
            "{name} {args}"
        );
        let gone = shared.own != seen.is_some();

        // All of them see the same then.
        let touched = run(&mut world.project, "all").unwrap();
        all += 1;
        let changed = std::mem::replace(&mut world.project, was.clone());
        if gone {
            continue;
        }
        let refused = run(&mut world.project, "thisShot");
        let Some(seen) = seen else {
            assert_eq!(refused.unwrap_err().code, Code::SharedCamera);
            continue;
        };
        if let Err(why) = refused {
            // More or less time in the scene is never only for one shot.
            let is_time = ["scene.insertTime", "scene.removeTime"];
            assert!(
                is_time.iter().any(|one| args.contains(one)),
                "{name} {args}: {why:?}"
            );
            continue;
        }
        alone += 1;
        let own = world.project.shots[&seen].1.camera.unwrap();
        assert!(
            own != camera && !was.placements.contains_key(&own),
            "{name} {args}"
        );
        let entity = &world.project.entities[&world.project.placements[&own].1.entity];
        let has_lamp = entity.bodies().any(|(_, part)| part.kind != "camera");
        // Several commands can also say which camera another shot has.
        if !args.contains("shot.setCamera") && only_the_camera(&touched, &was, camera) {
            for id in &others {
                let [then, now] = [&was, &world.project].map(|is| drawn(&pictures(is, *id)));
                // Two cameras with a lamp on them make more light than one.
                assert!(has_lamp || then == now, "{name} {args}");
            }
            // Two cameras never shake alike, when nobody says how. And what goes along with the old
            // one makes that one larger, not the new one.
            let shakes = name == "camera.setShake" || args.contains("camera.setShake");
            let has_more = was.placements.values().any(|(_, one)| {
                let parent = one.parent.as_ref();
                parent.is_some_and(|parent| parent.placement == camera)
            });
            let may = shakes || has_more;
            let [with, own] = [&changed, &world.project].map(|is| views(&pictures(is, seen)));
            assert!(may || with == own, "{name} {args}");
        }
        world.project = if dice.below(3) == 0 { changed } else { was };
    }
    println!("asked {asked}, not asked {done}, alone {alone}, all {all}: {names:?}");
    assert!(
        asked > 1200 && done > 500 && alone > 600 && names.len() > 40,
        "{names:?}"
    );
}

#[test]
fn a_shot_gets_a_camera_of_its_own_in_the_same_step() {
    let (mut world, camera, shots) = three();
    let scene = world.project.placements[&camera].0;
    let entity = world.project.placements[&camera].1.entity;
    let boxes = world.project.placements.iter();
    let boxes = boxes.filter(|(_, (_, one))| world.project.entities[&one.entity].kind() == "shape");
    let boxes: Vec<PlacementId> = boxes.map(|(id, _)| *id).collect();
    let args = format!(r#"{{"placement":"{}","parent":"{camera}"}}"#, boxes[0]);
    world.run("placement.setParent", &args).unwrap();
    // Two cameras are made of the same entity.
    let other = "pl_01kdvdna0ve00800000000000v";
    let args = format!(r#"{{"id":"{other}","scene":"{scene}","entity":"{entity}"}}"#);
    world.run("placement.drop", &args).unwrap();
    let before = world.project.to_files();
    let steps = world.steps().0;

    let place = format!(r#"{{"placement":"{camera}","p":[1,2,3]}}"#);
    let lens = format!(r#"{{"entity":"{entity}","body":{{"lens":85}}}}"#);
    let command = |name, args: &str| format!(r#"{{"name":"{name}","args":{args}}}"#);
    let both = format!(
        r#"{{"name":"Closer","commands":[{},{}]}}"#,
        command("placement.move", &place),
        command("entity.setBody", &lens)
    );
    let why = world.history.run(
        &mut world.project,
        envelope("batch", &both, None, "thisShot"),
    );
    assert_eq!(why.unwrap_err().code, Code::SharedCamera);
    let mut command = envelope("batch", &both, Some(shots[2]), "thisShot");
    command.seed = None;
    let why = world.history.run(&mut world.project, command.clone());
    assert_eq!(why.unwrap_err().code, Code::BadValue);
    assert!(world.project.to_files() == before);

    command.seed = kino_document::SeedId::parse(SEED);
    world
        .history
        .run(&mut world.project, command.clone())
        .unwrap();
    let left = world.history.take_left();
    assert_eq!(
        (left.len(), left[0].placement, left[0].what),
        (1, boxes[0], "parent")
    );
    assert_eq!(world.steps().0, steps + 1);
    let project = &world.project;
    let now = shots.iter().map(|id| project.shots[id].1.camera.unwrap());
    let now: Vec<PlacementId> = now.collect();
    assert!(now[..2] == [camera; 2] && now[2] != camera);
    let own = &project.placements[&now[2]].1;
    assert_eq!(own.at.p, kino_document::Value::Fixed([1.0, 2.0, 3.0]));
    assert_eq!(project.entities[&own.entity].name, "Camera A 2");
    let lens = |shot| pictures(project, shot)[0].at.camera.as_ref().unwrap().lens;
    assert_eq!(
        shots.iter().map(|id| lens(*id)).collect::<Vec<_>>(),
        [35.0, 35.0, 85.0]
    );
    let after = project.to_files();
    // What was said is all it takes to do the same again.
    let said = Envelope::read(&command.write()).unwrap();
    assert_eq!(said, command);
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == before);
    world.run("history.redo", "{}").unwrap();
    assert!(world.project.to_files() == after);

    // Now it is alone, and nobody asks any more.
    let place = format!(r#"{{"placement":"{}","p":[2,2,3]}}"#, now[2]);
    for seen in [None, Some(shots[0]), Some(shots[2])] {
        world
            .history
            .run(
                &mut world.project,
                envelope("placement.move", &place, seen, ""),
            )
            .unwrap();
    }
    // By itself, and with nothing to do for a camera that no other shot has.
    let fork = |shot| format!(r#"{{"shot":"{shot}","seed":"sd_01kdvdna0we00800000000000w"}}"#);
    assert!(
        world
            .run("camera.forkForShot", &fork(shots[2]))
            .unwrap()
            .is_empty()
    );
    assert!(
        !world
            .run("camera.forkForShot", &fork(shots[1]))
            .unwrap()
            .is_empty()
    );
    let own = world.project.shots[&shots[1]].1.camera.unwrap();
    let own = world.project.placements[&own].1.entity;
    assert_eq!(world.project.entities[&own].name, "Camera A 3");
}

/// What only one of the shots has on top of the motion of its camera goes along.
#[test]
fn what_is_only_in_that_shot_goes_with_its_camera() {
    let (mut world, camera, shots) = three();
    // No command lays one there yet.
    let layer = r#"{"id":"ly_01kdvdna0xe00800000000000x","from":"shot","mode":"add",
        "position":{"path":{"points":[{"id":"pt_01kdvdna0ye00800000000000y","p":[5,1,0],"t":0}]}}}"#;
    let one = format!(
        r#"{{"id":"ch_01kdvdna0ze00800000000000z","on":{{"placement":"{camera}"}},"how":"layer","value":{layer}}}"#
    );
    let one: Override = Json::read(&one, 1).unwrap().to().unwrap();
    let was = views(&pictures(&world.project, shots[1]));
    let mut shot = world.project.shots[&shots[1]].clone();
    shot.1.changes = vec![one];
    world.project.shots.insert(shots[1], shot);
    assert!(was != views(&pictures(&world.project, shots[1])));
    let before = drawn(&pictures(&world.project, shots[1]));
    let fork = format!(r#"{{"shot":"{}","seed":"{SEED}"}}"#, shots[1]);
    world.run("camera.forkForShot", &fork).unwrap();
    assert!(drawn(&pictures(&world.project, shots[1])) == before);
    let shot = &world.project.shots[&shots[1]].1;
    let on = shot
        .layers_of_its_own()
        .map(|one| one.on.as_ref().unwrap().placement);
    assert_eq!(on.collect::<Vec<_>>(), [shot.camera]);
}

#[test]
fn a_text_of_commands_says_it_once_for_all() {
    let (world, camera, _) = three();
    let files = world.project.to_files();
    let line = format!(r#"placement.move {{"placement":"{camera}","p":[1,2,3]}}"#);
    let Err(Wrong::Command { line: 1, refusal }) = run_file(&files, &line) else {
        panic!("nobody asked");
    };
    assert_eq!(refusal.code, Code::SharedCamera);
    let ran = run_file(&files, &format!("scope all # of them\n{line}")).unwrap();
    assert_eq!(ran.commands, 1);
}
