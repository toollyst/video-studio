//! Values that change with time: what they are in a picture, on every frame and in answers.

use std::path::Path;

use kino_document::{
    Body, Channel, Clock, Color, Entity, EntityId, Field, Handle, Is, Key, Keyed, Layer, Motion,
    Own, Place, Take, Value,
};
use kino_evaluate::{evaluate_scene, said};
use kino_frame::Light;
use kino_math::FrameRate;

use super::play::tests::engine;
use super::*;
use crate::outline::{object, text};
use crate::tests::here::Dice;
use crate::{Folder, look};

const SECOND: i64 = FLICKS_PER_SECOND;
const BOX: &str = "pl_01kdvdna0ae00800000000000a";
const BALL: &str = "pl_01kdvdna0be00800000000000b";
const CAMERA: &str = "pl_01kdvdna0ce00800000000000c";
const COLOR: &str = "materials.main.base.base_color";

fn placement(id: &str) -> PlacementId {
    PlacementId::parse(id).unwrap()
}

fn json(text: &str) -> Json {
    Json::read(text, 1).unwrap()
}

fn project(name: &str) -> Project {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/projects");
    look(&Folder::new(&root.join(name))).unwrap().project
}

/// Gives a field these keys, `(t, v)`, each going on in the same way.
fn keys(project: &mut Project, id: PlacementId, field: &str, shape: &str, all: &[(i64, Json)]) {
    let key = |(t, v): &(i64, Json)| Key {
        t: Time::from_flicks(*t),
        v: v.clone(),
        shape: shape.into(),
        ..Key::default()
    };
    let (field, keys) = (field.into(), all.iter().map(key).collect());
    let channel = Channel {
        field,
        keys,
        ..Channel::default()
    };
    let motion = project.motions.entry((project.placements[&id].0, id));
    let motion = motion.or_insert_with(|| {
        let take = Take {
            layers: vec![Layer::default()],
            ..Take::default()
        };
        Motion {
            placement: id,
            takes: vec![take],
            ..Motion::default()
        }
    });
    let (take, layer) = motion.hand_layer();
    motion.takes[take.unwrap()].layers[layer.unwrap()]
        .channels
        .push(channel);
}

/// Writes a value down, or takes it away.
fn write(project: &mut Project, id: PlacementId, field: &str, to: Option<Json>) {
    let (scene, placement) = &project.placements[&id];
    let place = match field.starts_with("at.") || field.starts_with("show.") {
        true => Place::Placement(*scene, id),
        false => Place::Entity(placement.entity),
    };
    let main = field.starts_with("body.").then_some("parts.main.");
    let field = main.unwrap_or_default().to_string() + field;
    let path: Vec<_> = field.split('.').map(text).collect();
    let change = project.change_of(place, &path, to).unwrap();
    project.apply(change).unwrap();
    project.check();
}

/// All that can change of what stands there.
fn fields(project: &Project, id: PlacementId) -> Vec<(String, Keyed)> {
    let placement = &project.placements[&id].1;
    let entity = project.entities.get(&placement.entity);
    entity.map_or(Vec::new(), |entity| Own::of(placement, entity).keyable())
}

fn seen(project: &Project, id: PlacementId, t: i64) -> SceneMoment {
    let scene = project.placements[&id].0;
    let camera = Some(id).filter(|id| fields(project, *id)[0].0.contains("body"));
    evaluate_scene(project, scene, camera, Time::from_flicks(t))
}

fn value(project: &Project, id: PlacementId, field: &str, t: i64) -> (&'static str, Json) {
    said(project, id, field, Time::from_flicks(t), None, true)
        .unwrap()
        .value()
}

