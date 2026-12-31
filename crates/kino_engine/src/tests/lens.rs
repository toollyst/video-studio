//! What lenses see: in numbers, in pictures of every ratio, and while the camera moves away.

use kino_document::{Is, Json};
use kino_evaluate::Kept;
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};

use crate::tests::here::World;

const CAMERA: usize = 3;
/// Full frame, that cut to 16:9, Super 35, and a large one.
const SENSORS: [[f64; 2]; 4] = [[36.0, 24.0], [36.0, 20.25], [27.99, 19.22], [36.7, 25.54]];
const LENSES: [f64; 12] = [
    8.0, 14.0, 18.0, 25.0, 35.0, 50.0, 75.0, 85.0, 100.0, 200.0, 400.0, 1000.0,
];

fn number(is: &Json) -> f64 {
    is.clone().to().unwrap()
}

/// What `camera.lens` says: the lens, the part of the sensor, and the three angles.
fn ask(world: &mut World, args: &str) -> (f64, Vec<f64>, Vec<f64>) {
    let said = world.ask("camera.lens", args);
    let list = |name: &str| {
        let Is::List(all) = &said.get(name).unwrap().is else {
            panic!("{args}")
        };
        all.iter().map(number).collect()
    };
    let lens = number(said.get("lens").unwrap());
    (lens, list("used"), list("angles"))
}

#[test]
fn every_lens_sees_as_much_as_the_formula_says() {
    let mut world = World::new();
    for [w, h] in SENSORS {
        for lens in LENSES {
            for aspect in [
                w / h,
                1.43,
                16.0 / 9.0,
                1.85,
                2.39,
                4.0 / 3.0,
                1.0,
                9.0 / 16.0,
            ] {
                let args = format!(r#"{{"sensor":[{w},{h}],"aspect":{aspect},"lens":{lens}}}"#);
                let (_, used, angles) = ask(&mut world, &args);
                // The largest part with this ratio.
                let wide = if aspect > w / h { w } else { h * aspect };
                let high = wide / aspect;
                assert!((used[0] - wide).abs() < 1e-6 && (used[1] - high).abs() < 1e-6);
                assert!(used[0] <= w && used[1] <= h * (1.0 + 1e-9));
                for (n, side) in [wide, high, wide.hypot(high)].into_iter().enumerate() {
                    // Another formula than the one that is tested: the angle between its edges.
                    let cross = side * lens;
                    let dot = lens * lens - side * side / 4.0;
                    let is = kino_math::atan2(cross, dot).to_degrees();
                    assert!(
                        (angles[n] - is).abs() < 0.01,
                        "{args}: {angles:?}, not {is}"
                    );
                    // And back again.
                    let of = ["across", "up", "corner"][n];
                    let args = format!(
                        r#"{{"sensor":[{w},{h}],"aspect":{aspect},"angle":{},"side":"{of}"}}"#,
                        angles[n]
                    );
                    let back = ask(&mut world, &args).0;
                    assert!((back / lens - 1.0).abs() < 1e-9, "{args}: {back}");
                }
            }
        }
    }
}

/// What makers of lenses write about a picture of 36 by 24 mm.
#[test]
fn lenses_see_what_is_printed_about_them() {
    let mut world = World::new();
    for (lens, printed) in [
        (14.0, [104.3, 81.2, 114.2]),
        (18.0, [90.0, 67.4, 100.5]),
        (24.0, [73.7, 53.1, 84.1]),
        (28.0, [65.5, 46.4, 75.4]),
        (35.0, [54.4, 37.8, 63.4]),
        (50.0, [39.6, 27.0, 46.8]),
        (85.0, [23.9, 16.1, 28.6]),
        (100.0, [20.4, 13.7, 24.4]),
        (135.0, [15.2, 10.2, 18.2]),
        (200.0, [10.3, 6.9, 12.3]),
    ] {
        let args = format!(r#"{{"sensor":[36,24],"aspect":1.5,"lens":{lens}}}"#);
        let (.., angles) = ask(&mut world, &args);
        for (is, printed) in angles.iter().zip(printed) {
            assert!((is - printed).abs() < 0.1, "{lens}: {angles:?}");
        }
    }
}

#[test]
fn it_says_what_no_lens_can_see() {
    let mut world = World::new();
    for (args, code) in [
        (r#""aspect":1,"lens":0"#, "outOfRange"),
        (r#""aspect":0,"lens":35"#, "outOfRange"),
        (r#""aspect":1,"angle":180"#, "outOfRange"),
        (r#""aspect":1"#, "badValue"),
        (r#""aspect":1,"lens":35,"angle":40"#, "badValue"),
        (r#""aspect":1,"angle":40,"side":"width""#, "badValue"),
    ] {
        let said = world.ask("camera.lens", &format!(r#"{{"sensor":[36,24],{args}}}"#));
        let refused = said.get("refused").unwrap_or_else(|| panic!("{args}"));
        assert_eq!(refused.get("code").unwrap().is.text(), Some(code), "{args}");
    }
}

/// A project from before keeps its pictures, whatever its ratio is.
#[test]
fn what_is_older_sees_all_of_the_width() {
    let mut world = World::new();
    let args = r#"{"sensor":[36,24],"aspect":0.5,"lens":35}"#;
    assert_eq!(ask(&mut world, args).1, [12.0, 24.0]);
    world.run("project.setCalc", r#"{"name":"lens","to":1}"#);
    assert_eq!(ask(&mut world, args).1, [36.0, 72.0]);
}

/// From 24 to 85 mm while it goes back just as far: what is in the middle stays as large.
#[test]
fn what_a_camera_looks_at_stays_as_large_while_everything_else_changes() {
    for steps in [
        vec![(0, 24.0), (2, 85.0)],
        vec![(0, 24.0), (3, 85.0), (4, 100.0)],
        vec![(1, 85.0), (3, 24.0), (2, 50.0)],
    ] {
        let mut world = World::new();
        let id = world.id(CAMERA);
        let target = [0.0, 1.0, 0.0];
        let near = 3.0;
        world.path(
            CAMERA,
            &[(Some(steps[0].0 * FLICKS_PER_SECOND), [0.0, 1.0, 9.0])],
        );
        let first = steps.iter().map(|(at, _)| *at).min().unwrap();
        let last = steps.iter().map(|(at, _)| *at).max().unwrap();
        for (at, lens) in steps.clone() {
            let far = near * lens / 24.0;
            let args = format!(
                r#"{{"camera":"{id}","p":[0,1,{far}],"q":[0,0,0,1],"lens":{lens},"t":{},"take":"tk_{at:026}","layer":"ly_{at:026}","point":"pt_{:026}","start":"pt_{:026}"}}"#,
                at * FLICKS_PER_SECOND,
                100 + at,
                200 + at
            );
            let said = world.run_in(None, "camera.aim", &args);
            assert!(said.get("refused").is_none(), "{args}: {said:?}");
        }
        let scene = world.project.placements[&id].0;
        let mut most: f64 = 0.0;
        let mut begun = None;
        for n in first * 24..=last * 24 {
            let t = Time::from_flicks(n * FLICKS_PER_SECOND / 24);
            let mut kept = Kept::default();
            let camera = kept.camera_at(&world.project, scene, id, t).unwrap();
            let far = length(subtract(camera.place.at, target));
            let size = camera.scale(1.0)[0] / far;
            let first = *begun.get_or_insert(size);
            most = most.max((size / first - 1.0).abs());
        }
        assert!(most < 0.005, "{steps:?}: {most}");
    }
}
