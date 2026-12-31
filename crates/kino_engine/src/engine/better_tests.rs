//! What is still gets better, and what a picture is made of can be asked for.

use super::choose_tests::{drop, engine, open};
use super::*;
use kino_evaluate::evaluate_scene;

fn seen(engine: &mut Engine) -> Moment {
    let mut lines = drop("floor", [0.0; 3], "");
    lines += &drop("box", [0.0, 0.5, 0.0], ",\"q\":[0,0.3,0,0.954]");
    lines += &drop("ball", [1.3, 0.5, 0.4], "");
    let scene = open(engine, &lines);
    let mut at = evaluate_scene(&engine.project, scene, None, Time::default());
    at.moment.camera.place = kino_frame::Place {
        at: [0.6, 1.0, 5.0],
        ..Default::default()
    };
    engine.ready(&mut at, true);
    at.moment
}

fn draw(engine: &mut Engine, moment: &Moment, n: Option<u32>) -> Vec<u8> {
    draw_so(engine, (moment, n), false)
}

fn draw_so(engine: &mut Engine, (moment, n): (&Moment, Option<u32>), measured: bool) -> Vec<u8> {
    let away = engine.away.take().unwrap_or_else(|| engine.drawing());
    let drawing = engine.away.insert(away);
    drawing.scene.set_quality(GOOD);
    let picture = engine.gpu.picture(240, 135, |view| {
        let pictures = &engine.album.borrow().on_card;
        let is = (moment, Marked::default(), n.map(|n| Nth { n, shown: true }));
        let mut draw = || drawing.draw(&engine.gpu, view, is.clone(), &engine.meshes, pictures);
        if measured {
            engine.gpu.measured(draw);
        } else {
            draw();
        }
    });
    pollster::block_on(picture).unwrap().rgba
}

/// How far two pictures are apart, on average and at most.
fn apart(a: &[u8], b: &[u8]) -> (f64, u8) {
    let all = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
    let sum: u64 = all.clone().map(u64::from).sum();
    (sum as f64 / a.len() as f64, all.max().unwrap())
}

const GOOD: Quality = Quality {
    samples: 4,
    ways: 2,
    ..Quality::PLAIN
};

#[test]
fn a_moment_that_stays_gets_better_with_every_picture() {
    let Some(mut engine) = engine() else { return };
    let moment = seen(&mut engine);
    let alone = draw(&mut engine, &moment, None);
    let mut means = Vec::new();
    for n in 0..64 {
        means.push(draw(&mut engine, &moment, Some(n)));
    }
    // The first one is what is there while something moves, so nothing jumps.
    assert!(means[0] == alone);
    let truth = &means[63];
    let off = [0, 3, 15].map(|n| apart(&means[n], truth));
    assert!(off[0].0 > off[1].0 && off[1].0 > off[2].0, "{off:?}");
    assert!(off[0].1 > 3 * off[2].1, "{off:?}");
    assert!(off[2].0 < 0.2 && off[2].1 < 12, "{off:?}");
    // It begins anew, and nothing of the others is left.
    assert!(draw(&mut engine, &moment, Some(0)) == alone);
    assert!(draw(&mut engine, &moment, None) == alone);
}

#[test]
fn a_picture_says_what_it_is_made_of() {
    let Some(mut engine) = engine() else { return };
    let moment = seen(&mut engine);
    draw_so(&mut engine, (&moment, None), true);
    let all = engine.gpu.passes();
    let names: Vec<_> = all.iter().map(|pass| pass.name).collect();
    assert_eq!(names, ["shadows", "depth", "corners", "things", "finish"]);
    assert!(all.iter().all(|pass| pass.draws > 0), "{all:?}");
    let can = engine.gpu.device.features();
    let can = can.contains(wgpu::Features::TIMESTAMP_QUERY);
    for pass in &all {
        assert_eq!(pass.ms.is_some(), can, "{all:?}");
        assert!(pass.ms.is_none_or(|ms| (0.0..60_000.0).contains(&ms)));
    }
    // Only the one that somebody asked for is measured.
    draw(&mut engine, &moment, None);
    assert_eq!(engine.gpu.passes(), all);
}

/// The engine has no opinion about what is good: it does what it is told, and little at first.
#[test]
fn a_picture_is_as_good_as_somebody_says() {
    let Some(mut engine) = engine() else { return };
    let moment = seen(&mut engine);
    let away = |engine: &mut Engine| {
        let picture = pollster::block_on(engine.picture_of(&moment, 240, 135));
        picture.unwrap().0.rgba
    };
    let plain = away(&mut engine);
    let good = r#"{"files":{"samples":4,"ways":2}}"#;
    engine.set_quality(good).unwrap();
    let is = away(&mut engine);
    assert!(is == draw(&mut engine, &moment, None) && is != plain);
    // What is not named stays.
    engine
        .set_quality(r#"{"small":{"samples":1,"ways":0}}"#)
        .unwrap();
    assert!(away(&mut engine) == is);
    engine.set_quality(r#"{"files":{}}"#).unwrap();
    assert!(away(&mut engine) == plain);
    for wrong in [
        r#"{"files":{"samples":2}}"#,
        r#"{"files":{"ways":17}}"#,
        r#"{"files":{"within":0}}"#,
        r#"{"files":{"shadows":5}}"#,
        r#"{"files":{"soft":1}}"#,
        r#"{"files":{"lamps":9000}}"#,
        r#"{"files":{"faint":0}}"#,
        r#"{"films":{}}"#,
        r#"{"files":{"points":1}}"#,
        "best",
    ] {
        assert!(engine.set_quality(wrong).is_err(), "{wrong}");
    }
    assert!(away(&mut engine) == plain);
}
