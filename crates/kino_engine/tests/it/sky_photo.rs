//! A photo of everything around, from its file to the light that it gives.

use std::f64::consts::PI;

use kino_engine::{Engine, Files, Json, Picture, Project, SceneId, Through, Time, run_file};
use kino_math::{atan2, cos, dot, sin};

use crate::maps::{add, folder};
use crate::pictures::{compare_filtered, different_points, engine};

/// Where its sun is: to the right of ahead, and up, in degrees.
const SUN: [f64; 2] = [30.0, 40.0];

/// A photo in the oldest way: four bytes for each point, and the last is the exponent. A blue sky,
/// a dark ground, a sun, and a red wall behind.
fn hdr() -> Vec<u8> {
    let (width, height) = (512, 256);
    let mut all = format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n");
    let [turn, high] = SUN.map(f64::to_radians);
    let sun = [sin(turn) * cos(high), sin(high), -cos(turn) * cos(high)];
    let mut points = std::mem::take(&mut all).into_bytes();
    for at in 0..width * height {
        let turn = (f64::from(at % width) + 0.5) / f64::from(width) * 2.0 * PI - PI;
        let high = PI / 2.0 - (f64::from(at / width) + 0.5) / f64::from(height) * PI;
        let way = [sin(turn) * cos(high), sin(high), -cos(turn) * cos(high)];
        let point = match way {
            _ if dot(way, sun) > cos(0.02) => [128, 124, 116, 141],
            [_, y, z] if z > 0.8 && y > 0.0 => [200, 20, 20, 129],
            [_, y, _] if y > 0.0 => [72, 76, 90, 128],
            _ => [30, 25, 20, 127],
        };
        points.extend(point);
    }
    points
}

/// A pole on a wide floor, and a ball of metal.
const STAGE: &str = r#"
set = scene.create {"name":"Scene 1"}
floor = entity.create {"name":"Floor","kind":"shape","body":{"shape":"box","params":{"size":[60,0.2,60]}}}
pole = entity.create {"name":"Pole","kind":"shape","body":{"shape":"box","params":{"size":[0.4,4,0.4]}}}
ball = entity.create {"name":"Ball","kind":"shape","body":{"shape":"ball","params":{"radius":1}}}
entity.setMaterial {"entity":"$floor","values":{"specular_weight":0}}
entity.setMaterial {"entity":"$ball","values":{"base_metalness":1,"specular_roughness":0.05}}
placement.drop {"scene":"$set","entity":"$floor","p":[0,-0.1,0]}
placement.drop {"scene":"$set","entity":"$pole","p":[0,2,0]}
placement.drop {"scene":"$set","entity":"$ball","p":[-6,1,-6]}
"#;

struct Stage {
    engine: Engine,
    files: Files,
    scene: SceneId,
}

impl Stage {
    fn new(name: &str) -> Option<(Self, String)> {
        let (mut engine, folder) = (engine()?, folder(name).1);
        engine.read_pictures_from(folder.clone());
        let files = run_file(&Files::new(), STAGE).unwrap().files;
        let project = Project::open(&files).unwrap().0;
        let scene = *project.scenes.keys().next().unwrap();
        let stage = Self {
            engine,
            files,
            scene,
        };
        Some((stage, add(&folder, &hdr())))
    }

    fn set(&mut self, args: &str) {
        let scene = self.scene;
        let line = format!("scene.setSkyPhoto {{\"scene\":\"{scene}\",{args}}}\n");
        self.files = run_file(&self.files, &line).unwrap().files;
        self.engine.open(&self.files).unwrap();
    }

