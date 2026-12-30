//! What is on the card stays as much as is needed, and the card can go away.

use super::play::tests::{engine, film};
use super::*;

const BOX: &str = "en_01kdvdna05e008000000000005";
const TIME: Time = Time::from_flicks(2 * FLICKS_PER_SECOND);

fn command(engine: &mut Engine, name: &str, args: &str) {
    let said = engine.run(&format!(
        r#"{{"name":"{name}","by":"pe_me","args":{args}}}"#
    ));
    assert!(!said.contains("refused"), "{name} {args}: {said}");
}

/// The box with another height.
fn body(height: f64) -> String {
    let body = format!(r#"{{"params":{{"size":[2,{height},4.2]}}}}"#);
    format!(r#"{{"entity":"{BOX}","body":{body}}}"#)
}

fn draw(engine: &mut Engine, scene: SceneId) -> Picture {
    let camera = PlacementId::parse("pl_01kdvdna0ce00800000000000c");
    let drawn = engine.picture_of_scene(scene, camera, TIME, 64, 36);
    pollster::block_on(drawn).unwrap().0
}

fn first_scene(engine: &Engine) -> SceneId {
    *engine.project.scenes.keys().next().unwrap()
}

#[test]
fn a_measure_that_changes_all_the_time_leaves_nothing_on_the_card() {
    let Some(mut engine) = engine() else { return };
    let scene = first_scene(&engine);
    command(&mut engine, "entity.setBody", &body(1.4));
    let before = draw(&mut engine, scene);
    let size = engine.meshes.size();

    command(&mut engine, "drag.begin", r#"{"name":"entity.setBody"}"#);
    for n in 1..=1000 {
        let args = body(1.0 + f64::from(n) / 1000.0);
        if n <= 500 {
            command(&mut engine, "drag.update", &format!(r#"{{"args":{args}}}"#));
        } else {
            command(&mut engine, "entity.setBody", &args);
        }
        draw(&mut engine, scene);
        if n == 500 {
            command(&mut engine, "drag.commit", "{}");
        }
        let count = engine.meshes.size().0;
        assert!(count <= size.0 + 16, "{n}: {count}");
    }
    command(&mut engine, "entity.setBody", &body(1.4));
    for _ in 0..16 {
        draw(&mut engine, scene);
    }
    assert_eq!(engine.meshes.size(), size);
    assert!(draw(&mut engine, scene) == before);
}

#[test]
fn a_shape_stays_while_the_project_or_a_film_that_is_exported_has_it() {
    let Some(mut engine) = engine() else { return };
    let scene = first_scene(&engine);
    // Another scene with a ball of its own.
    let (ball, other) = (
        "en_00000000000000000000000001",
        "sc_00000000000000000000000001",
    );
    let shape = r#"{"shape":"ball","params":{"radius":0.7}}"#;
    let text = format!(r#"{{"id":"{ball}","name":"New","kind":"shape","body":{shape}}}"#);
    command(&mut engine, "entity.create", &text);
    let location = *engine.project.locations.keys().next().unwrap();
    let text = format!(r#"{{"id":"{other}","name":"Other","location":"{location}"}}"#);
    command(&mut engine, "scene.create", &text);
    let text =
        format!(r#"{{"id":"pl_00000000000000000000000001","scene":"{other}","entity":"{ball}"}}"#);
    command(&mut engine, "placement.drop", &text);
    let other = SceneId::parse(other).unwrap();
    for round in 0..5 {
        for scene in [scene, other] {
            let before = engine.meshes.size();
            for _ in 0..20 {
                draw(&mut engine, scene);
            }
            assert!(round == 0 || engine.meshes.size() == before);
        }
    }

    let export = engine.export(film(), &crate::Part::default()).unwrap();
    let exported = |engine: &mut Engine| {
        let drawn = engine.picture_of_export(&export, 30, 64, 36);
        pollster::block_on(drawn).unwrap().unwrap().0
    };
    let before = exported(&mut engine);
    command(&mut engine, "entity.setBody", &body(3.0));
    for _ in 0..20 {
        assert!(exported(&mut engine) == before);
        draw(&mut engine, scene);
    }
}

#[test]
fn a_card_that_goes_away_ends_no_program_and_a_new_one_draws_the_same() {
    let Some(mut first) = engine() else { return };
    let scene = first_scene(&first);
    let picture = draw(&mut first, scene);
    assert_eq!(first.lost_card(), None);
    first.gpu.device.destroy();
    // A new shape goes to the card where nobody listens for errors.
    command(&mut first, "entity.setBody", &body(3.0));
    let camera = PlacementId::parse("pl_01kdvdna0ce00800000000000c");
    let drawn = first.picture_of_scene(scene, camera, TIME, 64, 36);
    assert!(pollster::block_on(drawn).is_err());
    assert!(first.lost_card().is_some());
    drop(first);
    assert!(draw(&mut engine().unwrap(), scene) == picture);
}

/// The same engine goes on with another card: what was done is there, also what was done while
/// there was none, and a film goes on where it was.
#[test]
fn an_engine_goes_on_with_another_card() {
    let Some(mut engine) = engine() else { return };
    let scene = first_scene(&engine);
    let export = engine.export(film(), &crate::Part::default()).unwrap();
    let exported = |engine: &mut Engine, n| {
        let drawn = engine.picture_of_export(&export, n, 64, 36);
        pollster::block_on(drawn).map(|is| is.unwrap().0)
    };
    let frames = [30, 31].map(|n| exported(&mut engine, n).unwrap());
    command(&mut engine, "entity.setBody", &body(2.0));
    let small = draw(&mut engine, scene);
    for _ in 0..3 {
        engine.gpu.device.destroy();
        assert!(exported(&mut engine, 30).is_err());
        assert!(engine.lost_card().is_some());
        command(&mut engine, "entity.setBody", &body(3.0));
        command(&mut engine, "history.undo", "{}");
        let gpu = pollster::block_on(kino_gpu::Gpu::open()).unwrap();
        engine.take_card(gpu);
        assert_eq!(engine.lost_card(), None);
        assert!(draw(&mut engine, scene) == small);
        for (n, frame) in (30..).zip(&frames) {
            assert!(exported(&mut engine, n).unwrap() == *frame);
        }
    }
    // The first change is still there to be taken back.
    command(&mut engine, "history.undo", "{}");
    assert!(draw(&mut engine, scene) != small);
}
