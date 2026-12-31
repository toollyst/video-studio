//! What moves while a shutter is open, and what does not.

use kino_document::{Body, Json, Layer, ShotId, Span, Speed};
use kino_frame::{Opened, Place};
use kino_math::{FrameRate, Time, length, subtract};

use crate::Kept;
use crate::tests::stack::layers;
use crate::tests::{BALL, BOX, CAMERA, World};

const FRAME: i64 = 29_400_000;

/// Moves this thing along x with these keys: moments in frames, places, and how it goes on.
fn goes(world: &mut World, number: usize, keys: &[(f64, f64, &str)]) {
    let keys = keys.iter().map(|(t, x, shape)| {
        let t = (t * FRAME as f64) as i64;
        format!(r#"{{"t":{t},"v":{x:?},"shape":"{shape}"}}"#)
    });
    let keys = keys.collect::<Vec<_>>().join(",");
    let id = format!("ly_{:026}", 1);
    let axes = format!(r#"{{"x":{{"keys":[{keys}]}}}}"#);
    let layer = format!(r#"{{"id":"{id}","position":{{"axes":{axes}}}}}"#);
    let layer: Layer = Json::read(&layer, 1).unwrap().to().unwrap();
    layers(world, number, vec![layer]);
}

/// Somebody who films with a shutter that is open for so many frames, from so much of it before
/// each. All but these things stand still.
fn films(blur: f64, opens: f64) -> World {
    let mut world = World::new();
    world.0.motions.clear();
    for number in [CAMERA, CAMERA + 1] {
        let entity = world.placement(number).entity;
        let part = world
            .0
            .entities
            .get_mut(&entity)
            .unwrap()
            .parts
            .get_mut("main");
        let body = format!(r#"{{"exposure":{{"motionBlur":{blur:?},"opens":{opens:?}}}}}"#);
        part.unwrap().body = Body::of("camera", Json::read(&body, 1).unwrap()).unwrap();
    }
    world
}

fn shot_at(world: &World, k: i64) -> Option<Opened> {
    let id: ShotId = *world.0.shots.keys().next().unwrap();
    let rate = FrameRate::new(24, 1).unwrap();
    let is = Kept::default().evaluate_shot(&world.0, id, rate, k, 0.0);
    is.unwrap().at.moment.opened
}

/// From where to where this goes along x while the picture `k` is taken.
fn way(world: &World, k: i64) -> Option<[f64; 2]> {
    let opened = shot_at(world, k)?;
    let mut ways = opened.places.iter().flatten();
    let way = ways
        .next()
        .map(|way| way.each_ref().map(|is: &Place| is.at[0]));
    assert!(ways.next().is_none(), "{opened:?}");
    way
}

fn near(is: Option<[f64; 2]>, should: [f64; 2]) {
    let fine = is.is_some_and(|is| (0..2).all(|n| (is[n] - should[n]).abs() < 1e-6));
    assert!(fine, "{is:?}, not {should:?}");
}

#[test]
fn it_goes_as_far_as_it_does_while_the_shutter_is_open() {
    // A metre in each picture, and half of the time it is open.
    let line = [(0.0, 0.0, "line"), (96.0, 96.0, "line")];
    for (blur, opens, [from, to]) in [
        (1.0, -0.5, [-0.25, 0.25]),
        (1.0, 0.0, [0.0, 0.5]),
        (1.0, -1.0, [-0.5, 0.0]),
        (2.0, -0.5, [-0.5, 0.5]),
        (0.5, -0.2, [-0.05, 0.2]),
    ] {
        let mut world = films(blur, opens);
        goes(&mut world, BOX, &line);
        for k in [1, 7, 40] {
            near(way(&world, k), [k as f64 + from, k as f64 + to]);
        }
    }
    let mut world = films(0.0, -0.5);
    goes(&mut world, BOX, &line);
    assert_eq!(shot_at(&world, 7), None);
}

#[test]
fn nothing_moves_where_all_stands_still() {
    let mut world = films(1.0, -0.5);
    assert_eq!(shot_at(&world, 7), None);
    goes(&mut world, BOX, &[(0.0, 3.0, "line"), (96.0, 3.0, "line")]);
    assert_eq!(shot_at(&world, 7), None);
}

#[test]
fn what_jumps_is_not_on_the_way() {
    // It stands, is somewhere else at once, and stands there or goes on.
    let mut world = films(1.0, -0.5);
    goes(&mut world, BOX, &[(0.0, 0.0, "step"), (10.0, 50.0, "step")]);
    for k in 5..15 {
        assert_eq!(way(&world, k), None, "{k}");
    }
    goes(
        &mut world,
        BOX,
        &[
            (0.0, 0.0, "step"),
            (10.0, 50.0, "line"),
            (20.0, 60.0, "line"),
        ],
    );
    near(way(&world, 10), [50.0, 50.25]);
    near(way(&world, 11), [50.75, 51.25]);
    // One that is so far away soon because it is fast does not jump.
    goes(
        &mut world,
        BOX,
        &[
            (0.0, 0.0, "line"),
            (10.0, 100.0, "line"),
            (20.0, 100.0, "line"),
        ],
    );
    near(way(&world, 10), [97.5, 100.0]);
}

#[test]
fn a_shot_that_holds_a_moment_has_no_ways_in_it() {
    let mut world = films(1.0, -0.5);
    goes(&mut world, BOX, &[(0.0, 0.0, "line"), (96.0, 96.0, "line")]);
    let shot = &mut world.0.shots.values_mut().next().unwrap().1;
    let from = |k: i64, rate| Span {
        u: Time::from_flicks(k * FRAME),
        rate,
        ..Span::default()
    };
    // It stands from the tenth picture on, and goes half as fast from the twentieth.
    shot.time = vec![
        from(0, Speed(1, 1)),
        from(10, Speed(0, 1)),
        from(20, Speed(1, 2)),
    ];
    near(way(&world, 5), [4.75, 5.25]);
    for k in 11..20 {
        assert_eq!(shot_at(&world, k), None, "{k}");
    }
    near(way(&world, 25), [12.375, 12.625]);
}

#[test]
fn the_camera_goes_too_and_everything_keeps_its_place() {
    let mut world = films(1.0, -0.5);
    goes(
        &mut world,
        CAMERA,
        &[(0.0, 0.0, "line"), (96.0, 96.0, "line")],
    );
    let opened = shot_at(&world, 7).unwrap();
    assert!(opened.places.iter().all(Option::is_none), "{opened:?}");
    let x = opened.cameras.map(|camera| camera.place.at[0]);
    near(Some(x), [6.75, 7.25]);
    let far = length(subtract(
        opened.cameras[0].place.at,
        opened.cameras[1].place.at,
    ));
    assert!((far - 0.5).abs() < 1e-6);
}

#[test]
fn it_is_the_same_in_whatever_order_it_is_asked_for() {
    let mut world = films(1.0, -0.5);
    goes(
        &mut world,
        BOX,
        &[(0.0, 0.0, "line"), (30.0, 9.0, "step"), (40.0, 0.0, "line")],
    );
    goes(&mut world, BALL, &[(3.0, 0.0, "line"), (50.0, 9.0, "line")]);
    goes(
        &mut world,
        CAMERA,
        &[(20.0, 0.0, "line"), (60.0, 1.0, "line")],
    );
    let id: ShotId = *world.0.shots.keys().next().unwrap();
    let rate = FrameRate::new(24, 1).unwrap();
    let mut kept = Kept::default();
    for k in (0..60).chain((0..60).rev()).chain([7, 41, 7, 40, 39]) {
        let is = kept.evaluate_shot(&world.0, id, rate, k, 0.0).unwrap();
        let new = Kept::default().evaluate_shot(&world.0, id, rate, k, 0.0);
        assert_eq!(format!("{is:?}"), format!("{:?}", new.unwrap()), "{k}");
        assert!(is.at.moment.opened.is_some() || k < 3, "{k}");
    }
}