/// Two values of a sort, and the numbers of what is in the middle between them.
fn ends(keyed: Keyed) -> ([Json; 2], Vec<f64>) {
    let list = |count| {
        (
            [0.25_f64, 0.75].map(|x| vec![x; count].write()),
            vec![0.5; count],
        )
    };
    match keyed {
        Keyed::Number => ([0.25_f64, 0.75].map(|x| x.write()), vec![0.5]),
        Keyed::Numbers(count) => list(count),
        Keyed::Switch => ([true, false].map(|x| x.write()), Vec::new()),
        Keyed::Color => {
            let red = json(r#"{"space":"acescg","v":[1,0,0.25]}"#);
            let blue = json(r#"{"space":"acescg","v":[0,0,0.75]}"#);
            ([red, blue], vec![0.5, 0.0, 0.5])
        }
    }
}

#[test]
fn between_two_keys_it_is_as_if_that_were_written_there() {
    let mut met = Vec::new();
    for name in ["every-field", "two-shots"] {
        let mut plain = project(name);
        // Everything has an entity of its own, so that another value of it is seen only there.
        for (n, (_, placement)) in plain.placements.values_mut().enumerate() {
            // The moments here are those of the scene.
            placement.clock = Clock::default();
            if let Some(mut entity) = plain.entities.get(&placement.entity).cloned() {
                entity.id = EntityId::new(n as u64 + 1, [9; 10]);
                placement.entity = entity.id;
                plain.entities.insert(placement.entity, entity);
            }
        }
        plain.check();
        for (id, (field, keyed)) in plain.placements.keys().flat_map(|id| {
            fields(&plain, *id)
                .into_iter()
                .map(move |field| (*id, field))
        }) {
            let ([mut a, mut b], mut middle) = ends(keyed);
            if field == "body.exposure.opens" {
                // It is before the picture, or in the middle of it.
                [a, b] = [-0.75_f64, -0.25].map(|x| x.write());
                middle = vec![-0.5];
            }
            let mut moving = plain.clone();
            // What has a path already has only this instead of it.
            moving.motions.retain(|(_, one), _| *one != id);
            let (mut still, mut inside) = (moving.clone(), moving.clone());
            // A row without any key says nothing.
            keys(&mut moving, id, &field, "line", &[]);
            assert!(
                seen(&moving, id, 0) == seen(&still, id, 0),
                "{field} without keys"
            );
            // Most values can have their keys right where they stand, and then everywhere.
            let can = keyed != Keyed::Switch && field != "body.sensor";
            if can {
                let row = [(0, &a), (2 * SECOND, &b)].map(|(t, v)| {
                    let t = Time::from_flicks(t).write();
                    object([("t", t), ("v", v.clone()), ("shape", text("line"))])
                });
                let is = object([("keys", Is::List(row.into()).into())]);
                write(&mut inside, id, &field, Some(is));
            }
            keys(
                &mut moving,
                id,
                &field,
                "line",
                &[(0, a.clone()), (2 * SECOND, b.clone())],
            );
            keys(&mut moving, id, "not.there", "line", &[]);
            for (t, end) in [(0, Some(&a)), (SECOND, None), (2 * SECOND, Some(&b))] {
                let (from, is) = value(&moving, id, &field, t);
                assert_eq!(from, "time", "{field}");
                if let Some(end) = end.or((keyed == Keyed::Switch).then_some(&a)) {
                    assert_eq!(is, *end, "{field}");
                } else {
                    let numbers = match keyed {
                        Keyed::Color => Color::of(&is).unwrap().v.to_vec(),
                        Keyed::Number => vec![is.clone().to().unwrap()],
                        _ => is.clone().to().unwrap(),
                    };
                    let far = numbers
                        .iter()
                        .zip(&middle)
                        .map(|(is, was)| (is - was).abs());
                    assert!(
                        far.fold(0.0, f64::max) < 1e-9,
                        "{field} {numbers:?} {middle:?}"
                    );
                    assert_eq!(numbers.len(), middle.len());
                }
                // The picture is that of a project in which just this is written down.
                write(&mut still, id, &field, Some(is));
                let still = seen(&still, id, t);
                assert!(seen(&moving, id, t) == still, "{name} {field} {t}");
                assert!(
                    !can || seen(&inside, id, t) == still,
                    "{name} {field} {t} in its place"
                );
            }
            met.push(field);
        }
    }
    for one in [
        "at.s",
        "show.picture",
        "body.lens",
        "body.params.power",
        "body.params.size",
        COLOR,
    ] {
        assert!(met.iter().any(|field| field == one), "{one} of {met:?}");
    }
}

/// What keys lead to beyond all that a picture can use, half a second after the beginning, and
/// what is used then.
const TOO_FAR: [(&str, &str, &str, &str); 7] = [
    (CAMERA, "body.lens", "35", "-100"),
    (CAMERA, "body.sensor", "[36,24]", "[-100,-100]"),
    (BOX, "body.params.power", "1000", "-200000"),
    (BALL, "body.params.radius", "1", "-9"),
    (BALL, "materials.main.base.specular_roughness", "0.5", "9"),
    (BALL, "materials.main.base.specular_ior", "1.5", "-90"),
    (BALL, COLOR, "[0.5,0.5,0.5]", "[-9,0.5,0.5]"),
];

/// Two shots with a sun in place of the box, and with all these keys.
fn too_far() -> Project {
    let mut project = project("two-shots");
    let scene = project.placements[&placement(CAMERA)].0;
    let light = project.placements[&placement(BOX)].1.entity;
    let light = project.entities.get_mut(&light).unwrap();
    let sun = Body::of("light", json(r#"{"shape":"sun"}"#)).unwrap();
    light.parts = Entity::made_of("light", sun).parts;
    for (id, field, usual, away) in TOO_FAR {
        let id = placement(id);
        let [usual, away] = [usual, away].map(|v| match field == COLOR {
            true => json(&format!(r#"{{"space":"acescg","v":{v}}}"#)),
            false => json(v),
        });
        let all = [(0, usual.clone()), (SECOND, usual)];
        keys(&mut project, id, field, "free", &all);
        let motion = project.motions.get_mut(&(scene, id)).unwrap();
        let row = motion.takes[0]
            .layers
            .iter_mut()
            .find(|is| !is.channels.is_empty());
        let row = row.unwrap().channels.last_mut().unwrap();
        let hand = |t| {
            let (t, v) = (Time::from_flicks(t), away.clone());
            Some(Handle {
                t,
                v,
                ..Handle::default()
            })
        };
        (row.keys[0].out, row.keys[1].r#in) = (hand(SECOND / 3), hand(-SECOND / 3));
    }
    project
}

#[test]
fn a_hand_that_goes_too_far_still_leaves_a_picture() {
    let (mut project, camera) = (too_far(), placement(CAMERA));
    for n in 0..=24 {
        let is = seen(&project, camera, n * SECOND / 24);
        assert_eq!(is.left_out, [], "{n}");
        assert!(is.camera.is_some() && is.moment.camera.axes().is_some());
        let [Light::Sun { lux, .. }] = is.moment.lights[..] else {
            panic!("there is one sun");
        };
        assert!(lux >= 0.0, "{n}: {lux}");
        let is_end = is.camera.unwrap().lens == 35.0 && lux == 1000.0;
        assert_eq!(is_end, n % 24 == 0);
    }
    // A lens that is written down like that is named as before.
    project.motions.clear();
    write(&mut project, camera, "body.lens", Some(json("0")));
    let why = &seen(&project, camera, 0).left_out[0].1;
    assert!(why.contains("no size"), "{why}");
}

#[test]
fn what_is_only_on_or_off_changes_with_the_frame_of_its_key() {
    let id = placement(BALL);
    for (rate, shape) in [
        ([24, 1], "auto"),
        ([30_000, 1001], "line"),
        ([60, 1], "step"),
    ] {
        let rate = FrameRate::new(rate[0], rate[1]).unwrap();
        // One is made on a frame, and one is somewhere.
        for key in [rate.start_of(31).flicks(), SECOND + 1] {
            let mut project = project("two-shots");
            let row = [(0, true.write()), (key, false.write())];
            keys(&mut project, id, "show.picture", shape, &row);
            for n in 0..180 {
                let t = rate.start_of(n).flicks();
                let is = seen(&project, id, t);
                let number = is.numbers.iter().position(|one| *one == id).unwrap() as u32;
                let mut things = is.moment.all();
                let ball = things.find(|one| one.number == number).unwrap();
                assert_eq!(ball.seen, t < key, "{n} {shape}");
            }
        }
    }
}

#[test]
fn whoever_jumps_sees_the_same_as_whoever_plays() {
    let mut project = project("two-shots");
    let mut dice = Dice(4);
    let all: Vec<_> = project.placements.keys().copied().collect();
    for id in all {
        for (field, keyed) in fields(&project, id) {
            let (ends, _) = ends(keyed);
            let row: Vec<_> = (0..5)
                .map(|n| (n * SECOND, ends[dice.below(2)].clone()))
                .collect();
            let shape = dice.pick(&["auto", "line", "free"]).unwrap();
            keys(&mut project, id, &field, shape, &row);
        }
    }
    let frame = |n: i64| seen(&project, placement(CAMERA), n * SECOND / 24);
    let all: Vec<_> = (0..96).map(frame).collect();
    assert!(all.windows(2).filter(|two| two[0] != two[1]).count() > 70);
    for n in 0..96 {
        assert!(frame(n * 77 % 96) == all[(n * 77 % 96) as usize], "{n}");
    }
}

fn ask(engine: &mut Engine, project: &Project, name: &str, args: &str) -> Json {
    engine.project = Arc::new(project.clone());
    json(&engine.ask(&format!(r#"{{"name":"{name}","args":{{{args}}}}}"#)))
}

fn draw(engine: &mut Engine, project: &Project, t: i64) -> Picture {
    let camera = placement(CAMERA);
    engine.project = Arc::new(project.clone());
    let (scene, t) = (project.placements[&camera].0, Time::from_flicks(t));
    pollster::block_on(engine.picture_of_scene(scene, Some(camera), t, 64, 36))
        .unwrap()
        .0
}

#[test]
fn it_says_who_says_what_a_value_is() {
    let Some(mut engine) = engine() else { return };
    let id = placement(BALL);
    for (field, written, usual, layer) in [
        ("at.s", "[3,3,3]", "[1,1,1]", "placement"),
        ("show.picture", "false", "true", "placement"),
        ("body.params.radius", "3", "0.5", "entity"),
        (
            "materials.main.base.specular_roughness",
            "0.5",
            "0.3",
            "entity",
        ),
    ] {
        for (has_keys, is_written) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut project = project("two-shots");
            write(&mut project, id, field, is_written.then(|| json(written)));
            if has_keys {
                let row = [(0, json(usual)), (2 * SECOND, json(written))];
                keys(&mut project, id, field, "line", &row);
            }
            let without = json(if is_written { written } else { usual });
            let (from, used) = value(&project, id, field, SECOND);
            let (expected, off) = match (has_keys, is_written, layer) {
                (true, _, "placement") => ("time", used.clone()),
                (true, ..) => ("time", without),
                (_, true, _) => (layer, Is::Nothing.into()),
                _ => ("usual", Is::Nothing.into()),
            };
            assert_eq!(from, expected, "{field}");
            let args = format!(r#""of":"{id}","field":"{field}","t":{SECOND}"#);
            let explained = ask(&mut engine, &project, "value.explain", &args);
            let args = format!(r#""of":"{id}","t":{SECOND}"#);
            let all = ask(&mut engine, &project, "value.overTime", &args);
            let mut rows = all.get("all").unwrap().is.list().unwrap().iter();
            let row = rows
                .find(|row| row.get("field") == Some(&text(field)))
                .unwrap();
            for said in [&explained, row] {
                assert_eq!(said.get("from"), Some(&text(from)), "{field}");
                assert_eq!(said.get("value"), Some(&used), "{field}");
                assert_eq!(said.get("keys").unwrap().is != Is::Nothing, has_keys);
            }
            assert_eq!(row.get("off"), Some(&off), "{field}");
            let layers = explained.get("layers").unwrap().is.list().unwrap().len();
            assert_eq!(layers, usize::from(has_keys) + usize::from(is_written));
        }
    }
    let no = format!(r#""of":"{id}","field":"at.p","t":0"#);
    let said = ask(&mut engine, &project("two-shots"), "value.explain", &no);
    assert!(said.get("refused").is_some(), "{said:?}");
}

#[test]
fn what_is_flat_is_seen_and_what_has_no_size_only_waits() {
    let Some(mut engine) = engine() else { return };
    let (id, camera) = (placement(BOX), placement(CAMERA));
    let mut plain = project("two-shots");
    plain.motions.clear();
    plain.placements.retain(|one, _| [id, camera].contains(one));
    // In the middle of the picture.
    plain.placements.get_mut(&id).unwrap().1.at.p = Value::Fixed([0.0, 2.2, 0.0]);
    let scene = plain.placements[&id].0;
    let mut nothing = plain.clone();
    nothing.placements.remove(&id);
    let nothing = draw(&mut engine, &nothing, 0);
    let mut is_there = |project: &Project, t: i64| {
        let args = format!(
            r#""scene":"{scene}","camera":"{camera}","t":{t},"point":[0.5,0.5],"aspect":1.7778"#
        );
        let hits = ask(&mut engine, project, "view.pick", &args);
        let hits = hits.get("hits").unwrap().is.list().unwrap().len();
        [draw(&mut engine, project, t) != nothing, hits == 1]
    };
    for (s, size, there) in [
        ("[1,1,1]", "[2,1.4,4.2]", true),
        ("[1,1,0]", "[2,1.4,4.2]", true),
        ("[1,1,1]", "[2,1.4,0]", true),
        ("[1,0,0]", "[2,1.4,4.2]", false),
        ("[1,1,1]", "[2,0,0]", false),
        ("[1,1,0]", "[0,1.4,4.2]", false),
    ] {
        let mut project = plain.clone();
        write(&mut project, id, "at.s", Some(json(s)));
        write(&mut project, id, "body.params.size", Some(json(size)));
        assert_eq!(is_there(&project, 0), [there; 2], "{s} {size}");
        assert_eq!(
            seen(&project, id, 0).left_out.is_empty(),
            there,
            "{s} {size}"
        );
    }

    let row = [(0, json("[0,0,0]")), (SECOND, json("[1,1,1]"))];
    keys(&mut plain, id, "at.s", "auto", &row);
    assert_eq!(
        [0, SECOND].map(|t| is_there(&plain, t)),
        [[false; 2], [true; 2]]
    );
    assert_eq!(seen(&plain, id, 0).left_out, []);
    // Keys of what it is not are named, and it is there all the same.
    keys(
        &mut plain,
        id,
        "body.params.radius",
        "auto",
        &[(0, json("1"))],
    );
    let why = &seen(&plain, id, SECOND).left_out[0].1;
    assert!(why.contains("body.params.radius"), "{why}");
    assert_eq!(is_there(&plain, SECOND), [true; 2]);
}

/// What is not calculated yet has a grey box with its name, and only as long as it is shown.
#[test]
fn what_is_hidden_has_no_grey_box() {
    let (mut project, id) = (project("two-shots"), placement(BALL));
    let entity = project.placements[&id].1.entity;
    let torus = Body::of("shape", json(r#"{"shape":"torus"}"#)).unwrap();
    let is = project.entities.get_mut(&entity).unwrap();
    is.parts.get_mut("main").unwrap().body = torus;
    let row = [(0, true.write()), (SECOND, false.write())];
    keys(&mut project, id, "show.picture", "step", &row);
    let boxes = |t| seen(&project, id, t).boxes.contains_key(&id);
    assert_eq!([boxes(0), boxes(SECOND)], [true, false]);
}

#[test]
fn a_ball_that_grows_leaves_nothing_on_the_card() {
    let Some(mut engine) = engine() else { return };
    let mut project = project("two-shots");
    let row = [(0, json("0")), (13 * SECOND, json("4"))];
    keys(
        &mut project,
        placement(BALL),
        "body.params.radius",
        "auto",
        &row,
    );
    let first = draw(&mut engine, &project, SECOND);
    for n in 0..300 {
        draw(&mut engine, &project, n * SECOND / 24);
        let count = engine.meshes.size().0;
        assert!(count <= 20, "{n}: {count}");
    }
    assert!(engine.lost_card().is_none());
    assert!(draw(&mut engine, &project, SECOND) == first);
    assert!(draw(&mut engine, &project, 12 * SECOND) != first);
}

/// `nice -n -20 cargo nextest run -p kino_engine --release --run-ignored only --no-capture a_thousand`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn a_thousand_that_change_are_soon_there() {
    let mut project = project("two-shots");
    let (scene, one) = project.placements[&placement(BALL)].clone();
    let ids: Vec<_> = (1..=1000).map(|n| PlacementId::new(n, [3; 10])).collect();
    for id in &ids {
        let placement = kino_document::Placement {
            id: *id,
            ..one.clone()
        };
        project.placements.insert(*id, (scene, placement));
    }
    let took = |project: &Project| {
        let mut all = [0.0; 100];
        for (n, took) in (0..).zip(&mut all) {
            let begun = std::time::Instant::now();
            let time = Time::from_flicks(n * SECOND / 24);
            std::hint::black_box(evaluate_scene(project, scene, None, time));
            *took = begun.elapsed().as_secs_f64() * 1000.0;
        }
        all.sort_by(f64::total_cmp);
        all[50]
    };
    let plain = took(&project);
    for id in &ids {
        for (field, keyed) in [("at.s", Keyed::Numbers(3)), (COLOR, Keyed::Color)] {
            let [a, b] = ends(keyed).0;
            keys(&mut project, *id, field, "auto", &[(0, a), (5 * SECOND, b)]);
        }
    }
    project.check();
    let moving = took(&project);
    println!("{plain:.3} ms without keys, {moving:.3} ms with them");
    assert!(moving < 8.0);
}

/// Whatever lies on what: what is said about a value without its keys is what it is without them,
/// whether all of them go away or only the last one.
#[test]
fn a_value_is_what_was_said_once_its_keys_are_gone() {
    let Some(mut engine) = engine() else { return };
    let new = |n: usize| format!("ly_{n:026}");
    let first = crate::engine::answer_tests::files("two-shots");
    let (add, over) = (r#""mode":"add""#, r#""mode":"over""#);
    let (none, half) = (r#""weight":0"#, r#""weight":0.5"#);
    // The upper one, whether one covers below it, what the upper one gets when it has its key,
    // what is seen then, what without the key, and what is written down when that goes.
    for (upper, below, then, seen, off, written) in [
        (add, false, "", 2.0, 1.0, None),
        (add, false, half, 1.5, 1.0, None),
        (over, false, "", 2.0, 2.0, Some(2.0)),
        (over, false, half, 1.5, 1.5, Some(1.5)),
        (over, false, none, 1.0, 1.0, None),
        (over, false, r#""on":false"#, 1.0, 1.0, None),
        (over, true, "", 2.0, 3.0, None),
        (over, true, half, 2.5, 3.0, None),
        (add, true, "", 6.0, 3.0, None),
    ] {
        for all in ["", r#","all":true"#] {
            engine.open(&first).unwrap();
            // It also changes where it stands, and goes on doing that when nothing covers it.
            let written_there = json(&format!(
                r#"{{"keys":[{{"t":0,"v":[1,1,1]}},{{"t":{SECOND},"v":[5,5,5]}}]}}"#
            ));
            let project = Arc::make_mut(&mut engine.project);
            write(project, placement(BALL), "at.s", Some(written_there));
            let mut run = |name: &str, args: &str| {
                let said = engine.run(&format!(
                    r#"{{"name":"{name}","by":"pe_me","args":{{{args}}}}}"#
                ));
                assert!(said.contains("changed"), "{said}");
            };
            let its = format!(r#""placement":"{BALL}""#);
            let of = format!(r#""of":"{BALL}","field":"at.s","t":0"#);
            let layers = [(over, 3, ""), (upper, 2, then)];
            for (n, (mode, v, then)) in layers[usize::from(!below)..].iter().enumerate() {
                let layer = new(n + 1);
                run(
                    "layer.add",
                    &format!(r#"{its},"layer":"{layer}","take":"tk_{n:026}""#),
                );
                let set = |what: &str| format!(r#"{its},"layer":"{layer}",{what}"#);
                run("layer.set", &set(mode));
                // One that adds says how many times as large it gets.
                let v = v * if below && *mode == add { 3 } else { 1 };
                run(
                    "motion.setValueKey",
                    &format!(r#"{of},"v":[{v},{v},{v}],"into":"{layer}""#),
                );
                if !then.is_empty() {
                    run("layer.set", &set(then));
                }
            }
            let into = new(1 + usize::from(below));
            let row = |engine: &mut Engine, into: &str| {
                let asked = format!(
                    r#"{{"name":"value.overTime","args":{{"of":"{BALL}","t":0,"into":"{into}"}}}}"#
                );
                let said = json(&engine.ask(&asked));
                let mut all = said.get("all").unwrap().is.list().unwrap().iter();
                all.find(|row| row.get("field") == Some(&text("at.s")))
                    .unwrap()
                    .clone()
            };
            let is = |row: &Json, name: &str| row.get(name).unwrap().clone();
            let size = |x: f64| [x; 3].write();
            let what = format!("{upper} {below} {then} {all}");
            let before = row(&mut engine, &into);
            assert_eq!(
                (is(&before, "value"), is(&before, "off")),
                (size(seen), size(off)),
                "{what}"
            );
            // Nobody sees what is written as long as any layer that is on has keys, also when
            // another one is asked.
            let is_on = !then.contains("on");
            let other = row(&mut engine, &new(9));
            for row in [&before, &other] {
                assert_eq!(is(row, "keyed"), is_on.write(), "{what}");
            }
            let stood = engine.project.placements[&placement(BALL)].1.clone();
            let gone = format!(
                r#"{{"name":"motion.deleteKeys","by":"pe_me","args":{{{of},"into":"{into}"{all}}}}}"#
            );
            assert!(engine.run(&gone).contains("changed"));
            let after = row(&mut engine, &into);
            assert_eq!(
                (is(&after, "value"), is(&after, "off")),
                (size(off), Is::Nothing.into()),
                "{what}"
            );
            // Only what nothing else moves is written down when it goes, and only when it is seen.
            let stands = &engine.project.placements[&placement(BALL)].1;
            match written {
                Some(written) => assert_eq!(stands.at.s.fixed(), Some(&[written; 3]), "{what}"),
                None => assert_eq!(stands, &stood, "{what}"),
            }
            // One that is asked for and says nothing does not hide what is below.
            assert_eq!(is(&after, "keyed"), below.write());
            if below {
                assert_eq!(is(&after, "keys"), Is::Nothing.into());
                let off = format!(
                    r#"{{"name":"layer.set","by":"pe_me","args":{{{its},"layer":"{}","on":false}}}}"#,
                    new(1)
                );
                assert!(engine.run(&off).contains("changed"));
                assert_eq!(is(&row(&mut engine, &into), "keyed"), false.write());
            }
        }
    }
}

/// What only adds has an order of its own. The answer is about where it stands, in the order of that.
#[test]
fn how_much_axes_overlap_is_not_about_what_adds() {
    let its = format!(r#""placement":"{BALL}""#);
    let key = format!(r#""of":"{BALL}","field":"turn.x","t":0"#);
    let commands = format!(
        r#"motion.setValueKey {{{key},"v":45}}
layer.add {{{its},"layer":"ly_00000000000000000000000002","mode":"add"}}
motion.setValueKey {{{key},"v":90,"into":"ly_00000000000000000000000002"}}
motion.setRotationOrder {{{its},"order":"ZXY"}}"#
    );
    let files = crate::engine::answer_tests::files("two-shots");
    let files = kino_commands::run_file(&files, &commands).unwrap().files;
    let mut project = Project::open(&files).unwrap().0;
    let at = (project.placements[&placement(BALL)].0, placement(BALL));
    let layers = project.motions[&at].layers().iter();
    let layers: Vec<_> = layers.map(|layer| layer.id).collect();
    let ask = |project: &Project, more: &str| {
        let args = json(&format!(r#"{{{its},"t":0{more}}}"#));
        let args = kino_commands::Args::new(args).unwrap();
        crate::keys::gimbal(project, kino_commands::others::Gimbal::read(args)?)
    };
    for (layer, much) in layers.iter().zip([50.0, 0.0]) {
        let is = ask(&project, &format!(r#","into":"{layer}""#)).unwrap();
        assert_eq!(is.get("order"), Some(&text("ZXY")));
        assert_eq!(is.get("now"), Some(&much.write()));
    }
    // Nobody counts how often this one goes around to say it in another order.
    let motion = project.motions.get_mut(&at).unwrap();
    let facing = motion.takes[0].layers[0].facing.as_mut().unwrap();
    facing.axes.as_mut().unwrap().x.keys[0].v = 1e12;
    let more = format!(r#","order":"XYZ","into":"{}""#, layers[0]);
    let refused = ask(&project, &more).unwrap_err();
    assert_eq!(refused.code, kino_commands::Code::OutOfRange);
}

/// Whoever presses the button for a key where keys lead too far gets what is seen there.
#[test]
fn a_key_where_the_others_lead_too_far_is_what_the_picture_uses() {
    let Some(mut engine) = engine() else { return };
    let half = Time::from_flicks(SECOND / 2);
    for (id, field, ..) in TOO_FAR {
        let id = placement(id);
        for written in [false, true] {
            if written && field == "body.sensor" {
                // Only a layer can change that.
                continue;
            }
            let mut project = too_far();
            if written {
                // The same keys where the value itself is written.
                let motion = project.motions.get_mut(&(project.placements[&id].0, id));
                let layers = motion.unwrap().takes[0].layers.iter_mut();
                let mut row = None;
                for layer in layers {
                    let at = layer.channels.iter().position(|row| row.field == field);
                    row = at.map(|at| layer.channels.remove(at)).or(row);
                }
                let keys = object([("keys", row.unwrap().keys.write())]);
                write(&mut project, id, field, Some(keys));
            }
            let is = said(&project, id, field, half, None, true).unwrap();
            assert!(
                is.say.as_ref().unwrap().starts_with("its keys say "),
                "{field}"
            );
            let (_, value) = is.value();
            let of = format!(r#""of":"{id}","t":{}"#, SECOND / 2);
            let args = format!(r#"{of},"field":"{field}""#);
            let explained = ask(&mut engine, &project, "value.explain", &args);
            assert_eq!(explained.get("value"), Some(&value), "{field}");
            assert_eq!(explained.get("say"), Some(&text(is.say.as_ref().unwrap())));
            let all = ask(&mut engine, &project, "value.overTime", &of);
            let mut all = all.get("all").unwrap().is.list().unwrap().iter();
            let row = all.find(|row| row.get("field") == Some(&text(field)));
            assert_eq!(row.unwrap().get("value"), Some(&value), "{field}");
            if written {
                continue;
            }

            let before = seen(&project, placement(CAMERA), SECOND / 2);
            let said = engine.run(&format!(
                r#"{{"name":"motion.setValueKey","by":"pe_me","args":{{{args}}}}}"#
            ));
            assert!(said.contains("changed"), "{said}");
            let project = &*engine.project;
            let scene = project.placements[&id].0;
            let rows = project.motions[&(scene, id)].takes[0].layers.iter();
            let mut rows = rows.flat_map(|layer| &layer.channels);
            let row = rows.find(|row| row.field == field).unwrap();
            assert_eq!((row.keys.len(), &row.keys[1].v), (3, &value), "{field}");
            assert!(
                seen(project, placement(CAMERA), SECOND / 2) == before,
                "{field}"
            );
        }
    }
}

/// A color that a picture can use as it is keeps every letter.
#[test]
fn a_key_of_what_can_be_seen_is_what_was_there() {
    let red = json(r##"{"space":"srgb","v":[1,0.25,0.1]}"##);
    for (field, v) in [(COLOR, red), ("body.params.radius", json("0"))] {
        assert_eq!(kino_evaluate::as_drawn(field, &v), v);
    }
}

/// What is seen in a picture is what is picked there, and where it is said to be.
#[test]
fn a_hand_finds_what_is_different_in_one_shot() {
    let Some(mut engine) = engine() else { return };
    let mut project = project("two-shots");
    // Both look at the same moment through the same camera.
    let all: Vec<_> = project.shots.keys().copied().collect();
    let [first, second] = all[..] else {
        panic!("{all:?}")
    };
    let (film, like) = project.shots[&first].clone();
    // One of them is three to the side of where it stands in the middle of the picture.
    let line = json(&format!(
        r#"{{"id":"ch_{0:026}","on":{{"placement":"{BALL}"}},"how":"layer",
        "value":{{"id":"ly_{0:026}","mode":"add","position":{{"axes":{{"x":{{"keys":[{{"t":0,"v":3}}]}}}}}}}}}}"#,
        1
    ));
    let there = &mut project.shots.get_mut(&second).unwrap().1;
    (there.camera, there.time) = (like.camera, like.time);
    there.changes = vec![line.to().unwrap()];
    project.motions.clear();
    project
        .placements
        .retain(|id, _| [BALL, CAMERA].contains(&id.to_string().as_str()));
    let ball = &mut project.placements.get_mut(&placement(BALL)).unwrap().1;
    ball.at.p = Value::Fixed([0.0, 2.2, 0.0]);
    let scene = project.placements[&placement(BALL)].0;
    let mut finds = |of: &str, x: f64| {
        let args = format!(r#"{of},"point":[{x},0.5],"aspect":1.7778"#);
        let said = ask(&mut engine, &project, "view.pick", &args);
        !said.get("hits").unwrap().is.list().unwrap().is_empty()
    };
    // The camera stands 14 in front of it, with a lens of 35 mm.
    let there = 0.5 + 3.0 / 14.0 * 35.0 / 36.0;
    let camera = format!(r#""scene":"{scene}","camera":"{CAMERA}","t":0"#);
    for (of, is_there) in [
        (format!(r#""film":"{film}","n":0"#), false),
        (format!(r#""film":"{film}","n":60"#), true),
        (camera.clone(), false),
        (format!(r#"{camera},"shot":"{first}""#), false),
        (format!(r#"{camera},"shot":"{second}""#), true),
    ] {
        assert_eq!(
            [finds(&of, 0.5), finds(&of, there)],
            [!is_there, is_there],
            "{of}"
        );
    }
    let mut stands = |shot: &str| {
        let args = format!(r#""placement":"{BALL}","t":0{shot}"#);
        ask(&mut engine, &project, "where", &args).get("p").cloned()
    };
    assert_eq!(stands(""), Some(json("[0,2.2,0]")));
    assert_eq!(
        stands(&format!(r#","shot":"{first}""#)),
        Some(json("[0,2.2,0]"))
    );
    assert_eq!(
        stands(&format!(r#","shot":"{second}""#)),
        Some(json("[3,2.2,0]"))
    );
}
