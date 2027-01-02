//! Several things that become one, and the other way around.

use kino_document::{EntityId, PlacementId, Project, SceneId};
use kino_evaluate::{Kept, SceneMoment, evaluate_entity, evaluate_scene};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};

use crate::tests::World;
use crate::tests::parent::many;
use crate::tests::random::Dice;

const TIMES: [i64; 5] = [0, 1, 2, 3, 4];

fn at(second: i64) -> Time {
    Time::from_flicks(second * FLICKS_PER_SECOND)
}

fn seen(project: &Project, scene: SceneId, t: Time) -> SceneMoment {
    evaluate_scene(project, scene, None, t)
}

/// Something that is drawn: where it is and how it is turned, and all else about it.
struct One {
    at: [f64; 3],
    turn: [[f64; 3]; 3],
    what: String,
}

fn things(is: &SceneMoment) -> Vec<One> {
    let all = is.moment.all().map(|thing| One {
        at: thing.place.at,
        turn: thing.place.turn.columns().map(|axis| axis.map(f64::from)),
        what: format!(
            "{:?} {:?} {} {}",
            thing.mesh, thing.surface, thing.seen, thing.shadow
        ),
    });
    all.collect()
}

/// How far the things in two moments are from each other. There are as many, and they are the
/// same ones.
fn differs(a: &SceneMoment, b: &SceneMoment) -> f64 {
    let (a, b) = (things(a), things(b));
    assert_eq!(a.len(), b.len());
    let mut worst = 0.0_f64;
    for one in &a {
        let same = b.iter().filter(|other| other.what == one.what);
        let far = |other: &One| {
            let turned = (0..3).map(|i| length(subtract(one.turn[i], other.turn[i])));
            turned.fold(length(subtract(one.at, other.at)), f64::max)
        };
        worst = worst.max(same.map(far).fold(f64::INFINITY, f64::min));
    }
    worst
}

fn list(all: &[PlacementId]) -> String {
    let all: Vec<_> = all.iter().map(|id| format!("\"{id}\"")).collect();
    format!("[{}]", all.join(","))
}

struct Group {
    entity: String,
    inside: String,
    placement: String,
}

fn group(world: &mut World, dice: &mut Dice, all: &[PlacementId], t: Time) -> Group {
    let [entity, inside, placement] = ["en", "sc", "pl"].map(|kind| dice.id(kind));
    let (these, t) = (list(all), t.flicks());
    world.go(
        "entity.groupFrom",
        &format!(
            r#"{{"id":{entity},"placements":{these},"name":"Group","inside":{inside},"placement":{placement},"t":{t}}}"#
        ),
    );
    Group {
        entity,
        inside,
        placement,
    }
}