    fn photo(&mut self) -> Json {
        let scene = self.scene;
        let ask = format!(r#"{{"name":"scene.sky","args":{{"scene":"{scene}","t":0}}}}"#);
        let said = Json::read(&self.engine.ask(&ask), 1).unwrap();
        said.get("photo").unwrap().clone()
    }

    /// From above, or from the front.
    fn draw(&mut self, above: bool) -> Picture {
        let view = match above {
            true => r#"{"p":[0,30,0],"q":[-0.70710678,0,0,0.70710678],"lens":50}"#,
            false => r#"{"p":[0,2,14],"q":[0,0,0,1],"lens":28}"#,
        };
        let through = Through::View(Json::read(view, 1).unwrap().to().unwrap());
        let drawn = self
            .engine
            .picture_of_scene(self.scene, through, Time::default(), 240, 160);
        pollster::block_on(drawn).unwrap().0
    }
}

/// Which way the shadow of the pole falls, to the right of ahead in degrees, and how bright the
/// floor is beside it.
fn shadow(picture: &Picture) -> (Option<f64>, f64) {
    let points = picture.rgba.as_chunks::<4>().0;
    let floor = f64::from(points[158 * 240 + 235][1]);
    let (mut sum, mut count) = ([0.0; 2], 0);
    for (at, is) in points.iter().enumerate() {
        let [x, y] = [at % 240, at / 240].map(|x| x as f64 + 0.5);
        let [x, y] = [x - 120.0, y - 80.0];
        // The pole itself covers the middle, and the ball is at the left.
        let is_floor = x * x + y * y > 200.0 && !(x < -10.0 && y < -10.0);
        if is_floor && f64::from(is[1]) < floor * 0.75 {
            (sum, count) = ([sum[0] + x, sum[1] + y], count + 1);
        }
    }
    let way = atan2(sum[0], -sum[1]).to_degrees();
    ((count > 30).then_some(way), floor)
}

#[test]
fn the_sun_of_a_photo_throws_shadows_and_turns_with_it() {
    let Some((mut stage, asset)) = Stage::new("sky-photo-sun") else {
        return;
    };
    let mut floors = Vec::new();
    for turn in [0.0, 75.0, -160.0] {
        stage.set(&format!(r#""asset":"{asset}","turn":{turn}"#));
        let photo = stage.photo();
        let mut said = String::new();
        photo.write_line(&mut said);
        assert!(
            said.contains(r#""width":512,"height":256,"state":"ready""#),
            "{said}"
        );
        let sun: Option<[f64; 2]> = photo.get("sun").unwrap().clone().to().unwrap();
        let [around, high] = sun.unwrap();
        let apart = |a: f64, b: f64| ((a - b + 180.0).rem_euclid(360.0) - 180.0).abs();
        assert!(apart(around, SUN[0] + turn) < 0.3, "{said}");
        assert!((high - SUN[1]).abs() < 0.3, "{said}");
        let (way, floor) = shadow(&stage.draw(true));
        assert!(apart(way.unwrap(), around + 180.0) < 3.0, "{way:?} {said}");
        floors.push(floor);
    }
    // All of its light is there when its sun is none of its own, and comes from everywhere.
    stage.set(r#""sun":false"#);
    let (way, floor) = shadow(&stage.draw(true));
    assert_eq!(way, None);
    floors.push(floor);
    let near = |x: &f64| (x / floors[0] - 1.0).abs() < 0.03;
    assert!(floors[0] > 100.0 && floors.iter().all(near), "{floors:?}");
}

/// What is taken for a sun is up to who makes the film, and the file is made ready again for it.
#[test]
fn what_counts_as_the_sun_of_a_photo_is_said() {
    let Some((mut stage, asset)) = Stage::new("sky-photo-finds") else {
        return;
    };
    stage.set(&format!(r#""asset":"{asset}""#));
    let usual = stage.draw(true);
    assert!(shadow(&usual).0.is_some());
    // Nothing is a million times as bright as the sky beside it.
    stage.set(r#""brighter":1000000"#);
    let none = stage.draw(true);
    assert_eq!(shadow(&none).0, None);
    let sun: Option<[f64; 2]> = stage.photo().get("sun").unwrap().clone().to().unwrap();
    assert_eq!(sun, None);
    stage.set(r#""brighter":10"#);
    assert_eq!(stage.draw(true).rgba, usual.rgba);
    // A wide sun throws a soft shadow the same way.
    stage.set(r#""size":20"#);
    let wide = stage.draw(true);
    assert!(different_points(&wide, &usual) > 200);
    let ways = [&usual, &wide].map(|is| shadow(is).0.unwrap());
    assert!((ways[0] - ways[1]).abs() < 6.0, "{ways:?}");
}

#[test]
fn a_scene_in_a_photo_looks_as_it_did() {
    let Some((mut stage, asset)) = Stage::new("sky-photo-look") else {
        return;
    };
    let card = stage.engine.card_name().to_owned();
    stage.set(&format!(r#""asset":"{asset}""#));
    let shown = stage.draw(false);
    compare_filtered("sky-photo", &shown, 0, &card);
    // Without it only what is behind everything is another one.
    stage.set(r#""shown":false"#);
    let hidden = stage.draw(false);
    let points = [&shown, &hidden].map(|is| is.rgba.as_chunks::<4>().0);
    let mut behind = 0;
    for (shown, hidden) in points[0].iter().zip(points[1]) {
        match hidden {
            [0, 0, 0, _] => behind += 1,
            _ => assert_eq!(shown, hidden),
        }
    }
    assert!(behind > 5000, "{behind}");
}

/// Nobody has to look for what went wrong, and there is a picture all the same.
#[test]
fn a_photo_that_is_gone_is_said_and_gives_as_much_light() {
    let Some((mut stage, asset)) = Stage::new("sky-photo-gone") else {
        return;
    };
    stage.set(&format!(r#""asset":"{asset}","sun":false"#));
    let (_, with) = shadow(&stage.draw(true));
    let gone = "0".repeat(64);
    stage.set(&format!(r#""asset":"{gone}","name":"field.hdr""#));
    let (_, without) = shadow(&stage.draw(true));
    assert!((with / without - 1.0).abs() < 0.03, "{with} {without}");
    let mut said = String::new();
    stage.photo().write_line(&mut said);
    assert!(
        said.contains(r#""state":"wrong","sun":null,"why":"its file is missing""#),
        "{said}"
    );
    let bad: Vec<_> = stage.engine.bad_pictures().into_iter().collect();
    assert_eq!(bad, [("field.hdr".into(), "its file is missing".into())]);
    // Nobody waits for it once another sky is there.
    let scene = stage.scene;
    let day = format!("scene.setSky {{\"scene\":\"{scene}\",\"sky\":{{\"kind\":\"day\"}}}}\n");
    stage.files = run_file(&stage.files, &day).unwrap().files;
    stage.engine.open(&stage.files).unwrap();
    let day = stage.draw(true);
    assert!(different_points(&day, &stage.draw(true)) == 0);
    assert!(stage.engine.bad_pictures().is_empty());
}
