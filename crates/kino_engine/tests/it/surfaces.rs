//! What the surface of a thing is like, from the project to the picture.

use std::f64::consts::PI;

use kino_engine::{
    Camera, Files, Json, OPENPBR, Picture, Project, Quat, SceneId, Surface, Through, run_file,
};
use kino_math::{color::Space, cos, dot, sin, subtract, unit};

use crate::by_hand::Known;
use crate::pictures::{compare, engine};

const ALL: &str = include_str!("../../../../tests/values/every-material-value.json");
const EYE: &str = r#"{"p":[0,0,4]}"#;
const BALL: &str = r#"
set = scene.create {"name":"Scene 1"}
ball = entity.create {"name":"Ball","kind":"shape","body":{"shape":"ball","params":{"radius":1}}}
placement.drop {"scene":"$set","entity":"$ball","p":[0,0,0]}
sun = entity.create {"name":"Sun","kind":"light","body":{"shape":"sun","params":{"power":60000}}}
placement.drop {"scene":"$set","entity":"$sun","q":[-0.36,0.316,0.13,0.868]}
film = film.create {"name":"Film"}
film.setGrade {"film":"$film","transform":"plain"}
"#;

/// The ball with these values, 320 points wide.
fn drawn(engine: &mut kino_engine::Engine, values: &str) -> Picture {
    let lines = format!("{BALL}entity.setMaterial {{\"entity\":\"$ball\",\"values\":{values}}}");
    let files = run_file(&Files::new(), &lines).unwrap().files;
    engine.open(&files).unwrap();
    let scene: SceneId = *Project::open(&files)
        .unwrap()
        .0
        .scenes
        .keys()
        .next()
        .unwrap();
    let view = Through::View(kino_engine::view(EYE).unwrap());
    let picture = engine.picture_of_scene(scene, view, Default::default(), 320, 180);
    let (picture, left_out) = pollster::block_on(picture).unwrap();
    assert_eq!(left_out, []);
    picture
}

#[test]
fn a_ball_is_what_the_formulas_say() {
    let Some(mut engine) = engine() else { return };
    let mut known = Known::default();
    let mut camera = Camera::default();
    camera.place.at = [0.0, 0.0, 4.0];
    let toward = Quat([-0.36, 0.316, 0.13, 0.868])
        .unit()
        .unwrap()
        .turn([0.0, 0.0, 1.0]);
    let base = Space::Srgb.to_acescg([0.8, 0.2, 0.1]);
    let sky = Space::Linear.to_acescg([0.8, 0.9, 1.0]);
    for metalness in [0.0, 1.0] {
        let values = format!(
            r#"{{"base_color":{{"space":"srgb","v":[0.8,0.2,0.1]}},"specular_roughness":0.5,"base_metalness":{metalness}}}"#
        );
        let picture = drawn(&mut engine, &values);
        for n in 0..20 {
            // Points in rings around the middle, up to where it is seen at 75 degrees.
            let (far, way) = (0.05 + 0.044 * f64::from(n), f64::from(n) * 2.4);
            let [x, y] = [far * cos(way) / 320.0 * 180.0, far * sin(way)];
            let point = [160.0 * (1.0 + x * 0.6), 90.0 * (1.0 + y * 0.6)].map(f64::floor);
            let ray = camera.ray(
                [(point[0] + 0.5) / 320.0, (point[1] + 0.5) / 180.0],
                320.0 / 180.0,
            );
            let (_, ray) = ray.unwrap();
            let (b, c) = (dot([0.0, 0.0, 4.0], ray), 15.0);
            let inside = b * b - c;
            assert!(inside > 0.1, "it is on the ball");
            let n = [0, 1, 2].map(|i| [0.0, 0.0, 4.0][i] + ray[i] * (-b - inside.sqrt()));
            let v = unit(subtract([0.0; 3], ray)).unwrap();
            let light = [0, 1, 2].map(|i| {
                let is = Surface {
                    base_color: [base[i] as f32; 3],
                    metalness: metalness as f32,
                    roughness: 0.5,
                    ..Surface::default()
                };
                let is = is.numbers().map(f64::from);
                let lux = [60_000.0, 15_000.0 * sky[i]];
                known.light(&is, n, v, toward, lux.map(|x| x / PI / 39_321.6))
            });
            let wanted = Space::Srgb.from_acescg(light);
            let at = 4 * (point[1] as usize * 320 + point[0] as usize);
            for (is, wanted) in picture.rgba[at..].iter().zip(wanted) {
                let wanted = 255.0 * wanted.clamp(0.0, 1.0);
                assert!(
                    (f64::from(*is) - wanted).abs() <= 1.0,
                    "{is} {wanted} at {point:?}"
                );
            }
        }
    }
}

