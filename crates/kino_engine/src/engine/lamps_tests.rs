//! Lamps that are made, turned and changed over time are seen in the picture of the film.

use kino_document::Json;
use kino_evaluate::evaluate_film;
use kino_frame::Light;

use super::choose_tests::{drop, engine, open};
use super::*;

/// A plate, a ball, a lamp and a spotlight above them, and a camera, for two seconds.
fn film() -> String {
    let lamp = |name: &str, body: &str, p: &str| {
        format!(
            "{name}s = entity.create {{\"name\":\"{name}\",\"kind\":\"light\",\"body\":{body}}}\n\
             {name} = placement.drop {{\"scene\":\"$set\",\"entity\":\"${name}s\",{p}}}\n"
        )
    };
    drop("floor", [0.0; 3], "")
        + &drop("ball", [0.0, 1.0, 0.0], "")
        + "scene.setDaylight {\"scene\":\"$set\",\"daylight\":0}\n\
           scene.setExposure {\"scene\":\"$set\",\"ev\":7}\n\
           scene.setSky {\"scene\":\"$set\",\"sky\":{\"kind\":\"color\",\"color\":{\"space\":\"srgb\",\"v\":[0,0,0]}}}\n"
        + &lamp(
            "bulb",
            r#"{"shape":"point","params":{"power":3000,"temperature":2700}}"#,
            r#""p":[-2,2,1]"#,
        )
        + &lamp(
            "spot",
            r#"{"shape":"spot","params":{"power":2000}}"#,
            r#""p":[1,4,0],"q":[-0.7071067811865476,0,0,0.7071067811865476]"#,
        )
        + "cam = placement.drop {\"scene\":\"$set\",\"entity\":\"$a\",\"p\":[0,2,9]}\n\
           shot = shot.add {\"film\":\"$film\",\"scene\":\"$set\",\"camera\":\"$cam\",\"length\":1411200000}\n"
}

struct Stage {
    engine: Engine,
    film: FilmId,
    shot: ShotId,
}

impl Stage {
    fn new() -> Option<Self> {
        let mut engine = engine()?;
        open(&mut engine, &film());
        let (id, (film, _)) = engine.project.shots.iter().next().unwrap();
        let (film, shot) = (*film, *id);
        Some(Self { engine, film, shot })
    }

    fn try_to(&mut self, name: &str, args: &str) -> String {
        let seen = self.shot;
        self.engine.run(&format!(
            r#"{{"name":"{name}","by":"pe_me","seenShot":"{seen}","args":{{{args}}}}}"#
        ))
    }

