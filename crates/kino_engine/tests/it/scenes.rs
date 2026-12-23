//! Scenes of a project, drawn.

use kino_engine::{
    Camera, Engine, FLICKS_PER_SECOND, FilmId, Picture, Place, PlacementId, SceneId, Time,
};

use crate::pictures::{compare, different_points, engine};
use crate::projects::two_shots;

const SCENE: &str = "sc_01kdvdna02e008000000000002";
const CAMERA: &str = "pl_01kdvdna0ce00800000000000c";
const OTHER_CAMERA: &str = "pl_01kdvdna0de00800000000000d";
const FILM: &str = "fi_01kdvdna01e008000000000001";

fn draw(engine: &mut Engine, camera: Option<&str>, halves: i64) -> Picture {
    let scene = SceneId::parse(SCENE).unwrap();
    let camera = camera.map(|id| PlacementId::parse(id).unwrap());
    let time = Time::from_flicks(halves * FLICKS_PER_SECOND / 2);
    let drawn = engine.picture_of_scene(scene, camera, time, 960, 540);
    let (picture, left_out) = pollster::block_on(drawn).unwrap();
    assert_eq!(left_out, []);
    picture
}

#[test]
fn a_scene_is_drawn_as_its_camera_sees_it() {
    let Some(mut engine) = engine() else { return };
    engine.open(&two_shots()).unwrap();
    let picture = draw(&mut engine, Some(CAMERA), 4);
    compare("two-shots", &picture, 100);
    let other = draw(&mut engine, Some(CAMERA), 0);
    assert!(different_points(&picture, &other) > 10_000);

    // Two seconds before, the box was not in the picture yet. So what is different now is the
    // box, and its middle is where the camera says.
    let camera = Camera {
        place: Place {
            at: [0.0, 2.2, 14.0],
            ..Place::default()
        },
        ..Camera::default()
    };
    let [x, y] = camera.point([0.0, 0.7, 2.0], 960.0 / 540.0).unwrap();
    let points = picture.rgba.iter().zip(&other.rgba).enumerate();
    let changed = points.filter(|(_, (a, b))| a.abs_diff(**b) > 5);
    let at: Vec<_> = changed.map(|(i, _)| [i / 4 % 960, i / 4 / 960]).collect();
    for (side, expected) in [x * 960.0, y * 540.0].into_iter().enumerate() {
        let [first, last] = [
            at.iter().min_by_key(|at| at[side]),
            at.iter().max_by_key(|at| at[side]),
        ]
        .map(|at| at.unwrap()[side] as f64);
        let middle = (first + last) / 2.0;
        assert!((middle - expected).abs() < 10.0, "{middle} {expected}");
    }
}

fn frame(engine: &mut Engine, n: i64) -> (Option<Picture>, String) {
    let film = FilmId::parse(FILM).unwrap();
    pollster::block_on(engine.picture_of_film(film, n, 960, 540)).unwrap()
}

#[test]
fn a_frame_of_a_film_is_its_shot_seen_by_its_camera() {
    let Some(mut engine) = engine() else { return };
    engine.open(&two_shots()).unwrap();
    let (last, said) = frame(&mut engine, 59);
    assert_eq!(
        said.trim_end(),
        r#"{"shot":"sh_01kdvdna0pe00800000000000p","k":59,"t":1734600000,"scene":"sc_01kdvdna02e008000000000002","nothing":null,"leftOut":[]}"#
    );
    let (first, said) = frame(&mut engine, 60);
    let begin = r#"{"shot":"sh_01kdvdna0qe00800000000000q","k":0,"t":1764000000,"#;
    assert!(said.starts_with(begin), "{said}");
    assert_eq!(first, Some(draw(&mut engine, Some(OTHER_CAMERA), 5)));
    assert_ne!(first, last);
    for n in [-1, 96] {
        assert_eq!(frame(&mut engine, n), (None, "null\n".into()));
    }
}

#[test]
fn a_shot_without_a_scene_is_one_color() {
    let Some(mut engine) = engine() else { return };
    let grey = [128; 3];
    for (kind, color, nothing) in [
        (
            r#""kind":"blank","content":{"color":{"space":"srgb","v":[0.5,0,0]}}"#,
            [128, 0, 0],
            "null",
        ),
        (r#""kind":"blank""#, [0; 3], "null"),
        (
            r#""kind":"blank","content":{"color":{"space":"?","v":[0.5,0,0]}}"#,
            grey,
            r#""this color cannot be read""#,
        ),
        (r#""kind":"live""#, grey, r#""this shot has no camera""#),
        (
            r#""kind":"panels""#,
            grey,
            r#""shots of the kind \"panels\" cannot be shown yet""#,
        ),
    ] {
        let mut files = two_shots();
        let shots = format!("films/{FILM}/shots.jsonl");
        let shot = r#"{"format":"shots/1"}
{"id":"sh_01kdvdna0pe00800000000000p","order":"a0","number":"1","length":1764000000,"#;
        files.insert(shots, format!("{shot}{kind}}}\n").into_bytes());
        engine.open(&files).unwrap();
        let (picture, said) = frame(&mut engine, 0);
        let expected = format!(r#""scene":null,"nothing":{nothing},"leftOut":[]}}"#);
        assert!(said.trim_end().ends_with(&expected), "{said}");
        for point in picture.unwrap().rgba.as_chunks::<4>().0 {
            let mut colors = point.iter().zip(color);
            let same = colors.all(|(is, wanted)| is.abs_diff(wanted) <= 1);
            assert!(same, "{kind} {point:?}");
        }
    }
}
