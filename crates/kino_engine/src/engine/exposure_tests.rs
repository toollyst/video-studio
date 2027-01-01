//! What a camera is set to is seen in the picture of the film, and the meter says what is in it.

use kino_document::Json;
use kino_evaluate::evaluate_film;
use kino_math::color::Space;

use super::choose_tests::{drop, engine, open};
use super::*;

/// A plate, a ball in front of it and a camera, for two seconds.
fn film() -> String {
    drop("floor", [0.0; 3], "")
        + &drop("ball", [0.0, 1.0, 0.0], "")
        + &drop("box", [2.0, 1.0, -1.0], "")
        + "cam = placement.drop {\"scene\":\"$set\",\"entity\":\"$a\",\"p\":[0,1,9]}\n\
           shot = shot.add {\"film\":\"$film\",\"scene\":\"$set\",\"camera\":\"$cam\",\"length\":1411200000}\n"
}

struct Stage {
    engine: Engine,
    film: FilmId,
    camera: PlacementId,
    shot: ShotId,
}

fn stage() -> Option<Stage> {
    let mut engine = engine()?;
    open(&mut engine, &film());
    let (id, (film, shot)) = engine.project.shots.iter().next().unwrap();
    let (film, camera, shot) = (*film, shot.camera.unwrap(), *id);
    Some(Stage {
        engine,
        film,
        camera,
        shot,
    })
}