    fn run(&mut self, name: &str, args: &str) {
        let said = self.try_to(name, args);
        assert!(said.starts_with(r#"{"changed""#), "{name} {args}: {said}");
    }

    fn named(&self, name: &str) -> (EntityId, PlacementId) {
        let project = &self.engine.project;
        let mut all = project.entities.values();
        let id = all.find(|is| is.name == name).unwrap().id;
        let mut all = project.placements.iter();
        (id, *all.find(|(_, (_, is))| is.entity == id).unwrap().0)
    }

    fn body(&mut self, name: &str, body: &str) {
        let of = format!(r#""entity":"{}","body":{body}"#, self.named(name).0);
        self.run("entity.setBody", &of);
    }

    fn moment(&mut self, n: i64) -> Moment {
        let frames = FilmFrames::of(&self.engine.project, self.film).unwrap();
        let project = self.engine.project.clone();
        let mut is = evaluate_film(&project, &frames, n, 0.0).unwrap();
        self.engine.ready(&mut is.at, true);
        is.at.moment
    }

    fn picture(&mut self, n: i64) -> Vec<u8> {
        let moment = self.moment(n);
        let picture = self.engine.picture_of(&moment, 160, 90);
        pollster::block_on(picture).unwrap().0.rgba
    }

    fn key(&mut self, name: &str, field: &str, t: i64, v: &str) {
        let own = self.named(name).1;
        let new =
            r#""take":"tk_01kdvdna1te00800000000000t","layer":"ly_01kdvdna1te00800000000000t""#;
        let args = format!(r#""of":"{own}","field":"body.params.{field}","t":{t},"v":{v},{new}"#);
        self.run("motion.setValueKey", &args);
    }
}

fn lamps(moment: &Moment) -> Vec<kino_frame::Lamp> {
    let all = moment.lights.iter();
    all.filter_map(|light| match light {
        Light::Lamp(lamp) => Some(*lamp),
        _ => None,
    })
    .collect()
}

#[test]
fn a_lamp_is_what_it_says_and_off_when_it_is_hidden() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let [bulb, spot] = lamps(&stage.moment(0))[..] else {
        panic!()
    };
    assert!((bulb.candela - 238.73).abs() < 0.01, "{bulb:?}");
    assert_eq!((bulb.at, bulb.cone), ([-2.0, 2.0, 1.0], None));
    // Warm, and of the brightness that it had without that.
    assert!(bulb.color[0] > 1.3 && bulb.color[2] < 0.4, "{bulb:?}");
    let cone = spot.cone.unwrap();
    assert!(cone.toward[1] < -0.999, "{cone:?}");
    // 2000 lumens in 45 degrees, of which the last third gets darker.
    assert!((4000.0..7000.0).contains(&spot.candela), "{spot:?}");

    let both = stage.picture(0);
    let (own, id) = stage.named("bulb");
    let show = |on: bool| format!(r#""placements":["{id}"],"picture":{on}"#);
    stage.run("placement.setShow", &show(false));
    assert_eq!(lamps(&stage.moment(0)).len(), 1);
    let one = stage.picture(0);
    assert!(one != both);
    stage.run("placement.setShow", &show(true));
    assert!(stage.picture(0) == both);

    // As a spotlight it keeps what both have, and as a sun only what a sun has.
    stage.body("bulb", r#"{"params":{"unit":"candela","reach":4}}"#);
    let candela = lamps(&stage.moment(0))[0];
    assert_eq!((candela.candela, candela.reach), (3000.0, Some(4.0)));
    stage.body("bulb", r#"{"shape":"spot"}"#);
    let is = lamps(&stage.moment(0))[0];
    assert_eq!((is.candela, is.reach), (3000.0, Some(4.0)));
    assert_eq!(is.color, bulb.color);
    assert!(is.cone.is_some());
    stage.body("bulb", r#"{"shape":"sun"}"#);
    let is = stage.moment(0);
    assert_eq!(lamps(&is).len(), 1);
    let mut suns = is.lights.iter();
    let sun = suns.find(|light| matches!(light, Light::Sun { .. }));
    let Some(Light::Sun { lux, color, .. }) = sun else {
        panic!()
    };
    assert_eq!((*lux, *color), (100_000.0, bulb.color));

    // What no light can be is refused.
    for (wrong, why) in [
        (r#"{"params":{"temperature":0}}"#, "more than 0 kelvins"),
        (r#"{"params":{"power":-1}}"#, "cannot be below 0"),
        (
            r#"{"shape":"spot","params":{"cone":181}}"#,
            "from 1 to 180 degrees",
        ),
        (r#"{"shape":"spot","params":{"soft":2}}"#, "from 0 to 1"),
        (
            r#"{"shape":"point","params":{"unit":"watt"}}"#,
            "lumen or candela",
        ),
        (r#"{"shape":"point","params":{"reach":0}}"#, "more than 0"),
        (r#"{"params":{"color":"red"}}"#, "cannot be read"),
        (r#"{"shape":"tube"}"#, "for a light point, spot, sun"),
    ] {
        let said = stage.try_to(
            "entity.setBody",
            &format!(r#""entity":"{own}","body":{wrong}"#),
        );
        let is = Json::read(&said, 1).unwrap();
        assert!(is.get("refused").is_some(), "{wrong}: {said}");
        assert!(said.contains(why), "{wrong}: {said}");
    }
    let own = stage.named("spot").1;
    let wide = format!(r#""of":"{own}","field":"body.params.cone","t":0,"v":181"#);
    let said = stage.try_to("motion.setValueKey", &wide);
    assert!(said.contains("from 1 to 180 degrees"), "{said}");
}

/// Whatever was looked at before, a frame is the same.
#[test]
fn lamps_that_change_over_time_are_the_same_wherever_one_comes_from() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    const END: i64 = 1_411_200_000;
    for (name, field, from, to) in [
        ("bulb", "power", "0", "6000"),
        ("bulb", "temperature", "1500", "9000"),
        (
            "spot",
            "color",
            r#"{"space":"srgb","v":[1,0,0]}"#,
            r#"{"space":"srgb","v":[0,0.2,1]}"#,
        ),
        ("spot", "cone", "10", "90"),
        ("spot", "soft", "0", "1"),
    ] {
        stage.key(name, field, 0, from);
        stage.key(name, field, END, to);
    }
    // It goes on and off.
    let own = stage.named("spot").1;
    for (n, on) in [(0, true), (20, false), (30, true)] {
        let t = n * 29_400_000;
        let new =
            r#""take":"tk_01kdvdna1te00800000000000t","layer":"ly_01kdvdna1te00800000000000t""#;
        let args = format!(r#""of":"{own}","field":"show.picture","t":{t},"v":{on},{new}"#);
        stage.run("motion.setValueKey", &args);
    }
    for (n, count) in [(0, 2), (19, 2), (20, 1), (29, 1), (30, 2)] {
        assert_eq!(lamps(&stage.moment(n)).len(), count, "{n}");
    }
    let own = stage.named("bulb").1;
    let way = format!(
        r#""placement":"{own}","t":{END},"p":[3,2,1],"take":"tk_01kdvdna1te00800000000000t","layer":"ly_01kdvdna1te00800000000000t","point":"pt_01kdvdna1te00800000000000t","start":"pt_01kdvdna1ve00800000000000v""#
    );
    stage.run("motion.setPointAt", &way);
    let played: Vec<_> = (0..48).map(|n| stage.picture(n)).collect();
    let moments: Vec<_> = (0..48)
        .map(|n| stage.moment(n).fingerprint([160, 90]))
        .collect();
    assert!(played.windows(2).all(|two| two[0] != two[1]));
    let mut n = 5;
    for _ in 0..100 {
        n = (n * 29 + 11) % 48;
        assert_eq!(
            stage.moment(n).fingerprint([160, 90]),
            moments[n as usize],
            "{n}"
        );
        assert!(stage.picture(n) == played[n as usize], "frame {n}");
    }
}

/// Each value has the unit it is typed in, and what is not there says so.
#[test]
fn what_changes_of_a_light_says_in_which_unit() {
    let Some(mut stage) = Stage::new() else {
        return;
    };
    let id = stage.named("spot").1;
    let ask = |stage: &mut Stage, name: &str, args: &str| {
        (stage.engine).ask(&format!(r#"{{"name":"{name}","args":{{{args}}}}}"#))
    };
    let units = |stage: &mut Stage| {
        let said = ask(stage, "value.overTime", &format!(r#""of":"{id}","t":0"#));
        let said = Json::read(&said, 1).unwrap();
        let all = said.get("all").and_then(|all| all.is.list()).unwrap();
        let text = |one: &Json, name| one.get(name).unwrap().is.text().unwrap().to_string();
        let all = (all.iter()).map(|one| (text(one, "field"), text(one, "unit")));
        let mut all: Vec<_> = (all.filter_map(|(field, unit)| {
            Some((field.strip_prefix("body.params.")?.to_string(), unit))
        }))
        .collect();
        all.sort();
        all.iter()
            .map(|(field, unit)| format!("{field} {unit}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let lamp = "color , cone °, power lumens, reach m, shadows , size m, soft , temperature K";
    let is = units(&mut stage);
    assert!(is.contains(lamp), "{is}");
    stage.body("spot", r#"{"params":{"unit":"candela"}}"#);
    let is = units(&mut stage);
    assert!(is.contains("power candela"), "{is}");

    // Without an end there is nothing to begin with.
    let key = format!(r#""of":"{id}","field":"body.params.reach","t":0"#);
    let said = stage.try_to("motion.setValueKey", &key);
    assert!(said.contains("that could change"), "{said}");
    stage.key("spot", "reach", 0, "4");
    assert_eq!(lamps(&stage.moment(0))[1].reach, Some(4.0));

    stage.body("spot", r#"{"shape":"sun"}"#);
    let is = units(&mut stage);
    assert!(
        is.contains("power lux") && is.contains("size °") && is.contains("temperature K"),
        "{is}"
    );

    // A part and a material that nobody has are not those that everybody has.
    let mut shapes = stage.engine.project.entities.values();
    let floor = shapes.find(|is| is.is_seen_as("main")).unwrap().id;
    for (name, args, why) in [
        ("entity.mesh", r#""part":"nope""#, "has no part"),
        (
            "material.values",
            r#""slot":"nope""#,
            "looks like a material",
        ),
    ] {
        let said = ask(&mut stage, name, &format!(r#""entity":"{floor}",{args}"#));
        assert!(said.contains(why), "{said}");
        let said = ask(&mut stage, name, &format!(r#""entity":"{floor}""#));
        assert!(!said.contains("refused"), "{said}");
    }
}
