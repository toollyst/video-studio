//! A frame that is the mean of many pictures, each of another part of the time in which it is
//! made.

use crate::run_file;

use super::choose_tests::engine;
use super::export::Part;
use super::*;

const SIZE: [u32; 2] = [160, 90];

/// A bar that glows and turns by a quarter of a circle while the shutter is open once, in front of
/// a wall, and a second one that crosses it.
const FILM: &str = r#"seed 1767225600001
film = film.create {"name":"F"}
film.setGrade {"film":"$film","transform":"plain"}
s = scene.create {"name":"S","newLocation":"lo_01kdvdna00e08881040g208104","locationName":"L","sky":{"kind":"color","color":{"space":"srgb","v":[0,0,0]}}}
w = entity.create {"name":"Wall","kind":"shape","body":{"shape":"box","params":{"size":[30,20,0.1]}}}
entity.setMaterial {"entity":"$w","values":{"base_weight":0,"specular_weight":0,"emission_luminance":2000,"emission_color":{"space":"srgb","v":[1,1,1]}}}
placement.drop {"scene":"$s","entity":"$w","p":[0,0,-8]}
a = entity.create {"name":"Bar","kind":"shape","body":{"shape":"box","params":{"size":[1.4,0.2,0.1]}}}
entity.setMaterial {"entity":"$a","values":{"base_weight":0,"specular_weight":0,"emission_luminance":25000,"emission_color":{"space":"srgb","v":[1,1,1]}}}
b = placement.drop {"scene":"$s","entity":"$a","p":[0,0,-4]}
d = placement.drop {"scene":"$s","entity":"$a","p":[0,0,-5]}
e = entity.create {"name":"C","kind":"camera","body":{"lens":35}}
c = placement.drop {"scene":"$s","entity":"$e","p":[0,0,0]}
camera.setExposure {"camera":"$c","shutter":180,"motionBlur":1,"opens":-0.5}
motion.setValueKey {"of":"$b","field":"turn.z","t":0,"v":0,"take":"tk_01kdvdna00e08881040g208105","layer":"ly_01kdvdna00e08881040g208106"}
motion.setValueKey {"of":"$b","field":"turn.z","t":705600000,"v":4320}
motion.setValueKey {"of":"$d","field":"place.x","t":0,"v":-9,"take":"tk_01kdvdna00e08881040g208107","layer":"ly_01kdvdna00e08881040g208108"}
motion.setValueKey {"of":"$d","field":"place.x","t":705600000,"v":9}
shot.add {"film":"$film","scene":"$s","camera":"$c","length":705600000,"t":0}
"#;

fn opened() -> Option<(Engine, FilmId)> {
    let mut engine = engine()?;
    let files = run_file(&Files::new(), FILM).unwrap();
    engine.open(&files.files).unwrap();
    let film = *engine.project.films.keys().next().unwrap();
    Some((engine, film))
}

fn stacked(engine: &mut Engine, pictures: u32) {
    let how = format!(r#"{{"files":{{"samples":4,"streaks":48,"pictures":{pictures}}}}}"#);
    engine.set_quality(&how).unwrap();
}

fn frame(engine: &mut Engine, film: FilmId, n: i64) -> Vec<u8> {
    let export = engine.export(film, &Part::default()).unwrap();
    let drawn = engine.picture_of_export(&export, n, SIZE[0], SIZE[1]);
    pollster::block_on(drawn).unwrap().unwrap().0.rgba
}

/// How much light there is at every point.
fn light(rgba: &[u8]) -> Vec<f64> {
    let linear = |x: u8| {
        let x = f64::from(x) / 255.0;
        match x <= 0.04045 {
            true => x / 12.92,
            false => kino_math::pow((x + 0.055) / 1.055, 2.4),
        }
    };
    rgba.as_chunks::<4>()
        .0
        .iter()
        .map(|c| linear(c[1]))
        .collect()
}

fn apart(a: &[f64], b: &[f64]) -> f64 {
    let sum: f64 = a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum();
    (sum / a.len() as f64).sqrt()
}

/// The mean of so many moments of that frame, of which none is spread.
fn truth(engine: &mut Engine, film: FilmId, n: i64, many: u32) -> Vec<f64> {
    let frames = FilmFrames::of(&engine.project, film).unwrap();
    let mut kept = Kept::default();
    let whole = kept.evaluate_frame(&engine.project, &frames, n, None);
    let whole = whole.unwrap();
    let mut sum = vec![0.0; (SIZE[0] * SIZE[1]) as usize];
    for part in 0..many {
        let mut at = kept
            .evaluate_part(&engine.project, &whole, [part, many])
            .unwrap();
        assert!(at.moment.opened.take().is_some());
        engine.ready(&mut at, true);
        let drawn = engine.picture_of(&at.moment, SIZE[0], SIZE[1]);
        let is = light(&pollster::block_on(drawn).unwrap().0.rgba);
        for (sum, is) in sum.iter_mut().zip(is) {
            *sum += is / f64::from(many);
        }
    }
    sum
}

#[test]
fn many_pictures_are_nearer_to_what_a_camera_sees() {
    let Some((mut engine, film)) = opened() else {
        return;
    };
    stacked(&mut engine, 1);
    let truth = truth(&mut engine, film, 12, 128);
    let off = [1, 4, 16, 64].map(|many| {
        stacked(&mut engine, many);
        apart(&light(&frame(&mut engine, film, 12)), &truth)
    });
    assert!(off[0] > 3.0 * off[1] && off[1] > 2.5 * off[2], "{off:?}");
    assert!(off[2] > off[3] && off[3] < 0.004, "{off:?}");
}

#[test]
fn a_frame_does_not_know_what_was_drawn_before_it() {
    let Some((mut engine, film)) = opened() else {
        return;
    };
    stacked(&mut engine, 5);
    let one = frame(&mut engine, film, 12);
    let others = [0, 23, 11].map(|n| frame(&mut engine, film, n));
    assert!(others.iter().all(|other| *other != one));
    // Neither with something else in between.
    let moment = Moment::default();
    pollster::block_on(engine.picture_of(&moment, 64, 36)).unwrap();
    assert!(frame(&mut engine, film, 12) == one);
    let mut other = opened().unwrap().0;
    stacked(&mut other, 5);
    assert!(frame(&mut other, film, 12) == one);
}

#[test]
fn as_many_as_somebody_says() {
    let Some((mut engine, film)) = opened() else {
        return;
    };
    engine
        .set_quality(r#"{"files":{"samples":4,"streaks":48}}"#)
        .unwrap();
    let plain = frame(&mut engine, film, 12);
    stacked(&mut engine, 1);
    assert!(frame(&mut engine, film, 12) == plain);
    stacked(&mut engine, 2);
    assert!(frame(&mut engine, film, 12) != plain);
    for wrong in ["0", "1025", "-1", "1.5", "\"many\""] {
        let how = format!(r#"{{"files":{{"pictures":{wrong}}}}}"#);
        assert!(engine.set_quality(&how).is_err(), "{wrong}");
    }
    assert!(engine.set_quality(r#"{"small":{"pictures":2}}"#).is_err());
}