impl Stage {
    fn run(&mut self, name: &str, args: &str) -> String {
        let seen = self.shot;
        let command =
            format!(r#"{{"name":"{name}","by":"pe_me","seenShot":"{seen}","args":{{{args}}}}}"#);
        let said = self.engine.run(&command);
        assert!(said.starts_with(r#"{"changed""#), "{command}: {said}");
        said
    }

    fn set(&mut self, args: &str) {
        let of = format!(r#""camera":"{}",{args}"#, self.camera);
        self.run("camera.setExposure", &of);
    }

    fn picture(&mut self, n: i64) -> Picture {
        let frames = FilmFrames::of(&self.engine.project, self.film).unwrap();
        let project = self.engine.project.clone();
        let mut is = evaluate_film(&project, &frames, n, 0.0).unwrap();
        self.engine.ready(&mut is.at, true);
        let picture = self.engine.picture_of(&is.at.moment, 320, 180);
        pollster::block_on(picture).unwrap().0
    }

    fn meter(&mut self, n: i64, rest: &str) -> Json {
        let film = self.film;
        let said = pollster::block_on(self.engine.ask_drawn(&format!(
            r#"{{"name":"view.meter","args":{{"film":"{film}","n":{n},"size":[320,180]{rest}}}}}"#
        )));
        let said = said.unwrap();
        Json::read(&said, 1).unwrap_or_else(|why| panic!("{why:?} {said}"))
    }

    fn exposure(&mut self, t: i64) -> Json {
        let (camera, shot) = (self.camera, self.shot);
        let ask = format!(
            r#"{{"name":"camera.exposure","args":{{"camera":"{camera}","t":{t},"shot":"{shot}"}}}}"#
        );
        Json::read(&self.engine.ask(&ask), 1).unwrap()
    }
}

fn number(json: &Json, name: &str) -> f64 {
    json.get(name).unwrap().clone().to().unwrap()
}

/// How far the colours of two pictures are apart at most.
fn apart(a: &Picture, b: &Picture) -> u8 {
    let all = a.rgba.iter().zip(&b.rgba);
    all.map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

#[test]
fn as_long_as_it_keeps_the_brightness_nothing_else_changes_it() {
    let Some(mut stage) = stage() else { return };
    let first = stage.picture(0);
    for aperture in [1.2, 2.0, 2.8, 5.6, 11.0, 22.0] {
        stage.set(&format!(r#""aperture":{aperture}"#));
        assert!(apart(&first, &stage.picture(0)) <= 1, "f/{aperture}");
    }
    stage.set(r#""aperture":1.2,"shutter":360,"iso":6400"#);
    assert!(apart(&first, &stage.picture(0)) <= 1);
    // With keys the filter is another one at every moment.
    let camera = stage.camera;
    let new = r#""take":"tk_01kdvdna1te00800000000000t","layer":"ly_01kdvdna1te00800000000000t""#;
    for (t, v) in [(0, 1.4), (1_411_200_000_i64, 16.0)] {
        let field = "body.exposure.aperture";
        let args = format!(r#""of":"{camera}","field":"{field}","t":{t},"v":{v},{new}"#);
        stage.run("motion.setValueKey", &args);
    }
    for n in [0, 7, 24, 31, 47] {
        assert!(apart(&first, &stage.picture(n)) <= 1, "frame {n}");
    }
    let filters = [0, 705_600_000, 1_300_000_000].map(|t| number(&stage.exposure(t), "filter"));
    assert!(filters[0] > filters[1] + 1.0 && filters[1] > filters[2] + 1.0);

    // Whoever does not keep it any more sees no difference at that moment.
    stage.set(r#""keep":false,"t":705600000"#);
    assert!(apart(&first, &stage.picture(24)) <= 1);
    assert!(apart(&first, &stage.picture(0)) > 40);
}

/// The filter that is shown is the one that it begins with, and nobody sees that it was not said.
#[test]
fn a_filter_changes_from_what_it_was() {
    let Some(mut stage) = stage() else { return };
    let first = stage.picture(0);
    let filter = number(&stage.exposure(0), "filter");
    assert!(filter > 1.0, "{filter}");
    let camera = stage.camera;
    let new = r#""take":"tk_01kdvdna1te00800000000000t","layer":"ly_01kdvdna1te00800000000000t""#;
    let of = format!(r#""of":"{camera}","field":"body.exposure.filter",{new}"#);
    stage.run("motion.setValueKey", &format!(r#"{of},"t":0"#));
    assert!(apart(&first, &stage.picture(0)) <= 1);
    stage.set(r#""filter":9,"t":705600000"#);
    assert!((number(&stage.exposure(0), "filter") - filter).abs() < 1e-9);
    assert!((number(&stage.exposure(705_600_000), "filter") - 9.0).abs() < 1e-9);
    assert!(apart(&first, &stage.picture(0)) <= 1);
}

/// Every stop is twice the light, whatever takes it, and the meter says what is in the picture.
#[test]
fn a_stop_is_twice_the_light_and_the_meter_says_how_much_there_is() {
    let Some(mut stage) = stage() else { return };
    let scene = *stage.engine.project.scenes.keys().next().unwrap();
    let sky = r#"{"kind":"color","color":{"space":"srgb","v":[0.1,0.2,0.3]}}"#;
    stage.run("scene.setSky", &format!(r#""scene":"{scene}","sky":{sky}"#));
    stage.set(r#""keep":false,"brighter":-2"#);
    let mut last = number(&stage.meter(0, ""), "average");
    for args in [
        r#""shutter":90"#,
        r#""iso":400"#,
        r#""filter":10.444183844938358"#,
        r#""aperture":3.95979797464467"#,
        r#""brighter":-3"#,
    ] {
        stage.set(args);
        let now = number(&stage.meter(0, ""), "average");
        assert!((last / now - 2.0).abs() < 0.01, "{args}: {last} {now}");
        last = now;
    }

    // What the picture itself says, worked out from its colours, which are those of the light then.
    let film = stage.film;
    let plain = format!(r#""film":"{film}","transform":"plain","compress":false"#);
    stage.run("film.setGrade", &plain);
    stage.set(r#""brighter":1.7"#);
    let picture = stage.picture(0);
    let (all, part) = (
        stage.meter(0, ""),
        stage.meter(0, r#","box":[0.4,0.6,0.6,0.7]"#),
    );
    let light = |from: [u32; 2], to: [u32; 2]| {
        let (mut sum, mut count) = (0.0, 0.0);
        for y in from[1]..to[1] {
            for x in from[0]..to[0] {
                let at = ((y * 320 + x) * 4) as usize;
                let is = [0, 1, 2].map(|i| f64::from(picture.rgba[at + i]) / 255.0);
                let [r, g, b] = Space::Srgb.to_acescg(is);
                sum += 0.272_228_7 * r + 0.674_081_8 * g + 0.053_689_5 * b;
                count += 1.0;
            }
        }
        sum / count
    };
    let own = light([128, 108], [192, 126]);
    let said = number(&part, "average");
    assert!((own / said - 1.0).abs() < 0.01, "{own} {said}");
    let stops = number(&part, "stops");
    assert!((stops - (said / 0.18).log2()).abs() < 1e-9);
    let lit = [&all, &part].map(|is| number(is, "lit"));
    assert!(lit[0] < 1.0 && lit[1] == 1.0, "{lit:?}");
    assert!(number(&part, "over") == 0.0);

    // Much too bright: then there is hardly anything to be seen.
    stage.set(r#""brighter":9"#);
    let picture = stage.picture(0);
    let white = picture.rgba.as_chunks::<4>().0.iter();
    let white = white.filter(|is| is[..3].iter().all(|x| *x >= 254)).count();
    let over = number(&stage.meter(0, ""), "over") * 320.0 * 180.0;
    assert!(
        over > 10_000.0 && over.round() <= white as f64,
        "{over} {white}"
    );
}

/// The scene says how bright it is, for all cameras that keep to it.
#[test]
fn a_scene_is_as_bright_as_somebody_says() {
    let Some(mut stage) = stage() else { return };
    let day = number(&stage.meter(0, ""), "average");
    let scene = *stage.engine.project.scenes.keys().next().unwrap();
    let to = |stage: &mut Stage, ev: &str| {
        stage.run("scene.setExposure", &format!(r#""scene":"{scene}"{ev}"#));
        (
            number(&stage.meter(0, ""), "average"),
            number(&stage.exposure(0), "ev"),
        )
    };
    let (dark, ev) = to(&mut stage, r#","ev":17"#);
    assert!(
        (day / dark - 4.0).abs() < 0.01 && ev == 17.0,
        "{day} {dark}"
    );
    assert_eq!(to(&mut stage, ""), (day, 15.0));
    // There is always a picture, also at both ends.
    for ev in [r#","ev":60"#, r#","ev":-60"#] {
        assert!(to(&mut stage, ev).0.is_finite());
    }
}

/// Whoever chooses a color gets that color, however bright the light in front of it is.
#[test]
fn a_color_behind_everything_stays_as_it_was_chosen() {
    let Some(mut stage) = stage() else { return };
    let scene = *stage.engine.project.scenes.keys().next().unwrap();
    let color = r#"{"kind":"color","color":{"space":"srgb","v":[0.05,0.2,0.8]}}"#;
    stage.run(
        "scene.setSky",
        &format!(r#""scene":"{scene}","sky":{color}"#),
    );
    let mut lit = Vec::new();
    for brighter in [0, 2, -2] {
        stage.set(&format!(r#""brighter":{brighter}"#));
        let picture = stage.picture(0);
        assert_eq!(picture.rgba[..3], [13, 51, 204], "{brighter}");
        lit.push(
            picture
                .rgba
                .iter()
                .step_by(4)
                .map(|x| u64::from(*x))
                .sum::<u64>(),
        );
    }
    assert!(lit[1] > lit[0] && lit[2] < lit[0], "{lit:?}");
}

/// The same for a fog, in front of a sky as well as in front of another color. As much of that is
/// left as the fog lets through, and at an edge nothing gets darker or brighter than both.
#[test]
fn a_fog_has_just_the_color_that_was_chosen() {
    let Some(mut stage) = stage() else { return };
    let scene = *stage.engine.project.scenes.keys().next().unwrap();
    let fog = |more: &str| {
        let color = r#""color":{"space":"srgb","v":[0.8,0.2,0.1]}"#;
        format!(r#""scene":"{scene}",{color},{more}"#)
    };
    let red = [204, 51, 26, 255];
    let all = |stage: &mut Stage| {
        let picture = stage.picture(0);
        picture.rgba.as_chunks::<4>().0.to_vec()
    };
    for sky in [
        r#"{"kind":"hour"}"#,
        r#"{"kind":"color","color":{"space":"srgb","v":[0.2,0.6,0.3]}}"#,
        r#"{"kind":"day"}"#,
    ] {
        stage.run("scene.setSky", &format!(r#""scene":"{scene}","sky":{sky}"#));
        stage.run(
            "scene.setFog",
            &fog(r#""density":10,"falloff":null,"max":1"#),
        );
        for brighter in [0, 3, -3] {
            stage.set(&format!(r#""brighter":{brighter}"#));
            let is = all(&mut stage);
            assert!(is.iter().all(|point| *point == red), "{sky} {brighter}");
        }
        stage.set(r#""brighter":0"#);
    }
    stage.run(
        "scene.setSky",
        &format!(
            r#""scene":"{scene}","sky":{}"#,
            r#"{"kind":"color","color":{"space":"srgb","v":[0.2,0.6,0.3]}}"#
        ),
    );
    // Half of the color behind is left, and things are there as well.
    stage.run("scene.setFog", &fog(r#""max":0.5"#));
    let is = all(&mut stage);
    let half = [(51 + 204) / 2, (153 + 51) / 2, (77 + 26) / 2];
    let near = |is: &[u8; 4]| (0..3).all(|i| (i32::from(is[i]) - half[i]).abs() <= 1);
    assert!(near(&is[0]), "{:?} {half:?}", is[0]);
    let others = is.iter().filter(|is| !near(is)).count();
    assert!(others > 1000 && others < is.len() * 3 / 4, "{others}");

    // The meter counts what is seen, as much as it is seen, and not the color of the fog.
    stage.run("scene.deleteFog", &format!(r#""scene":"{scene}""#));
    let near = stage.meter(0, "");
    let lies = r#""density":0.1,"falloff":null,"max":1,"dims":0"#;
    stage.run("scene.setFog", &fog(lies));
    let is = stage.meter(0, "");
    assert!(number(&is, "lit") < number(&near, "lit") * 0.9, "{is:?}");
    stage.run("scene.setFog", &fog(r#""density":10"#));
    let none = stage.meter(0, "");
    assert!(number(&none, "lit") < 0.001, "{none:?}");
    stage.run("scene.setFog", &fog(r#""density":0.02,"falloff":3"#));

    // What stands in half of a fog is half of it and half of that, whatever makes the colors.
    let film = stage.film;
    for transform in ["plain", "aces2", "agx"] {
        let grade = format!(r#""film":"{film}","transform":"{transform}""#);
        stage.run("film.setGrade", &grade);
        stage.run("scene.deleteFog", &format!(r#""scene":"{scene}""#));
        let bare = all(&mut stage);
        let lies = r#""density":10,"falloff":null,"max":0.5,"dims":0"#;
        stage.run("scene.setFog", &format!(r#""scene":"{scene}",{lies}"#));
        let green = [51, 153, 77];
        for (is, bare) in all(&mut stage).iter().zip(bare) {
            let half = |i: usize| i32::from(bare[i]).midpoint(green[i]);
            let near = (0..3).all(|i| (i32::from(is[i]) - half(i)).abs() <= 1);
            assert!(near, "{transform} {is:?} {bare:?}");
        }
    }
}

/// Stripes are only for whoever makes it, and where all is white.
#[test]
fn what_is_too_bright_has_stripes_only_where_somebody_wants_them() {
    let Some(mut stage) = stage() else { return };
    stage.set(r#""keep":false,"brighter":4"#);
    let project = stage.engine.project.clone();
    let frames = FilmFrames::of(&project, stage.film).unwrap();
    let mut is = evaluate_film(&project, &frames, 0, 0.0).unwrap();
    stage.engine.ready(&mut is.at, true);
    let mut moment = is.at.moment;
    let draw = |engine: &mut Engine, moment: &Moment| {
        pollster::block_on(engine.picture_of(moment, 320, 180))
            .unwrap()
            .0
    };
    let plain = draw(&mut stage.engine, &moment);
    moment.finish.stripes = true;
    let striped = draw(&mut stage.engine, &moment);
    let (mut black, mut stays) = (0_u32, 0_u32);
    let both = plain
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(striped.rgba.as_chunks::<4>().0);
    for (a, b) in both {
        let is_white = a[..3].iter().all(|x| *x >= 254);
        if a == b {
            stays += u32::from(is_white);
        } else {
            assert!(is_white && b[..3] == [0; 3], "{a:?} {b:?}");
            black += 1;
        }
    }
    assert!(
        black > 1000 && black.abs_diff(stays) < black / 5,
        "{black} {stays}"
    );
}

/// How much is done for the screen says nothing about the film.
#[test]
fn the_meter_measures_what_files_have() {
    let Some(mut stage) = stage() else { return };
    let scene = *stage.engine.project.scenes.keys().next().unwrap();
    let corners = format!(r#""scene":"{scene}","amount":10,"reach":2"#);
    stage.run("scene.setCorners", &corners);
    let mut average = |quality: &str| {
        stage.engine.set_quality(quality).unwrap();
        let json = stage.meter(0, r#","box":[0.3,0.5,0.7,0.8]"#);
        number(&json, "average")
    };
    let plain = average(r#"{"files":{"samples":1,"ways":0},"small":{"samples":1,"ways":0}}"#);
    let good = average(r#"{"small":{"samples":4,"ways":4}}"#);
    assert_eq!(plain, good);
    let files = average(r#"{"files":{"samples":4,"ways":4},"small":{"samples":1,"ways":0}}"#);
    assert!(files < plain * 0.99, "{files} {plain}");
}
