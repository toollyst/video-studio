//! New projects, skies and sets, drawn.

use kino_engine::{
    Engine, FLICKS_PER_SECOND, Files, Finish, Given, Picture, Project, SceneId, Time, Transform,
    new_project, run_file, set_of,
};

use kino_math::color::Space;

use crate::pictures::{different_points, engine};
use crate::projects::two_shots;
use crate::scenes::draw_frame;

const SEED: &str = "sd_01kdvdna01e008000000000001";

pub const SPACE: &str = include_str!("../../../../defaults/projects/3d.txt");
pub const FLAT: &str = include_str!("../../../../defaults/projects/flat.txt");

pub fn new(commands: &str, with: &str) -> Files {
    new_project(
        "New",
        SEED,
        commands,
        &format!("{{{with}}}"),
        Given::default(),
    )
    .unwrap()
}

/// Frame `n` of the only film. Nothing may be left out of it.
fn frame(engine: &mut Engine, files: &Files, n: i64) -> Picture {
    engine.open(files).unwrap();
    let film = *Project::open(files).unwrap().0.films.keys().next().unwrap();
    let (picture, said) = draw_frame(engine, files, film, n);
    assert!(said.contains(r#""nothing":null,"leftOut":[]"#), "{said}");
    picture.unwrap()
}

fn is_only(picture: &Picture, color: [u8; 3]) -> bool {
    let points = picture.rgba.as_chunks::<4>().0;
    let same = |point: &[u8; 4]| {
        point
            .iter()
            .zip(color)
            .all(|(is, wanted)| is.abs_diff(wanted) <= 1)
    };
    points.iter().all(same)
}

#[test]
fn a_new_project_shows_its_floor_below_the_sky() {
    let Some(mut engine) = engine() else { return };
    let files = new(SPACE, "");
    let picture = frame(&mut engine, &files, 0);
    let row = |y: usize| {
        let row = &picture.rgba.as_chunks::<4>().0[y * 960..][..960];
        assert!(
            row.iter()
                .all(|point| point.iter().zip(row[0]).all(|(a, b)| a.abs_diff(b) <= 1))
        );
        [row[0][0], row[0][1], row[0][2]]
    };
    // A day in the colors of a new film.
    let day = Space::Srgb.to_acescg([137.0, 170.0, 203.0].map(|x| x / 255.0));
    let aces2 = Finish {
        transform: Transform::Aces2,
        ..Finish::default()
    };
    let day = kino_finish::finish(day, &aces2);
    for (is, wanted) in row(0).into_iter().zip(day) {
        assert!(
            (f64::from(is) - 255.0 * wanted).abs() <= 1.0,
            "{is} {day:?}"
        );
    }
    let [r, g, b] = row(539);
    assert!(
        b.abs_diff(r) <= 12 && g.abs_diff(r) <= 12 && r != row(0)[0],
        "the floor is grey: {r} {g} {b}"
    );
    assert!(
        engine
            .ask(r#"{"name":"project.outline"}"#)
            .contains(r#""sky":"day""#)
    );
    let undo = engine.run(r#"{"name":"history.undo","by":"pe_me"}"#);
    assert_eq!(
        undo.trim_end(),
        r#"{"changed":[],"undo":false,"redo":false,"problems":0}"#
    );

    // The sun stands where the light comes from when there is none.
    let project = Project::open(&files).unwrap().0;
    let sun = project
        .entities
        .values()
        .find(|entity| entity.kind() == "light")
        .unwrap()
        .id;
    let sun = project
        .placements
        .values()
        .find(|(_, one)| one.entity == sun)
        .unwrap();
    let (scene, sun) = (sun.0, &sun.1);
    let without = format!(r#"placement.delete {{"placement":"{}"}}"#, sun.id);
    let without = run_file(&files, &without).unwrap().files;
    assert_eq!(
        different_points(&picture, &frame(&mut engine, &without, 0)),
        0
    );
    let low = format!(
        r#"placement.rotate {{"placement":"{}","q":[0,0,0,1]}}"#,
        sun.id
    );
    let low = run_file(&files, &low).unwrap().files;
    assert!(different_points(&picture, &frame(&mut engine, &low, 0)) > 100_000);
    let two = format!(
        r#"placement.drop {{"scene":"{scene}","entity":"{}"}}"#,
        sun.entity
    );
    engine.open(&run_file(&files, &two).unwrap().files).unwrap();
    let drawn = engine.picture_of_scene(scene, None, Time::default(), 96, 54);
    let (_, left_out) = pollster::block_on(drawn).unwrap();
    assert_eq!(left_out, []);
}

#[test]
fn a_flat_project_is_one_color() {
    let Some(mut engine) = engine() else { return };
    for (color, wanted) in [(r#""color":[0.2,0.4,0.6]"#, [51, 102, 153]), ("", [0; 3])] {
        let files = new(FLAT, color);
        for n in [0, 239] {
            assert!(is_only(&frame(&mut engine, &files, n), wanted), "{color}");
        }
        assert!(
            engine
                .ask(r#"{"name":"project.outline"}"#)
                .contains(r#""sky":"color""#)
        );
    }
}

#[test]
fn only_a_color_takes_the_place_of_the_day() {
    let Some(mut engine) = engine() else { return };
    let with = |sky: &str| {
        let mut files = two_shots();
        let path = "scenes/sc_01kdvdna02e008000000000002/scene.json";
        let scene = files.get_mut(path).unwrap();
        let text = String::from_utf8(scene.clone()).unwrap();
        *scene = text.replacen('{', &format!("{{{sky}"), 1).into_bytes();
        let files = Project::open(&files).unwrap().0.to_files();
        assert!(Project::open(&files).unwrap().0.to_files() == files);
        files
    };
    let day = frame(&mut engine, &two_shots(), 30);
    for sky in [
        "",
        r#""sky":{"kind":"day"},"#,
        r#""sky":{"kind":"dusk","color":1.0},"#,
    ] {
        assert!(frame(&mut engine, &with(sky), 30) == day, "{sky}");
    }
    let odd = frame(
        &mut engine,
        &with(r#""sky":{"kind":"color","color":{"space":"?"}},"#),
        30,
    );
    assert!(odd.rgba[..3].iter().all(|x| x.abs_diff(128) <= 1));
    // What stands in front of it is lit as before.
    let points = day
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(odd.rgba.as_chunks::<4>().0);
    let other: Vec<_> = points.filter(|(day, odd)| day != odd).collect();
    assert!(other.len() > 100_000 && other.len() < 960 * 540);
}

#[test]
fn a_scene_looks_the_same_after_it_was_a_set() {
    let Some(mut engine) = engine() else { return };
    let set = set_of(&two_shots(), "001").unwrap();
    assert_eq!(set_of(&two_shots(), "Scene 1").unwrap(), set);
    let text = format!(
        "film = film.create {{\"name\":\"Film\"}}
film.setGrade {{\"film\":\"$film\",\"transform\":\"plain\"}}
to = scene.create {{\"name\":\"Empty\"}}\nscene.applySet {{\"scene\":\"$to\",\"set\":{}}}",
        set.text.replace('\n', " ")
    );
    let files = run_file(&Files::new(), &text).unwrap().files;
    let mut look = |files: &Files, camera: &str, quarters: i64| {
        let project = Project::open(files).unwrap().0;
        let scene: SceneId = *project.scenes.keys().next().unwrap();
        let name = |entity| project.entities[&entity].name.as_str();
        let camera = project
            .placements
            .values()
            .find(|(_, one)| name(one.entity) == camera);
        let time = Time::from_flicks(quarters * FLICKS_PER_SECOND / 4);
        engine.open(files).unwrap();
        let drawn = engine.picture_of_scene(scene, Some(camera.unwrap().1.id), time, 960, 540);
        pollster::block_on(drawn).unwrap()
    };
    for camera in ["Camera A", "Camera B"] {
        for quarters in [0, 5, 10] {
            let (before, after) = (
                look(&two_shots(), camera, quarters),
                look(&files, camera, quarters),
            );
            assert!(
                before.0 == after.0 && after.1.is_empty(),
                "{camera} {quarters}"
            );
        }
    }
}
