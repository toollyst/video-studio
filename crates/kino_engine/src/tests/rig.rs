//! What is said about the levels under a camera, held against the picture.

use kino_commands::run_file;
use kino_document::{Files, Is, Json, PlacementId, Project};
use kino_evaluate::{FilmFrames, evaluate_film, evaluate_scene};
use kino_frame::Camera;
use kino_math::{FLICKS_PER_SECOND, Time, cos, length, sin, subtract};

use crate::tests::here::World;

const COMMANDS: &str = concat!(
    include_str!("../../../../tests/commands/two-shots.txt"),
    include_str!("../../../../tests/commands/keys.txt"),
    include_str!("../../../../tests/commands/rig.txt"),
);

fn world() -> World {
    let files = run_file(&Files::new(), COMMANDS).unwrap().files;
    let mut world = World::new();
    world.project = Project::open(&files).unwrap().0;
    world
}

fn number(of: &Json, name: &str) -> f64 {
    of.get(name).unwrap().clone().to().unwrap()
}

fn place(level: &Json) -> [f64; 3] {
    level.get("p").unwrap().clone().to().unwrap()
}

fn levels(said: &Json) -> &[Json] {
    match said.get("levels").map(|all| &all.is) {
        Some(Is::List(all)) => all,
        _ => panic!("{said:?}"),
    }
}

/// Where the camera looks when it is turned like this.
fn way(level: &Json) -> [f64; 3] {
    let [pan, tilt] = ["pan", "tilt"].map(|name| number(level, name).to_radians());
    [-sin(pan) * cos(tilt), sin(tilt), -cos(pan) * cos(tilt)]
}

fn near(a: [f64; 3], b: [f64; 3]) {
    assert!(length(subtract(a, b)) < 1e-6, "{a:?} {b:?}");
}