#[test]
fn what_is_said_to_be_drawn_is_drawn() {
    let Some(mut engine) = engine() else { return };
    let shiny = r#"{"coat_weight":1,"emission_luminance":5000"#;
    let before = drawn(&mut engine, &format!("{shiny}}}"));
    let all = Json::read(ALL, 1).unwrap();
    let mut seen = 0;
    for known in &OPENPBR {
        let mut value = String::new();
        all.get(known.name).unwrap().write_line(&mut value);
        // What changes with time is not drawn. This is what it is at one time.
        let value = match value.trim() {
            time if time.contains("\"keys\"") || time.contains("\"f\"") => "0.8",
            value => value,
        };
        let values = match known.name {
            "coat_weight" => r#"{"coat_weight":0.3,"emission_luminance":5000}"#.into(),
            "emission_luminance" => r#"{"coat_weight":1,"emission_luminance":9000}"#.into(),
            // Only what is more than half gone is not there.
            "geometry_opacity" => format!("{shiny},\"geometry_opacity\":0.4}}"),
            name => format!("{shiny},\"{name}\":{value}}}"),
        };
        let changed = drawn(&mut engine, &values) != before;
        assert_eq!(changed, known.drawn, "{}", known.name);
        seen += u32::from(changed);
    }
    assert_eq!(seen, 14);
}

/// What is only kept so far. The table of the project has no say here.
const NOT_YET: &str = "coat_color coat_roughness_anisotropy fuzz_color fuzz_roughness fuzz_weight \
    geometry_coat_normal geometry_coat_tangent geometry_normal geometry_tangent \
    geometry_thin_walled specular_color specular_roughness_anisotropy subsurface_color \
    subsurface_radius subsurface_radius_scale subsurface_scatter_anisotropy subsurface_weight \
    thin_film_ior thin_film_thickness thin_film_weight transmission_color transmission_depth \
    transmission_dispersion_abbe_number transmission_dispersion_scale transmission_scatter \
    transmission_scatter_anisotropy transmission_weight";

#[test]
fn what_is_written_and_not_drawn_is_said() {
    let Some(mut engine) = engine() else { return };
    let lines = format!(
        "{BALL}entity.setMaterial {{\"entity\":\"$ball\",\"values\":{}}}",
        ALL.replace('\n', "")
    );
    let mut files = run_file(&Files::new(), &lines).unwrap().files;
    let (name, bytes) = files
        .iter_mut()
        .find(|(_, bytes)| bytes.windows(9).any(|x| x == b"fuzz_colo"))
        .unwrap();
    let id = name["entities/".len()..]
        .trim_end_matches(".json")
        .to_string();
    // What only a file can have.
    let text = str::from_utf8(bytes).unwrap();
    let text = text.replacen("\"base_color\":", "\"base_colour\":1,\"base_color\":", 1);
    let text = text.replace("\"coat_ior\": 1.5", "\"coat_ior\":\"?\"");
    *bytes = text.into_bytes();
    engine.open(&files).unwrap();
    let mut wanted: Vec<_> = NOT_YET
        .split_whitespace()
        .map(|name| (name, "notYet"))
        .collect();
    assert_eq!(wanted.len(), 27);
    // One of them has keys, which are calculated, and one is an expression.
    wanted.push(("specular_roughness", "changes"));
    wanted.extend([("base_colour", "unknown"), ("coat_ior", "badValue")]);
    wanted.sort_unstable();
    let row =
        |(name, why)| format!(r#"{{"entity":"{id}","slot":"main","name":"{name}","why":"{why}"}}"#);
    let rows: Vec<String> = wanted.into_iter().map(row).collect();
    let wanted = format!(r#"{{"all":[{}]}}"#, rows.join(","));
    for args in ["{}".into(), format!(r#"{{"entity":"{id}"}}"#)] {
        let said = engine.ask(&format!(r#"{{"name":"material.notDrawn","args":{args}}}"#));
        assert_eq!(said.trim_end(), wanted);
    }
    // What is drawn does something, and what is only kept does nothing yet.
    let asleep = engine.ask(r#"{"name":"project.sleeping"}"#);
    for known in OPENPBR.iter().filter(|known| known.name != "coat_ior") {
        let there = asleep.contains(&format!("\"{}\"]", known.name));
        let is_expression = known.name == "specular_roughness";
        assert!(
            there != known.drawn || is_expression,
            "{} {asleep}",
            known.name
        );
    }
    let said = engine.ask(&format!(
        r#"{{"name":"material.values","args":{{"entity":"{id}"}}}}"#
    ));
    assert_eq!(said.matches("\"set\":true").count(), 41);
    // Whoever shows the values knows which are not of the kind that the row says.
    let bad = r#""value":"?","set":true,"drawn":true,"picture":true,"why":"badValue"}"#;
    assert_eq!(
        (said.matches(bad).count(), said.matches("\"why\":").count()),
        (1, 3)
    );
    let rough = r#"{"name":"specular_weight","kind":"number","unit":"","default":1,"min":0,"value":1.5,"set":true,"drawn":true,"picture":true}"#;
    let grey =
        r#""kind":"color","unit":"","default":{"space":"srgb","v":[0.735357,0.735357,0.735357]}"#;
    assert!(said.contains(rough) && said.contains(grey), "{said}");
}

#[test]
fn forty_balls_look_right() {
    let Some(mut engine) = engine() else { return };
    let files = run_file(
        &Files::new(),
        include_str!("../../../../tests/commands/surfaces.txt"),
    );
    let files = files.unwrap().files;
    engine.open(&files).unwrap();
    let project = Project::open(&files).unwrap().0;
    let frames = kino_engine::FilmFrames::of(&project, *project.films.keys().next().unwrap());
    let picture = engine.picture_of_film(&frames.unwrap(), 0, None, 960, 540);
    compare(
        "surfaces",
        &pollster::block_on(picture).unwrap().unwrap().0,
        // How much the surface turns within a point is up to the card, right at the edges.
        150,
    );
}