fn apart(world: &mut World, dice: &mut Dice, placement: &str, t: Time) {
    let (seed, t) = (dice.id("sd"), t.flicks());
    let args = format!(r#"{{"placement":{placement},"seed":{seed},"t":{t}}}"#);
    world.go("placement.ungroup", &args);
}

#[test]
fn what_becomes_one_and_is_taken_apart_looks_as_it_did() {
    let mut dice = Dice(97);
    let mut worst = [0.0_f64; 2];
    for round in 0..300 {
        let (mut world, scene) = many(&mut dice, 9);
        let all = world.all();
        for id in &all {
            if dice.below(3) == 0 {
                let to = dice.pick(&all).unwrap();
                // A circle is refused, and then it goes by itself.
                let args = format!(r#"{{"placement":"{id}","parent":"{to}"}}"#);
                _ = world.run("placement.setParent", &args);
            }
        }
        let before = world.project.to_files();
        let was = TIMES.map(|second| seen(&world.project, scene, at(second)));
        let count = 1 + dice.below(all.len());
        let mut these: Vec<_> = (0..count).filter_map(|_| dice.pick(&all)).collect();
        these.sort();
        these.dedup();
        let t = at(TIMES[dice.below(5)]);
        let one = group(&mut world, &mut dice, &these, t);
        let broken = world
            .project
            .broken()
            .iter()
            .filter(|one| one.stops)
            .count();
        assert_eq!(broken, 0, "{round} {:?}", world.project.broken().first());
        let left = world.history.take_left().len();
        let is = TIMES.map(|second| seen(&world.project, scene, at(second)));
        if left == 0 {
            for (n, (was, is)) in was.iter().zip(&is).enumerate() {
                let far = differs(was, is);
                assert!(far < 1e-3, "{round}: {far} at {n}, {these:?}, at {t:?}");
                worst[0] = worst[0].max(far);
                assert_eq!(was.left_out.len(), is.left_out.len(), "{:?}", is.left_out);
            }
        }
        if round % 10 == 0 {
            world.go("history.undo", "{}");
            assert!(world.project.to_files() == before, "{round}");
            world.go("history.redo", "{}");
        }
        let grouped = world.project.to_files();
        apart(&mut world, &mut dice, &one.placement, t);
        let left = left + world.history.take_left().len();
        assert_eq!(world.project.broken().len(), 0, "{round}");
        assert_eq!(world.project.scenes.len(), 1);
        if left == 0 {
            for (n, was) in was.iter().enumerate() {
                let far = differs(was, &seen(&world.project, scene, at(TIMES[n])));
                assert!(far < 1e-3, "{round}: {far} at {n} when apart, {these:?}");
                worst[1] = worst[1].max(far);
            }
        }
        if round % 10 == 0 {
            world.go("history.undo", "{}");
            assert!(world.project.to_files() == grouped, "{round}");
        }
    }
    assert!(worst[0] < 1e-3 && worst[1] < 1e-3, "{worst:?}");
}

#[test]
fn what_is_changed_in_it_changes_everywhere_and_what_is_said_of_one_only_there() {
    let mut dice = Dice(98);
    let (mut world, scene) = many(&mut dice, 6);
    let all = world.all();
    let one = group(&mut world, &mut dice, &all[..4], at(0));
    let mut stand = vec![one.placement.clone()];
    for n in 1..50 {
        let id = dice.id("pl");
        let (entity, p) = (&one.entity, [f64::from(n) * 1000.0, 0.0, 0.0]);
        let args = format!(r#"{{"id":{id},"scene":"{scene}","entity":{entity},"p":{p:?}}}"#);
        world.go("placement.drop", &args);
        stand.push(id);
    }
    let count = |world: &World| seen(&world.project, scene, at(0)).moment.all().count();
    let was = count(&world);
    // The small picture of it shows what is in it.
    let small = |world: &World| {
        let id = EntityId::parse(one.entity.trim_matches('"')).unwrap();
        evaluate_entity(&world.project, id, 1.0)
            .moment
            .all()
            .count()
    };
    let alone = small(&world);
    assert!(alone > 0);
    let (new, inside) = (dice.id("pl"), &one.inside);
    let entity = world.project.placements[&all[1]].1.entity;
    let drop = format!(r#"{{"id":{new},"scene":{inside},"entity":"{entity}","p":[0,1,0]}}"#);
    world.go("placement.drop", &drop);
    assert_eq!(count(&world), was + 50);
    assert_eq!(small(&world), alone + 1);

    let hide = |who: &str, value: &str, seed: String| {
        format!(
            r#"{{"placement":{who},"inside":["{}"],"field":"show.picture","value":{value},"seed":{seed}}}"#,
            all[1]
        )
    };
    let visible = |world: &World| {
        let is = seen(&world.project, scene, at(0));
        is.moment.all().filter(|thing| thing.seen).count()
    };
    let all_seen = visible(&world);
    // For whoever looks, or points at it, all that is in one of them is that one.
    let is = seen(&world.project, scene, at(0));
    assert!(is.numbers.is_sorted_by(|a, b| a < b));
    for placement in &stand {
        let placement = placement.trim_matches('"');
        let is_it = |id: &PlacementId| id.to_string() == placement;
        let number = is.numbers.iter().position(is_it).unwrap() as u32;
        let its = is.moment.all().filter(|thing| thing.number == number);
        assert_eq!(its.count(), all_seen / stand.len());
    }
    world.go(
        "placement.setInside",
        &hide(&stand[7], "false", dice.id("sd")),
    );
    assert_eq!(visible(&world), all_seen - 1);
    world.go(
        "placement.setInside",
        &hide(&stand[7], "null", dice.id("sd")),
    );
    assert_eq!(visible(&world), all_seen);
    // Taken apart it is as it was only there, and all the others stay.
    world.go(
        "placement.setInside",
        &hide(&stand[7], "false", dice.id("sd")),
    );
    apart(&mut world, &mut dice, &stand[7], at(0));
    assert_eq!(visible(&world), all_seen - 1);
    assert_eq!(world.project.scenes.len(), 2);
    assert_eq!(world.project.broken().len(), 0);
}

#[test]
fn nothing_can_be_in_itself() {
    let mut dice = Dice(99);
    let (mut world, scene) = many(&mut dice, 6);
    let all = world.all();
    // Each is in the next one.
    let mut groups = vec![group(&mut world, &mut dice, &all[..1], at(0))];
    for _ in 0..4 {
        let last = groups
            .last()
            .unwrap()
            .placement
            .trim_matches('"')
            .to_string();
        let last = PlacementId::parse(&last).unwrap();
        groups.push(group(&mut world, &mut dice, &[last], at(0)));
    }
    let bytes = world.project.to_files();
    let mut refused = 0;
    while refused < 100 {
        let (inner, outer) = (dice.below(5), dice.below(5));
        let (into, what) = (&groups[inner].inside, &groups[outer].entity);
        let id = dice.id("pl");
        let args = format!(r#"{{"id":{id},"scene":{into},"entity":{what}}}"#);
        let done = world.run("placement.drop", &args);
        if outer < inner {
            done.unwrap_or_else(|why| panic!("{why:?}"));
            world.go("history.undo", "{}");
            continue;
        }
        let why = done.unwrap_err();
        assert_eq!(why.code, crate::envelope::Code::Cycle, "{why:?}");
        refused += 1;
    }
    assert!(world.project.to_files() == bytes);
    assert_eq!(seen(&world.project, scene, at(0)).left_out.len(), 0);
}

#[test]
fn what_is_kept_of_it_is_what_it_would_be_from_the_beginning() {
    let mut dice = Dice(100);
    let (mut done, mut differs) = (0, 0);
    for _ in 0..20 {
        let (mut world, scene) = many(&mut dice, 8);
        let all = world.all();
        let one = group(&mut world, &mut dice, &all[..5], at(0));
        let inside = SceneId::parse(one.inside.trim_matches('"')).unwrap();
        let two = PlacementId::parse(one.placement.trim_matches('"')).unwrap();
        let outer = group(&mut world, &mut dice, &[two, all[6]], at(1));
        for _ in 0..3 {
            let (id, p) = (dice.id("pl"), [0; 3].map(|_| dice.below(100) as f64));
            let entity = &outer.entity;
            let args = format!(r#"{{"id":{id},"scene":"{scene}","entity":{entity},"p":{p:?}}}"#);
            world.go("placement.drop", &args);
        }
        let mut kept = Kept::default();
        let mut was = None;
        for _ in 0..100 {
            let these: Vec<PlacementId> = world.project.placements.keys().copied().collect();
            let id = dice.pick(&these).unwrap();
            let p = [0; 3].map(|_| dice.below(100) as f64);
            let (t, other) = (
                dice.below(4) as i64 * FLICKS_PER_SECOND,
                dice.pick(&these).unwrap(),
            );
            let (name, args) = match dice.below(8) {
                0 | 1 => (
                    "placement.move",
                    format!(r#"{{"placement":"{id}","p":{p:?}}}"#),
                ),
                2 => (
                    "motion.setPointAt",
                    format!(
                        r#"{{"placement":"{id}","t":{t},"p":{p:?},"take":{},"layer":{},"start":{},"point":{}}}"#,
                        dice.id("tk"),
                        dice.id("ly"),
                        dice.id("pt"),
                        dice.id("pt")
                    ),
                ),
                3 => (
                    "motion.setFacing",
                    format!(r#"{{"placement":"{id}","kind":"at","target":"{other}"}}"#),
                ),
                4 => ("placement.delete", format!(r#"{{"placement":"{id}"}}"#)),
                5 => (
                    "placement.setParent",
                    format!(r#"{{"placement":"{id}","parent":"{other}","t":{t}}}"#),
                ),
                6 => (
                    "placement.setInside",
                    format!(
                        r#"{{"placement":"{id}","inside":["{other}"],"field":"at.p","value":{p:?},"seed":{}}}"#,
                        dice.id("sd")
                    ),
                ),
                _ => ("history.undo", "{}".into()),
            };
            done += usize::from(world.run(name, &args).is_ok());
            let t = at(dice.below(5) as i64);
            for scene in [scene, inside] {
                if !world.project.scenes.contains_key(&scene) {
                    continue;
                }
                let is = kept.evaluate_scene(&world.project, scene, None, t);
                let fresh = seen(&world.project, scene, t);
                assert!(is.moment == fresh.moment, "{name} {args}");
                assert_eq!(is.left_out, fresh.left_out, "{name} {args}");
                assert_eq!(is.numbers, fresh.numbers, "{name} {args}");
                differs += usize::from(was.as_ref() != Some(&is.moment));
                was = Some(is.moment);
            }
        }
    }
    assert!(done > 600 && differs > 1000, "{done} {differs}");
}

#[test]
fn a_set_has_what_is_in_it_and_looks_the_same() {
    let mut dice = Dice(101);
    let (mut world, scene) = many(&mut dice, 7);
    let all = world.all();
    let one = group(&mut world, &mut dice, &all[..3], at(0));
    let one = PlacementId::parse(one.placement.trim_matches('"')).unwrap();
    group(&mut world, &mut dice, &[one, all[4]], at(0));
    let set = crate::set_of(&world.project, scene).unwrap();
    assert!(
        !set.text.contains("\"group\"") && set.left_out == 0,
        "{}",
        set.text
    );
    let to = dice.id("sc");
    world.go(
        "scene.create",
        &format!(
            r#"{{"id":{to},"name":"There","newLocation":{}}}"#,
            dice.id("lo")
        ),
    );
    let args = format!(
        r#"{{"scene":{to},"set":{},"seed":{}}}"#,
        set.text,
        dice.id("sd")
    );
    world.go("scene.applySet", &args);
    let to = SceneId::parse(to.trim_matches('"')).unwrap();
    for t in 0..5 {
        let [a, b] = [scene, to].map(|scene| seen(&world.project, scene, at(t)));
        let far = differs(&a, &b);
        assert!(far < 1e-3, "{far}");
    }
}

/// Whether it leans, is uneven or mirrored, and whatever in it looks somewhere.
#[test]
fn one_that_leans_looks_the_same_when_it_is_taken_apart() {
    let mut dice = Dice(323);
    let (mut worst, mut empty, mut gone) = (0.0_f64, 0, 0);
    for round in 0..200 {
        let (mut world, scene) = many(&mut dice, 9);
        let these: Vec<_> = (0..1 + dice.below(8)).map(|n| world.all()[n]).collect();
        let one = group(&mut world, &mut dice, &these, at(0));
        let id = PlacementId::parse(one.placement.trim_matches('"')).unwrap();
        let half = |dice: &mut Dice| f64::from(dice.below(5) as u32) / 2.0 + 0.5;
        let (x, y) = (half(&mut dice), half(&mut dice));
        let s = [
            [1.0, 1.0, 1.0],
            [x, y, x],
            [x, 1.0, y],
            [-x, x, x],
            [x, -x, x],
        ][dice.below(5)];
        let q = [
            [0.0, 0.0, 0.0, 1.0],
            [0.0, 0.6, 0.0, 0.8],
            [0.28, 0.0, 0.0, 0.96],
            [0.0, 0.0, 1.0, 0.0],
        ][dice.below(4)];
        for (name, is) in [
            ("rotate", format!(r#""q":{q:?}"#)),
            ("scale", format!(r#""s":{s:?}"#)),
        ] {
            let args = format!(r#"{{"placement":"{id}",{is}}}"#);
            world.go(&format!("placement.{name}"), &args);
        }
        world.history = crate::History::default();
        let was = TIMES.map(|second| seen(&world.project, scene, at(second)));
        let t = at(TIMES[dice.below(5)]);
        apart(&mut world, &mut dice, &one.placement, t);
        assert_eq!(world.project.broken().len(), 0, "{round}");
        let stays = world.project.placements.contains_key(&id);
        (empty, gone) = (empty + i32::from(stays), gone + i32::from(!stays));
        let left = world.history.take_left();
        if left.is_empty() {
            for (n, was) in was.iter().enumerate() {
                let far = differs(was, &seen(&world.project, scene, at(TIMES[n])));
                assert!(far < 1e-3, "{round}: {far} at {n}, {s:?} {q:?} {these:?}");
                worst = worst.max(far);
            }
        }
        let about = |one: &crate::Left| one.what == "turn" && !one.why.contains("slant");
        assert!(!left.iter().any(about), "{round}: {left:?}");
    }
    assert!(worst < 1e-3 && empty > 40 && gone > 40, "{empty} {gone}");
}

#[test]
fn a_copy_of_what_is_made_of_others_has_its_own() {
    let mut dice = Dice(328);
    let (mut world, scene) = many(&mut dice, 6);
    let all = world.all();
    for (n, to) in [(1, 0), (2, 1)] {
        let args = format!(r#"{{"placement":"{}","parent":"{}"}}"#, all[n], all[to]);
        world.go("placement.setParent", &args);
    }
    let one = group(&mut world, &mut dice, &all, at(1));
    let (copy, put) = (dice.id("en"), dice.id("pl"));
    let args = format!(r#"{{"id":{copy},"entity":{}}}"#, one.entity);
    world.go("entity.duplicate", &args);
    assert_eq!(world.project.broken().len(), 0);
    assert_eq!(world.project.scenes.len(), 3);
    let id = |text: &str| EntityId::parse(text.trim_matches('"')).unwrap();
    let inside = |world: &World, of: &str| {
        let [(_, scene)] = world.project.entities[&id(of)].scenes().collect::<Vec<_>>()[..] else {
            panic!("it is made of one scene");
        };
        scene
    };
    let (first, second) = (inside(&world, &one.entity), inside(&world, &copy));
    assert!(first != second);
    assert_eq!(world.project.scenes[&second].name, "Group 2");
    for t in TIMES.map(at) {
        let both = [first, second].map(|scene| seen(&world.project, scene, t));
        assert!(differs(&both[0], &both[1]) < 1e-9);
    }
    // What is changed in the copy changes only there.
    let was = TIMES.map(|second| seen(&world.project, scene, at(second)));
    let its = world.project.placements.iter();
    let its: Vec<_> = its
        .filter(|(_, (of, _))| *of == second)
        .map(|(id, _)| *id)
        .collect();
    assert_eq!(its.len(), all.len());
    assert!(its.iter().all(|id| !all.contains(id)));
    for id in its {
        world.go(
            "placement.setShow",
            &format!(r#"{{"placements":["{id}"],"picture":false}}"#),
        );
    }
    for (was, second) in was.iter().zip(TIMES) {
        assert!(differs(was, &seen(&world.project, scene, at(second))) < 1e-12);
    }
    // And each is gone with its own scene when it is taken apart.
    let args = format!(r#"{{"id":{put},"scene":"{scene}","entity":{copy},"p":[0,0,0]}}"#);
    world.go("placement.drop", &args);
    for placement in [&put, &one.placement] {
        apart(&mut world, &mut dice, placement, at(0));
    }
    assert_eq!(world.project.scenes.len(), 1);
    assert!(!world.project.entities.contains_key(&id(&copy)));
    assert!(!world.project.entities.contains_key(&id(&one.entity)));
}