#[test]
fn what_is_said_about_a_camera_is_what_the_picture_shows() {
    let mut world = world();
    let (id, scene) = (world.id(3), *world.project.scenes.keys().next().unwrap());
    let ask = |world: &mut World, id: PlacementId, t: Time| {
        let args = format!(r#"{{"placement":"{id}","t":{}}}"#, t.flicks());
        world.ask("camera.explain", &args)
    };
    let mut lines = 0;
    for n in 0..50 {
        let t = Time::from_flicks(n * FLICKS_PER_SECOND / 12 + 77);
        let said = ask(&mut world, id, t);
        let camera = evaluate_scene(&world.project, scene, Some(id), t)
            .moment
            .camera;
        let all = levels(&said);
        assert_eq!(all.len(), 5);
        near(place(&all[4]), camera.place.at);
        near(way(&all[4]), camera.place.turn.columns()[2].map(|x| -x));
        let lens = number(&said, "lens");
        let Camera { focal_mm: seen, .. } = camera;
        assert!((lens - seen).abs() < 1e-9 && said.get("focus").unwrap().is == Is::Nothing);
        // An arm and what is put right say where it is, and a head and a hand where it looks.
        let p = [0, 1, 2, 3, 4].map(|level| place(&all[level]));
        assert!(p[1] == p[2] && p[2] == p[3] && p[0] != p[1] && p[3] != p[4]);
        assert!(way(&all[0]) == way(&all[1]) && way(&all[2]) != way(&all[3]));
        for level in all {
            let Some(Is::List(spans)) = level.get("spans").map(|all| &all.is) else {
                panic!()
            };
            for span in spans {
                let weight = number(span, "weight");
                assert!((0.0..=1.0).contains(&weight));
                lines += usize::from(weight > 0.0 && weight < 1.0);
            }
        }
    }
    assert!(lines > 20, "{lines}");

    // By the film, too: the first shot is taken by this camera.
    let film = *world.project.films.keys().next().unwrap();
    let frames = FilmFrames::of(&world.project, film).unwrap();
    for n in [0, 7, 31] {
        let t = frames.rate.start_of(n).flicks();
        let said = world.ask("camera.explain", &format!(r#"{{"film":"{film}","T":{t}}}"#));
        let is = evaluate_film(&world.project, &frames, n, 0.0).unwrap();
        near(place(&levels(&said)[4]), is.at.moment.camera.place.at);
        assert_eq!(
            said.get("t").unwrap().clone().to::<i64>().unwrap(),
            is.t.flicks()
        );
    }

    // One that is off is what is below it, and says so.
    let motion = world.project.motions.get_mut(&(scene, id)).unwrap();
    let layer = &mut motion.takes[0].layers[0];
    layer.rig.as_mut().unwrap().off = vec!["arm".into(), "hand".into()];
    let said = ask(&mut world, id, Time::from_flicks(FLICKS_PER_SECOND));
    let all = levels(&said);
    for off in [1, 3] {
        for name in ["p", "pan", "tilt", "roll"] {
            assert_eq!(all[off].get(name), all[off - 1].get(name), "{name}");
        }
        assert_eq!(all[off].get("why").unwrap().is.text(), Some("it is off"));
    }

    let ball = world.id(2);
    let said = ask(&mut world, ball, Time::default());
    let why = said.get("refused").unwrap().get("code").unwrap();
    assert_eq!(why.is.text(), Some("badValue"));
    let said = world.ask("camera.explain", &format!(r#"{{"placement":"{id}"}}"#));
    assert!(said.get("refused").is_some());
}

/// A hand that drags it changes where it stands, and gives it no path.
#[test]
fn a_camera_on_an_arm_goes_nowhere_without_a_path() {
    let two_shots = include_str!("../../../../tests/commands/two-shots.txt");
    let arm = r#"camera.setRig {"placement":"$wide","level":"arm","values":{"length":2},"take":"tk_00000000000000000000000009","layer":"ly_00000000000000000000000009"}"#;
    let files = run_file(&Files::new(), &format!("{two_shots}\n{arm}\n")).unwrap();
    let mut world = World::new();
    world.project = Project::open(&files.files).unwrap().0;
    let id = world.id(3).to_string();
    let said = world.ask("project.outline", "{}");
    let Some(Is::List(all)) = said.get("placements").map(|all| &all.is) else {
        panic!("{said:?}")
    };
    let ours = |one: &&Json| one.get("id").unwrap().is.text() == Some(&id);
    let camera = all.iter().find(ours).unwrap();
    let is = ["moves", "rig"].map(|name| camera.get(name).unwrap().is.clone());
    assert_eq!(is, [Is::Bool(false), Is::Bool(true)]);
}

#[test]
fn what_a_newer_program_puts_under_a_camera_stays_in_the_file() {
    let mut files = run_file(&Files::new(), COMMANDS).unwrap().files;
    for bytes in files.values_mut() {
        let text = String::from_utf8(bytes.clone()).unwrap();
        let text = text.replace(
            r#""kind":"shake""#,
            r#""kind":"drone","wind":{"b":1.0,"a":[]}"#,
        );
        let text = text.replace(r#""length":1.5"#, r#""bend":2,"length":1.5"#);
        *bytes = text.into_bytes();
    }
    let (mut project, remarks) = Project::open(&files).unwrap();
    assert!(remarks.is_empty(), "{remarks:?}");
    // The first time only the lines are laid out anew.
    let files = project.to_files();
    let all: String = files
        .values()
        .map(|is| String::from_utf8_lossy(is))
        .collect();
    let strange = [
        r#""kind": "drone""#,
        r#""wind": {"b":1.0,"a":[]}"#,
        r#""bend":2"#,
    ];
    assert!(strange.iter().all(|text| all.contains(text)));
    assert!(Project::open(&files).unwrap().0.to_files() == files);
    let id = *project.placements.keys().nth(3).unwrap();
    let scene = project.placements[&id].0;
    let motion = project.motions.get_mut(&(scene, id)).unwrap();
    motion.takes[0].layers[0].rig.as_mut().unwrap().off = vec!["wings".into()];
    let is = evaluate_scene(&project, scene, Some(id), Time::default());
    let why: Vec<_> = is.left_out.iter().filter(|(of, _)| *of == id).collect();
    let why = format!("{why:?}");
    assert!(
        ["drone", "bend", "wings"]
            .iter()
            .all(|name| why.contains(name)),
        "{why}"
    );
}
