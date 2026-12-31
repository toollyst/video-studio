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
    frame_of(engine, film, n, SIZE)
}

fn frame_of(engine: &mut Engine, film: FilmId, n: i64, [wide, high]: [u32; 2]) -> Vec<u8> {
    let export = engine.export(film, &Part::default()).unwrap();
    let drawn = engine.picture_of_export(&export, n, wide, high);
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

/// Something that shines or not, 4 m away, with an edge in the middle of the picture. So many
/// bars stand behind it, `far` away, and it is sharp at `at`.
fn out_of_focus(near: &str, wall: &str, far: f64, at: f64, bars: i32) -> String {
    let glows = |name: &str, light: &str| {
        format!(
            r#"entity.setMaterial {{"entity":"${name}","values":{{"base_weight":0,"specular_weight":0,"emission_luminance":{light},"emission_color":{{"space":"srgb","v":[1,1,1]}}}}}}"#
        )
    };
    let (near, wall) = (glows("a", near), glows("w", wall));
    let mut film = format!(
        r#"seed 1767225600001
film = film.create {{"name":"F"}}
film.setGrade {{"film":"$film","transform":"plain"}}
s = scene.create {{"name":"S","newLocation":"lo_01kdvdna00e08881040g208104","locationName":"L","sky":{{"kind":"color","color":{{"space":"srgb","v":[0,0,0]}}}}}}
a = entity.create {{"name":"A","kind":"shape","body":{{"shape":"box","params":{{"size":[100,100,0.01]}}}}}}
{near}
placement.drop {{"scene":"$s","entity":"$a","p":[50,0,-4.005]}}
w = entity.create {{"name":"W","kind":"shape","body":{{"shape":"box","params":{{"size":[0.03,900,0.01]}}}}}}
{wall}
e = entity.create {{"name":"C","kind":"camera","body":{{"lens":85}}}}
c = placement.drop {{"scene":"$s","entity":"$e","p":[0,0,0]}}
camera.setExposure {{"camera":"$c","aperture":1.4}}
camera.setFocus {{"camera":"$c","distance":{at}}}
shot.add {{"film":"$film","scene":"$s","camera":"$c","length":705600000,"t":0}}
"#
    );
    // Fine bars.
    for n in -bars / 2..=bars / 2 {
        let x = f64::from(n) * 0.03 * far / 4.0;
        film += &format!(
            "placement.drop {{\"scene\":\"$s\",\"entity\":\"$w\",\"p\":[{x},0,{}]}}\n",
            -far
        );
    }
    film
}

fn shot(engine: &mut Engine, text: &str, pictures: u32, size: [u32; 2]) -> Vec<f64> {
    let files = run_file(&Files::new(), text).unwrap();
    engine.open(&files.files).unwrap();
    let film = *engine.project.films.keys().next().unwrap();
    let how =
        format!(r#"{{"files":{{"samples":4,"blur":96,"widest":0.5,"pictures":{pictures}}}}}"#);
    engine.set_quality(&how).unwrap();
    light(&frame_of(engine, film, 0, size))
}

#[test]
fn a_lens_sees_what_is_behind_the_edge_of_something_near() {
    let Some(mut engine) = engine() else { return };
    // It is sharp on the bars, and what is before them is dark or bright.
    for near in ["0", "12000"] {
        let film = out_of_focus(near, "9000", 12.0, 12.0, 60);
        let truth = shot(&mut engine, &film, 512, SIZE);
        let off = [1, 16, 64].map(|many| apart(&shot(&mut engine, &film, many, SIZE), &truth));
        assert!(off[0] > 3.0 * off[1] && off[1] > off[2], "{near}: {off:?}");
    }
}

#[test]
fn an_edge_out_of_focus_does_not_know_how_far_away_the_wall_is() {
    let Some(mut engine) = engine() else { return };
    for near in ["0", "400000"] {
        let off = [1, 16].map(|many| {
            let all = [4.1, 9.0, 40.0].map(|far| {
                let wall = if near == "0" { "9000" } else { "0" };
                let film = out_of_focus(near, wall, far, 2.0, 1).replace("0.03,900", "900,900");
                // Large enough for the circles to be.
                shot(&mut engine, &film, many, [480, 270])
            });
            let most = |other: &[f64]| {
                let all = all[0].iter().zip(other).map(|(a, b)| (a - b).abs());
                all.fold(0.0, f64::max)
            };
            most(&all[1]).max(most(&all[2]))
        });
        assert!(off[1] < 0.02, "{near}: {off:?}");
        assert!(near == "0" || off[0] > 5.0 * off[1], "{off:?}");
    }
}

#[test]
fn a_frame_can_be_drawn_bit_by_bit() {
    let Some((mut engine, film)) = opened() else {
        return;
    };
    stacked(&mut engine, 16);
    let whole = frame(&mut engine, film, 7);
    let export = engine.export(film, &Part::default()).unwrap();
    let other = engine.export(film, &Part::default()).unwrap();
    let rest = |engine: &mut Engine| {
        let drawn = engine.picture_of_export(&export, 7, SIZE[0], SIZE[1]);
        pollster::block_on(drawn).unwrap().unwrap().0.rgba
    };
    // Also when only some are there.
    assert_eq!(engine.part_drawn(), 0.0);
    assert!(!engine.draw_more(&export, 7, SIZE, 5));
    assert_eq!(engine.part_drawn(), 5.0 / 16.0);
    assert!(rest(&mut engine) == whole);
    assert_eq!(engine.part_drawn(), 0.0);
    // Something else comes in between, and it begins again.
    let small = Small::Shot(*engine.project.shots.keys().next().unwrap());
    let between: [&dyn Fn(&mut Engine); 4] = [
        &|engine| {
            assert!(!engine.draw_more(&export, 8, SIZE, 5));
        },
        &|engine| {
            assert!(!engine.draw_more(&other, 7, SIZE, 5));
        },
        &|engine| {
            assert!(!engine.draw_more(&export, 7, [80, 45], 5));
        },
        &|engine| {
            let drawn = pollster::block_on(engine.small_picture(small, None));
            assert!(drawn.unwrap().is_some());
        },
    ];
    for does in between {
        assert!(!engine.draw_more(&export, 7, SIZE, 9));
        does(&mut engine);
        assert!(rest(&mut engine) == whole);
    }
    // However it is divided.
    for many in [1, 3, 15] {
        let mut times = 1;
        while !engine.draw_more(&export, 7, SIZE, many) {
            times += 1;
            // Nobody has to stay for it.
            engine.open(&Project::default().to_files()).unwrap();
        }
        assert_eq!(times, 16_u32.div_ceil(many));
        assert!(rest(&mut engine) == whole, "{many}");
    }
    // What is not there is whole.
    assert!(engine.draw_more(&export, 5000, SIZE, 1));
}

/// Posts on a floor that a large light shines past, from behind them or from aside.
const POSTS: &str = r#"seed 1767225600001
film = film.create {"name":"F"}
film.setGrade {"film":"$film","transform":"plain"}
s = scene.create {"name":"S","newLocation":"lo_01kdvdna00e08881040g208104","locationName":"L","sky":{"kind":"color","color":{"space":"srgb","v":[0,0,0]}}}
scene.setDaylight {"scene":"$s","daylight":0}
w = entity.create {"name":"Floor","kind":"shape","body":{"shape":"box","params":{"size":[60,0.1,60]}}}
entity.setMaterial {"entity":"$w","values":{"base_color":{"space":"srgb","v":[0.7,0.7,0.7]},"specular_weight":0}}
placement.drop {"scene":"$s","entity":"$w","p":[0,-0.05,-6]}
a = entity.create {"name":"Post","kind":"shape","body":{"shape":"box","params":{"size":[0.2,1.6,0.2]}}}
entity.setMaterial {"entity":"$a","values":{"base_weight":0,"specular_weight":0}}
placement.drop {"scene":"$s","entity":"$a","p":[-1.5,0.8,-6]}
placement.drop {"scene":"$s","entity":"$a","p":[-0.5,0.8,-5.5]}
placement.drop {"scene":"$s","entity":"$a","p":[0.5,0.8,-6]}
placement.drop {"scene":"$s","entity":"$a","p":[1.5,0.8,-5.5]}
l = entity.create {"name":"Light","kind":"light","body":LIGHT}
placement.drop {"scene":"$s","entity":"$l",AT}
e = entity.create {"name":"C","kind":"camera","body":{"lens":35}}
c = placement.drop {"scene":"$s","entity":"$e","p":[0,3,1],"q":[-0.241922,0,0,0.970296]}
shot.add {"film":"$film","scene":"$s","camera":"$c","length":705600000,"t":0}
"#;

#[test]
fn a_large_light_shines_past_what_stands_before_it() {
    let Some(mut engine) = engine() else { return };
    let bulb = |size: f64| {
        let is = format!(r#"{{"shape":"point","params":{{"power":20000000,"size":{size}}}}}"#);
        (is, r#""p":[1.5,3.4,-7.5]"#)
    };
    let sun = r#"{"shape":"sun","params":{"power":100000,"size":20}}"#.to_string();
    let aside = r#""p":[0,5,0],"q":[-0.403,0.287,0.133,0.858]"#;
    for (light, at) in [bulb(1.0), bulb(0.3), (sun, aside)] {
        let film = POSTS.replace("LIGHT", &light).replace("AT", at);
        let truth = shot(&mut engine, &film, 256, SIZE);
        let off = [1, 16, 64].map(|many| apart(&shot(&mut engine, &film, many, SIZE), &truth));
        assert!(off[0] > 2.5 * off[1] && off[1] > off[2], "{light}: {off:?}");
        // All of it together is as bright.
        let sum = |all: &[f64]| all.iter().sum::<f64>();
        let one = sum(&shot(&mut engine, &film, 16, SIZE)) / sum(&truth);
        assert!((one - 1.0).abs() < 0.01, "{light}: {one}");
    }
}
