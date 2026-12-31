//! Layers: what is changed in one leaves the others as they are.

use std::collections::BTreeMap;

use kino_document::{
    Field, Json, Keyed, Layer, LayerId, Place, PlacementId, Project, SceneId, TakeId, Value,
};
use kino_evaluate::{evaluate_scene, layers_now, numbers_of, said, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};

use crate::envelope::Code;
use crate::tests::World;
use crate::tests::random::{Dice, some_command};
use crate::tests::value::{every_field, line, world};
use crate::*;

const COLOR: &str = "materials.main.base.base_color";

fn part(dice: &mut Dice) -> f64 {
    dice.below(1 << 30) as f64 / f64::from(1 << 30)
}

fn frame(n: usize) -> Time {
    Time::from_flicks(n as i64 * FLICKS_PER_SECOND / 24)
}

fn layer_id(n: usize) -> LayerId {
    LayerId::new(n as u64 + 1, [3; 10])
}

/// A layer that covers or adds: a path, a size and a color that change, or not all of these.
/// `all` is whether it surely has a path that covers what is below.
fn some_layer(dice: &mut Dice, n: usize, all: bool) -> Layer {
    let mut frames = vec![0; 2 + dice.below(3)];
    let mut at = 0;
    for frame in &mut frames {
        *frame = at;
        at += 1 + dice.below(40);
    }
    let points = frames.iter().map(|at| {
        let (id, t) = (dice.id("pt"), frame(*at).flicks());
        format!(r#"{{"id":{id},"p":{},"t":{t}}}"#, dice.point())
    });
    let points = points.collect::<Vec<_>>().join(",");
    let mut keys = |v: &mut dyn FnMut(&mut Dice) -> String| {
        let keys = frames.iter().map(|at| {
            let shape = ["auto", "line", "step"][dice.below(3)];
            let t = frame(*at).flicks();
            format!(r#"{{"t":{t},"v":{},"shape":"{shape}"}}"#, v(dice))
        });
        keys.collect::<Vec<_>>().join(",")
    };
    let sizes = keys(&mut |dice| format!("{:?}", [0; 3].map(|_| 0.5 + part(dice))));
    let colors = keys(&mut |dice| {
        let v = [0; 3].map(|_| part(dice));
        format!(r#"{{"space":"acescg","v":{v:?}}}"#)
    });
    let weights = keys(&mut |dice| format!("{:?}", 0.01 + part(dice)));
    let weight = match dice.below(3) {
        _ if all => "1".into(),
        0 => "1".into(),
        1 => format!("{:?}", 0.01 + part(dice)),
        _ => format!(r#"{{"keys":[{weights}]}}"#),
    };
    let mode = if all {
        "over"
    } else {
        ["add", "over"][dice.below(2)]
    };
    let mut rest = String::new();
    if all || dice.below(3) > 0 {
        rest += &format!(r#","position":{{"path":{{"points":[{points}]}}}}"#);
    }
    let mut rows = Vec::new();
    for (field, keys) in [("at.s", sizes), (COLOR, colors)] {
        if dice.below(2) == 0 {
            rows.push(format!(r#"{{"field":"{field}","keys":[{keys}]}}"#));
        }
    }
    let (id, rows) = (layer_id(n), rows.join(","));
    let json = format!(
        r#"{{"id":"{id}","name":"Layer {n}","mode":"{mode}","weight":{weight}{rest},"channels":[{rows}]}}"#
    );
    Json::read(&json, 1).unwrap().to().unwrap()
}

/// The two shots, in which this many layers move the box.
fn stacked(dice: &mut Dice, count: usize) -> (World, PlacementId) {
    let mut world = World::new();
    let id = *world.project.motions.keys().next().unwrap();
    let motion = world.project.motions.get_mut(&id).unwrap();
    let layers = (0..count).map(|n| some_layer(dice, n, n == 0));
    motion.takes[0].layers = layers.collect();
    (world, id.1)
}

fn layers(project: &Project, id: PlacementId) -> &[Layer] {
    let all = project.motions.iter().find(|((_, one), _)| *one == id);
    all.map_or(&[], |(_, motion)| motion.layers())
}

fn lines(layers: &[Layer]) -> Vec<String> {
    layers.iter().map(|one| line(&one.write())).collect()
}

fn p(project: &Project, id: PlacementId, t: Time) -> [f64; 3] {
    whereabouts(project, id, t).unwrap().p
}

fn args(id: PlacementId, layer: usize, more: &str) -> String {
    let layer = layer_id(layer);
    format!(r#"{{"placement":"{id}","layer":"{layer}",{more}}}"#)
}

#[test]
fn a_layer_is_only_about_what_there_is() {
    let (mut world, id) = stacked(&mut Dice(5), 2);
    let before = world.project.to_files();
    for wrong in ["evening", "", r#"position","at.z"#] {
        let args = args(id, 0, &format!(r#""fields":["{wrong}"]"#));
        let why = world.run("layer.set", &args).expect_err(wrong);
        assert_eq!(why.code, Code::BadValue, "{why:?}");
        assert!(why.say.starts_with("a layer cannot be about \""), "{why:?}");
    }
    assert!(world.project.to_files() == before);
    for right in ["", r#""position""#, r#""facing","at.s""#] {
        let args = args(id, 0, &format!(r#""fields":[{right}]"#));
        world.run("layer.set", &args).expect(right);
    }
}

#[test]
fn switching_layers_changes_no_other_and_all_comes_back() {
    let mut dice = Dice(11);
    let (mut world, id) = stacked(&mut dice, 10);
    let first = world.project.to_files();
    for _ in 0..1000 {
        let (one, on) = (dice.below(10), dice.below(2) == 0);
        let before = lines(layers(&world.project, id));
        world
            .run("layer.set", &args(id, one, &format!(r#""on":{on}"#)))
            .unwrap();
        let after = lines(layers(&world.project, id));
        assert_eq!(layers(&world.project, id)[one].on, on);
        for n in (0..10).filter(|n| *n != one) {
            assert_eq!(before[n], after[n]);
        }
    }
    assert!(world.steps().0 > 300);
    while world.steps().0 > 0 {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == first);
}

/// Every locked layer in the project: whose it is, in which take, and which one.
type Held = BTreeMap<(Place, TakeId, LayerId), (String, Vec<LayerId>)>;

/// What they say, and what is below each.
fn held(project: &Project) -> Held {
    let mut all = Held::new();
    let motions = project
        .motions
        .iter()
        .map(|((scene, id), motion)| (Place::Motion(*scene, *id), motion));
    let within = project
        .within_motions
        .iter()
        .map(|((entity, id), motion)| (Place::WithinMotion(*entity, *id), motion));
    for (at, motion) in motions.chain(within) {
        for take in &motion.takes {
            for (n, layer) in take
                .layers
                .iter()
                .enumerate()
                .filter(|(_, layer)| layer.locked)
            {
                let below = take.layers[..n].iter().map(|one| one.id).collect();
                let is = (line(&layer.write()), below);
                all.insert((at, take.id, layer.id), is);
            }
        }
    }
    all
}

/// All commands, with whatever they can be asked for.
#[test]
fn nothing_changes_a_locked_layer() {
    let mut first = world(&every_field()).project;
    let motions = first
        .motions
        .values_mut()
        .chain(first.within_motions.values_mut());
    let mut number = 100;
    for motion in motions {
        for take in &mut motion.takes {
            if take.layers.is_empty() {
                continue;
            }
            // One that is free lies below and one above.
            for free in [true, false] {
                let mut other = take.layers[0].clone();
                (other.id, number) = (layer_id(number), number + 1);
                (other.locked, other.from) = (false, "hand".into());
                take.layers
                    .insert(if free { 0 } else { take.layers.len() }, other);
            }
            let last = take.layers.len() - 1;
            take.layers[1..last]
                .iter_mut()
                .for_each(|one| one.locked = true);
        }
    }
    let before = held(&first);
    assert!(
        before
            .keys()
            .any(|(at, ..)| matches!(at, Place::WithinMotion(..)))
    );
    let (mut dice, mut tried) = (Dice(23), 0);
    let (mut done, mut refused) = (0, 0);
    while tried < 2000 {
        let Some((name, args)) = some_command(&first, &mut dice) else {
            continue;
        };
        if args.contains("locked") {
            continue;
        }
        tried += 1;
        let mut world = World {
            project: first.clone(),
            history: History::default(),
        };
        match world.run(name, &args) {
            Err(refusal) => refused += usize::from(refusal.code == Code::Locked),
            Ok(_) => {
                done += 1;
                let after = held(&world.project);
                for (key @ (at, take, _), (is, below)) in &before {
                    if world.project.record(&whose(*at)).is_none() {
                        continue;
                    }
                    let (now, under) = &after.get(key).unwrap_or_else(|| panic!("{name} {args}"));
                    assert_eq!(now, is, "{name} {args}");
                    let motion = match *at {
                        Place::Motion(scene, id) => &world.project.motions[&(scene, id)],
                        Place::WithinMotion(of, id) => &world.project.within_motions[&(of, id)],
                        _ => unreachable!(),
                    };
                    let there = motion.takes.iter().find(|one| one.id == *take).unwrap();
                    let is_there = |id: &&LayerId| there.layers.iter().any(|one| one.id == **id);
                    assert!(below.iter().filter(is_there).all(|id| under.contains(id)));
                    let was_below = |id: &&LayerId| below.contains(id);
                    let both = under.iter().filter(was_below).count();
                    assert_eq!(both, below.iter().filter(is_there).count(), "{name} {args}");
                }
            }
        }
    }
    assert!(done > 200 && refused > 50, "{done} {refused}");
}

/// The thing that a motion moves.
fn whose(at: Place) -> Place {
    match at {
        Place::Motion(scene, id) => Place::Placement(scene, id),
        Place::WithinMotion(of, id) => Place::Within(of, id),
        other => other,
    }
}

#[test]
fn whoever_wants_to_change_a_locked_layer_hears_why_not() {
    let (mut world, id) = stacked(&mut Dice(3), 3);
    let point = layers(&world.project, id)[0]
        .position
        .clone()
        .unwrap()
        .path
        .unwrap();
    let point = point.points[0].id;
    world
        .run("layer.set", &args(id, 0, r#""locked":true"#))
        .unwrap();
    let before = world.project.to_files();
    let into = format!(r#""into":"{}""#, layer_id(0));
    let own = format!(r#"{{"placement":"{id}""#);
    for (name, args) in [
        ("layer.set", args(id, 0, r#""on":false"#)),
        ("layer.set", args(id, 0, r#""locked":false,"on":false"#)),
        ("layer.set", args(id, 0, r#""weight":0.5,"t":0"#)),
        ("layer.reorder", args(id, 0, r#""index":1"#)),
        ("layer.reorder", args(id, 2, r#""index":0"#)),
        ("layer.fade", args(id, 0, r#""t":705600000,"len":70560000"#)),
        (
            "layer.delete",
            format!(r#"{own},"layer":"{}"}}"#, layer_id(0)),
        ),
        (
            "motion.setPointAt",
            format!(r#"{own},"t":0,"p":[1,2,3],{into}}}"#),
        ),
        (
            "motion.setPointName",
            format!(r#"{own},"point":"{point}","name":"Here",{into}}}"#),
        ),
        ("motion.clear", format!("{own}}}")),
        ("placement.move", format!(r#"{own},"p":[1,2,3]}}"#)),
    ] {
        let refusal = world.run(name, &args).expect_err(name);
        assert_eq!(refusal.code, Code::Locked, "{name} {refusal:?}");
        assert!(refusal.say.contains("Layer 0") && refusal.fix.is_some());
        assert!(world.project.to_files() == before);
    }
    world
        .run("layer.reorder", &args(id, 2, r#""index":1"#))
        .unwrap();
    world
        .run("layer.set", &args(id, 0, r#""locked":false"#))
        .unwrap();
    world
        .run("layer.set", &args(id, 0, r#""on":false"#))
        .unwrap();
    // The thing itself can go, and its motion with it.
    world
        .run("layer.set", &args(id, 0, r#""locked":true"#))
        .unwrap();
    world.run("placement.delete", &format!("{own}}}")).unwrap();
    assert!(layers(&world.project, id).is_empty());
}

/// Whether the layer has a say about a field at `t`: how much what it says can be seen.
fn is_covered(
    all: &[Layer],
    one: usize,
    field: &str,
    project: &Project,
    id: PlacementId,
    t: Time,
) -> bool {
    let now = layers_now(project, id, t);
    let covers = |n: usize| {
        let above = &all[n];
        now[n].counts
            && above.mode == "over"
            && now[n].weight == Some(1.0)
            && now[n].has.contains(&field)
    };
    (one + 1..all.len()).any(covers)
}

#[test]
fn what_is_put_into_a_layer_is_seen_as_it_was_said() {
    let mut dice = Dice(31);
    let (mut places, mut values, mut covered) = (0, 0, 0);
    for round in 0..1000 {
        let count = 2 + dice.below(3);
        let (mut world, id) = stacked(&mut dice, count);
        let (one, t) = (dice.below(count), frame(dice.below(100)));
        let before = lines(layers(&world.project, id));
        let field = ["position", "at.s", COLOR][round % 3];
        let hidden = is_covered(
            layers(&world.project, id),
            one,
            field,
            &world.project,
            id,
            t,
        );
        let into = format!(r#""t":{},"into":"{}""#, t.flicks(), layer_id(one));
        let done = if field == "position" {
            let (p, a, b) = (dice.point(), dice.id("pt"), dice.id("pt"));
            let args = format!(r#"{{"placement":"{id}",{into},"p":{p},"point":{a},"start":{b}}}"#);
            let should: [f64; 3] = Json::read(&p, 1).unwrap().to().unwrap();
            world.run("motion.setPointAt", &args).map(|_| {
                let is = p_of(&world, id, t);
                assert!(
                    length(subtract(is, should)) < 1e-6,
                    "{is:?}, not {should:?}: {args}"
                );
                places += 1;
            })
        } else {
            let x = [0; 3].map(|_| 0.2 + 0.7 * part(&mut dice));
            let v = match field {
                "at.s" => format!("{x:?}"),
                _ => format!(r#"{{"space":"acescg","v":{x:?}}}"#),
            };
            let args = format!(r#"{{"of":"{id}","field":"{field}","v":{v},{into}}}"#);
            world.run("motion.setValueKey", &args).map(|_| {
                // What a layer above covers is seen as that says, and this one keeps its own.
                let into = hidden.then_some(layer_id(one));
                let said = said(&world.project, id, field, t, into, false).unwrap();
                assert_eq!(said.covered_by.is_some(), hidden, "{args}");
                let keyed = if field == "at.s" {
                    Keyed::Numbers(3)
                } else {
                    Keyed::Color
                };
                let is = if hidden {
                    covered += 1;
                    said.its.unwrap()
                } else {
                    said.value().1
                };
                let is = numbers_of(keyed, &is, false).unwrap();
                for (is, should) in is.iter().zip(x) {
                    assert!(
                        (is - should).abs() < 1e-9 * should,
                        "{is}, not {should}: {args}"
                    );
                }
                values += 1;
            })
        };
        match done {
            Ok(()) => assert!(!hidden || field != "position"),
            Err(refusal) => {
                assert!(hidden, "{refusal:?}");
                assert_eq!(refusal.code, Code::BadValue, "{refusal:?}");
                covered += 1;
            }
        }
        let after = lines(layers(&world.project, id));
        for n in (0..count).filter(|n| *n != one) {
            assert_eq!(before[n], after[n]);
        }
    }
    assert!(
        places > 200 && values > 400 && covered > 20,
        "{places} {values} {covered}"
    );
}

fn p_of(world: &World, id: PlacementId, t: Time) -> [f64; 3] {
    p(&world.project, id, t)
}

/// Whichever layer is seen alone, the same goes into the file, and is seen once all are again.
#[test]
fn what_is_seen_alone_changes_nothing_that_is_written() {
    let mut dice = Dice(57);
    let mut hidden = 0;
    for round in 0..200 {
        let (first, id) = stacked(&mut dice, 3);
        let (one, t) = (dice.below(3), frame(dice.below(100)));
        // The one that is written into, or one of the others.
        let alone = (one + round % 3) % 3;
        let into = format!(r#""t":{},"into":"{}""#, t.flicks(), layer_id(one));
        let (p, a, b) = (dice.point(), dice.id("pt"), dice.id("pt"));
        let point = format!(r#"{{"placement":"{id}",{into},"p":{p},"point":{a},"start":{b}}}"#);
        let size = format!(r#"{{"of":"{id}","field":"at.s",{into},"v":[0.5,2,3]}}"#);
        let done = [false, true].map(|solo| {
            let mut world = World {
                project: first.project.clone(),
                history: History::default(),
            };
            let set = |world: &mut World, solo: bool| {
                let solo = format!(r#""solo":{solo}"#);
                world.run("layer.set", &args(id, alone, &solo)).unwrap();
            };
            if solo {
                set(&mut world, true);
            }
            let said = [("motion.setPointAt", &point), ("motion.setValueKey", &size)];
            let said = said.map(|(name, args)| {
                let done = world.run(name, args);
                done.map(drop).map_err(|refusal| refusal.code)
            });
            if solo {
                hidden += usize::from(said[0].is_ok() && alone != one);
                set(&mut world, false);
            }
            (said, p_of(&world, id, t), world.project.to_files())
        });
        let [(said, is, files), (said_alone, is_alone, files_alone)] = done;
        assert_eq!((said_alone, is_alone), (said, is), "{point}");
        assert!(files_alone == files, "{point}");
        if said[0].is_ok() {
            let should: [f64; 3] = Json::read(&p, 1).unwrap().to().unwrap();
            assert!(
                length(subtract(is, should)) < 1e-6,
                "{is:?}, not {should:?}"
            );
        }
    }
    assert!(hidden > 80, "{hidden}");
}

/// What does nothing cannot be used, and what only is called something else can.
#[test]
fn a_layer_that_does_nothing_takes_nothing() {
    let into = |world: &mut World, id: PlacementId, n: usize| {
        let layer = layer_id(n);
        let args = format!(
            r#"{{"placement":"{id}","t":0,"p":[1,2,3],"into":"{layer}","point":"pt_00000000000000000000000009"}}"#
        );
        world
            .run("motion.setPointAt", &args)
            .map_err(|refusal| refusal.code)
    };
    for (what, code) in [
        (r#""on":false"#, Err(Code::BadValue)),
        (r#""weight":0"#, Err(Code::BadValue)),
        (r#""fields":["at.s"]"#, Err(Code::BadValue)),
        (r#""name":"Same""#, Ok(())),
    ] {
        let (mut world, id) = stacked(&mut Dice(3), 1);
        let new = format!(r#"{{"placement":"{id}","layer":"{}"}}"#, layer_id(1));
        world.run("layer.add", &new).unwrap();
        world.run("layer.set", &args(id, 1, what)).unwrap();
        assert_eq!(into(&mut world, id, 1).map(drop), code, "{what}");
    }
    let (mut world, id) = stacked(&mut Dice(3), 1);
    assert_eq!(into(&mut world, id, 7), Err(Code::UnknownId));
}

/// As long as nothing is in it, a new layer changes nothing. A thing that stood still gets a
/// motion with it, and loses that with its last layer.
#[test]
fn a_new_layer_changes_no_picture() {
    let mut world = World::new();
    let scene = *world.project.scenes.keys().next().unwrap();
    let ids: Vec<PlacementId> = world.project.placements.keys().copied().collect();
    let look = |world: &World| {
        format!(
            "{:?}",
            evaluate_scene(&world.project, scene, None, frame(30))
        )
    };
    let (before, files) = (look(&world), world.project.to_files());
    for id in ids {
        let new = format!(r#","take":{},"name":"Shake""#, Dice(4).id("tk"));
        let new = format!(r#"{{"placement":"{id}","layer":"{}"{new}}}"#, layer_id(0));
        world.run("layer.add", &new).unwrap();
        let top = layers(&world.project, id).last().unwrap();
        assert_eq!((top.mode.as_str(), top.name.as_str()), ("add", "Shake"));
        assert_eq!(look(&world), before);
        let only = format!(r#"{{"placement":"{id}","layer":"{}"}}"#, layer_id(0));
        world.run("layer.delete", &only).unwrap();
        assert!(world.project.to_files() == files);
        world.run("history.undo", "{}").unwrap();
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == files);
}

#[test]
fn a_layer_goes_away_gently() {
    let key = |t: f64, v: f64, shape: &str| {
        let t = (t * FLICKS_PER_SECOND as f64) as i64;
        format!(r#"{{"t":{t},"v":{v},"shape":"{shape}"}}"#)
    };
    let keys = |shapes: [&str; 4]| {
        let all = [(0.2, 0.3), (1.1, 1.0), (2.4, 0.4), (3.5, 0.9)];
        let all = all
            .iter()
            .zip(shapes)
            .map(|((t, v), shape)| key(*t, *v, shape));
        format!(r#"{{"keys":[{}]}}"#, all.collect::<Vec<_>>().join(","))
    };
    let mut weights = vec!["1".into(), "0.7".into()];
    for shape in ["auto", "line", "step"] {
        weights.push(keys([shape; 4]));
    }
    weights.push(keys(["line", "auto", "auto", "step"]));
    let second = |t: f64| Time::from_flicks((t * FLICKS_PER_SECOND as f64) as i64);
    for weight in &weights {
        for side in ["after", "before"] {
            for (t, len) in [(2.0, 0.5), (1.1, 0.9), (0.3, 0.5), (0.0, 0.25), (3.0, 1.4)] {
                let (mut world, id) = stacked(&mut Dice(3), 3);
                let scene = *world.project.scenes.keys().next().unwrap();
                let motion = world.project.motions.values_mut().next().unwrap();
                let is = Json::read(weight, 1).unwrap().to::<Value<f64>>().unwrap();
                motion.takes[0].layers[1].weight = is;
                let old = world.project.clone();
                let more = format!(
                    r#""t":{},"len":{},"side":"{side}""#,
                    second(t).flicks(),
                    second(len).flicks()
                );
                world.run("layer.fade", &args(id, 1, &more)).unwrap();
                let mut without = world.project.clone();
                let motion = without.motions.values_mut().next().unwrap();
                motion.takes[0].layers.remove(1);
                let look =
                    |project: &Project, t| format!("{:?}", evaluate_scene(project, scene, None, t));
                let much = |project: &Project, t| layers_now(project, id, t)[1].weight.unwrap();
                for step in 0..=600 {
                    let at = f64::from(step) / 120.0;
                    let now = second(at);
                    let (gone, as_it_was) = match side {
                        "after" => (
                            now >= second(t),
                            now <= second((t - len).max(0.0)) && t > 0.0,
                        ),
                        _ => (now <= second(t), now >= second(t + len)),
                    };
                    let what = format!("{weight} {side} {t} {len} at {at}");
                    if gone {
                        assert_eq!(much(&world.project, now), 0.0, "{what}");
                        if step % 20 == 0 {
                            assert_eq!(look(&world.project, now), look(&without, now), "{what}");
                        }
                    } else if as_it_was {
                        let [is, was] = [&world.project, &old].map(|project| much(project, now));
                        let same = if weight.starts_with('{') { 1e-4 } else { 0.0 };
                        assert!((is - was).abs() <= same, "{is}, not {was}: {what}");
                    }
                }
            }
        }
    }
    let (mut world, id) = stacked(&mut Dice(3), 2);
    let brief = world.run("layer.fade", &args(id, 1, r#""t":0,"len":705000"#));
    assert_eq!(brief.unwrap_err().code, Code::OutOfRange);
}

/// A path that covers, one that adds to it, and one that covers half of both.
fn three(dice: &mut Dice) -> (World, PlacementId) {
    let (mut world, id) = stacked(dice, 3);
    let motion = world.project.motions.values_mut().next().unwrap();
    for (n, (mode, weight)) in [("over", 1.0), ("add", 0.8), ("over", 0.5)]
        .into_iter()
        .enumerate()
    {
        let mut layer = some_layer(dice, n, true);
        (layer.mode, layer.weight) = (mode.into(), Value::Fixed(weight));
        layer.channels.clear();
        motion.takes[0].layers[n] = layer;
    }
    (world, id)
}

#[test]
fn all_layers_come_along() {
    let mut dice = Dice(41);
    for _ in 0..40 {
        let (mut world, id) = three(&mut dice);
        let look = |world: &World| {
            (0..100)
                .map(|n| p_of(world, id, frame(n)))
                .collect::<Vec<_>>()
        };
        let near = |a: [f64; 3], b: [f64; 3]| {
            let far = length(subtract(a, b));
            assert!(far < 1e-5, "{far}: {a:?}, not {b:?}");
        };
        let before = look(&world);
        let args = format!(r#"{{"placement":"{id}","p":{}}}"#, dice.point());
        world.run("placement.move", &args).unwrap();
        let after = look(&world);
        let by = subtract(after[0], before[0]);
        assert!(length(by) > 0.0);
        for (a, b) in after.iter().zip(&before) {
            near(subtract(*a, *b), by);
        }
        world.run("history.undo", "{}").unwrap();

        // A quarter around what is up takes z to x.
        let r = 0.5_f64.sqrt();
        let args = format!(r#"{{"placement":"{id}","q":[0,{r},0,{r}]}}"#);
        world.run("placement.rotate", &args).unwrap();
        let after = look(&world);
        for (a, b) in after.iter().zip(&before) {
            let ([x, y, z], is) = (subtract(*b, before[0]), subtract(*a, after[0]));
            near(is, [z, y, -x]);
        }
        world.run("history.undo", "{}").unwrap();

        let others = world.project.placements.keys().copied();
        let ball = others.filter(|one| *one != id).nth(1).unwrap();
        let turn = format!(r#"{{"placement":"{ball}","q":[0.1,0.7,0.2,0.6]}}"#);
        world.run("placement.rotate", &turn).unwrap();
        let args = format!(r#"{{"placement":"{id}","parent":"{ball}","t":0}}"#);
        world.run("placement.setParent", &args).unwrap();
        for (a, b) in look(&world).iter().zip(&before) {
            near(*a, *b);
        }
    }
}

/// The camera of a set with three layers loses none, whatever the one that is there has.
#[test]
fn a_set_keeps_all_layers_of_its_camera() {
    let point = |n: usize, t: i64| format!(r#"{{"id":"pt_{n:026}","p":[{n},2,3],"t":{t}}}"#);
    let all = [("over", "1"), ("add", "0.5"), ("over", "0.25")];
    let all = all.iter().enumerate().map(|(n, (mode, weight))| {
        let points = [point(n * 2 + 1, 0), point(n * 2 + 2, 705_600_000)].join(",");
        format!(
            r#"{{"id":"ly_{:026}","name":"Layer {n}","mode":"{mode}","weight":{weight},"position":{{"path":{{"points":[{points}]}}}}}}"#,
            n + 1
        )
    });
    let all = all.collect::<Vec<_>>().join(",");
    let pl = "pl_00000000000000000000000002";
    let set = format!(
        r#"{{"format":"set/24","name":"Eye","camera":"{pl}","entities":[{{"id":"en_00000000000000000000000002","name":"Eye","order":"a1","kind":"camera","category":"camera","body":{{"lens":85}}}}],"placements":[{{"id":"{pl}","entity":"en_00000000000000000000000002","order":"a1"}}],"motions":[{{"placement":"{pl}","takes":[{{"id":"tk_00000000000000000000000001","range":[0,705600000],"layers":[{all}]}}]}}]}}"#
    );
    for keys in [false, true] {
        let mut world = World::new();
        let scene: SceneId = *world.project.scenes.keys().next().unwrap();
        let camera = *world.project.placements.keys().nth(3).unwrap();
        if keys {
            let new =
                r#""take":"tk_00000000000000000000000009","layer":"ly_00000000000000000000000009""#;
            let args = format!(r#"{{"of":"{camera}","field":"body.lens","t":9,"v":50,{new}}}"#);
            world.run("motion.setValueKey", &args).unwrap();
        }
        let args = format!(
            r#"{{"scene":"{scene}","set":{set},"seed":"sd_01kdvdna01e008000000000001","camera":"{camera}"}}"#
        );
        world.run("scene.applySet", &args).unwrap();
        let now = layers(&world.project, camera);
        assert_eq!(now.len(), 3 + usize::from(keys));
        let theirs = &now[usize::from(keys)..];
        for (n, layer) in theirs.iter().enumerate() {
            let points = &layer
                .position
                .as_ref()
                .unwrap()
                .path
                .as_ref()
                .unwrap()
                .points;
            let x: Vec<f64> = points.iter().map(|point| point.p[0]).collect();
            let weight = [1.0, 0.5, 0.25][n];
            assert_eq!(x, [n as f64 * 2.0 + 1.0, n as f64 * 2.0 + 2.0]);
            assert_eq!(layer.weight, Value::Fixed(weight));
            assert_eq!(
                (layer.name.clone(), layer.mode == "add"),
                (format!("Layer {n}"), n == 1)
            );
        }
        let motion = &world.project.motions[&(scene, camera)];
        let take = motion
            .takes
            .iter()
            .find(|take| take.layers.len() == now.len())
            .unwrap();
        assert!(take.range[1] >= Time::from_flicks(705_600_000));
    }
}

/// How the angles of a layer are added is written with it, and nothing below it changes.
#[test]
fn a_layer_says_how_its_turns_add() {
    let (mut world, id) = stacked(&mut Dice(3), 1);
    let turn = format!(r#"{{"placement":"{id}","e":[0,0,10]}}"#);
    world.run("placement.rotate", &turn).unwrap();
    let stands = |world: &World| line(&world.project.placements[&id].1.write());
    let first = (stands(&world), lines(layers(&world.project, id)));
    // One step each, that comes back and is done again.
    let step = |world: &mut World, name: &str, args: &str| {
        let before = world.project.to_files();
        world.run(name, args).unwrap();
        let after = world.project.to_files();
        world.run("history.undo", "{}").unwrap();
        assert!(world.project.to_files() == before, "{name} {args}");
        world.run("history.redo", "{}").unwrap();
        assert!(world.project.to_files() == after, "{name} {args}");
        assert_eq!(stands(world), first.0, "{name} {args}");
        assert_eq!(lines(layers(&world.project, id))[0], first.1[0]);
    };
    for (name, n, more, by) in [
        ("layer.add", 1, r#""name":"One""#, "layer"),
        ("layer.add", 2, r#""mode":"over""#, ""),
        ("layer.add", 3, r#""addBy":"axes""#, "axes"),
        ("layer.set", 3, r#""addBy":"layer""#, "layer"),
        ("layer.set", 2, r#""mode":"add""#, "layer"),
        ("layer.set", 2, r#""addBy":"axes""#, "axes"),
        ("layer.set", 2, r#""mode":"over""#, "axes"),
        ("layer.set", 2, r#""mode":"add""#, "axes"),
        ("layer.add", 4, r#""mode":"over""#, ""),
        ("layer.set", 4, r#""mode":"add","addBy":"axes""#, "axes"),
        ("layer.add", 5, r#""mode":"over""#, ""),
    ] {
        step(&mut world, name, &args(id, n, more));
        assert_eq!(layers(&world.project, id)[n].add_by, by, "{name} {more}");
    }
    let before = world.project.to_files();
    for (name, n) in [("layer.add", 6), ("layer.set", 1)] {
        let refusal = world.run(name, &args(id, n, r#""addBy":"later""#));
        let refusal = refusal.unwrap_err();
        assert_eq!(refusal.code, Code::BadValue);
        assert_eq!(refusal.fix.as_deref(), Some("layer or axes"));
        assert!(world.project.to_files() == before);
    }

    // As in a file from before that could be said.
    let clear = |world: &mut World| {
        let motion = world.project.motions.values_mut().next().unwrap();
        motion.takes[0].layers[1].add_by.clear();
    };
    clear(&mut world);
    // What is there already changes nothing, and so does not begin to add.
    let before = world.project.to_files();
    for (n, more) in [(1, r#""mode":"add""#), (5, r#""mode":"over""#)] {
        world.run("layer.set", &args(id, n, more)).unwrap();
        assert!(world.project.to_files() == before, "{more}");
    }
    let into = |n: usize, t: i64, more: &str| {
        let into = layer_id(n);
        format!(r#"{{"of":"{id}","field":"turn.z","into":"{into}","t":{t}{more}}}"#)
    };
    let key = |t, more: &str| into(1, t, more);
    // The first angle only says how they add where nobody has said that, and where it matters.
    for (n, by) in [(4, "axes"), (5, "")] {
        step(&mut world, "motion.setValueKey", &into(n, 0, r#","v":7"#));
        assert_eq!(layers(&world.project, id)[n].add_by, by);
    }
    let second = FLICKS_PER_SECOND;
    for (t, v, is) in [
        (0, "", 0.0),
        (0, r#","v":30"#, 30.0),
        (second, r#","v":420"#, 420.0),
    ] {
        step(&mut world, "motion.setValueKey", &key(t, v));
        let is_now = said(
            &world.project,
            id,
            "turn.z",
            Time::from_flicks(t),
            Some(layer_id(1)),
            false,
        );
        assert_eq!(is_now.unwrap().value(), ("time", is.write()));
        assert_eq!(layers(&world.project, id)[1].add_by, "layer");
    }
    // Angles that did nothing so far do not begin to add because of one around another axis.
    clear(&mut world);
    let other = key(0, r#","v":9"#).replace("turn.z", "turn.x");
    step(&mut world, "motion.setValueKey", &other);
    assert_eq!(layers(&world.project, id)[1].add_by, "");
    step(
        &mut world,
        "motion.deleteKeys",
        &other.replace(r#","v":9"#, ""),
    );
    step(&mut world, "layer.set", &args(id, 1, r#""addBy":"layer""#));
    step(&mut world, "motion.deleteKeys", &key(0, ""));
    step(&mut world, "motion.deleteKeys", &key(second, ""));
    let one = &layers(&world.project, id)[1];
    assert!(one.facing.is_none() && one.add_by == "layer");
}
