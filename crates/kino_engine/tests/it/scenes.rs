//! Scenes of a project, drawn.

use kino_engine::{Camera, Engine, FLICKS_PER_SECOND, Picture, Place, PlacementId, SceneId, Time};

use crate::pictures::{compare, different_points, engine};
use crate::projects::two_shots;

const SCENE: &str = "sc_01kdvdna02e008000000000002";
const CAMERA: &str = "pl_01kdvdna0ce00800000000000c";

fn draw(engine: &mut Engine, camera: Option<&str>, seconds: i64) -> Picture {
    let scene = SceneId::parse(SCENE).unwrap();
    let camera = camera.map(|id| PlacementId::parse(id).unwrap());
    let time = Time::from_flicks(seconds * FLICKS_PER_SECOND);
    let drawn = engine.picture_of_scene(scene, camera, time, 960, 540);
    let (picture, left_out) = pollster::block_on(drawn).unwrap();
    assert_eq!(left_out, []);
    picture
}

#[test]
fn a_scene_is_drawn_as_its_camera_sees_it() {
    let Some(mut engine) = engine() else { return };
    engine.open(&two_shots()).unwrap();
    let picture = draw(&mut engine, Some(CAMERA), 2);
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
