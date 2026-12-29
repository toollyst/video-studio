//! That no picture on a surface is looked up finer than was thought, and not much coarser.

use std::sync::Arc;

use kino_frame::{
    Camera, Flat, Maps, MeshKey, Moment, PictureKey, PictureKind, PictureShape, Place, Repeat,
    Slot, Take,
};
use kino_math::{Mat3, Quat, log2, pow};
use kino_mesh::{ball, block, plane};

use crate::by_hand::Dice;
use crate::tests::{Scene, boxes};
use crate::{Levels, Needs};

const KEY: PictureKey = PictureKey(7);

/// Gives the card a picture in which every point is another one. The rows of the levels from
/// `from` on.
fn noise(scene: &mut Scene, shape: PictureShape, from: u32) {
    for level in from..shape.levels() {
        let [width, height] = shape.level(level);
        let point = |i: u32| {
            let x = (i + 977 * level).wrapping_mul(2_654_435_761);
            [(x >> 8) as u8, (x >> 16) as u8, (x >> 24) as u8, 255]
        };
        let points: Vec<_> = (0..width * height).map(point).collect();
        assert!(scene.3.rows(&scene.0, KEY, level, 0, points.as_flattened()));
    }
}

fn shape(size: [u32; 2]) -> PictureShape {
    PictureShape {
        size,
        kind: PictureKind::Flat8,
        space: None,
    }
}

fn maps(from: [[f32; 3]; 2], sides: bool) -> Option<Arc<Maps>> {
    let take = Take {
        slot: Slot::BaseColor,
        instead: [0.8; 3],
        picture: 0,
        from,
        channel: Take::ALL,
        sides,
        green_down: false,
    };
    Some(Arc::new(Maps {
        pictures: vec![(KEY, Repeat::Repeat)],
        takes: vec![take],
    }))
}

/// One thing in front of a camera that has pictures.
fn one(place: Place, maps: Option<Arc<Maps>>) -> Moment {
    let mut moment = boxes();
    moment.things.truncate(1);
    (moment.things[0].place, moment.things[0].maps) = (place, maps);
    moment
}

/// What is on the card finer than what is needed changes no point of a picture. Only the few
/// pieces of a shape on which a picture is stretched most, as at the poles of a ball, are not
/// asked, and there a card may take a point from a level that is finer.
#[test]
fn nothing_is_looked_up_that_was_not_needed() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut dice = Dice(11);
    for (key, mesh) in (2..).zip([block([0.7; 3]), plane([1.4, 0.9]), ball(0.5, 32, 16)]) {
        assert!(scene.1.put(&scene.0, MeshKey(key), &mesh));
    }
    let (mut coarser, mut unseen, mut others) = (0, 0, 0);
    for n in 0..120 {
        let sizes = [[512, 512], [1024, 256], [128, 512]];
        let shape = shape(sizes[n % 3]);
        scene.3.start(&scene.0, KEY, shape, 0);
        noise(&mut scene, shape, 0);
        let mut between = |low: f64, high: f64| dice.between(low, high);
        let far = pow(2.0, between(-1.0, 5.0));
        let ways = [0; 3].map(|_| between(-1.0, 1.0));
        let turn = Quat::about([ways[0], ways[1], ways[2] + 1.5], between(0.0, 6.0));
        let turned = turn.and_then(Quat::to_mat3).unwrap();
        let [x, y, z] = [0; 3].map(|_| pow(2.0, between(-1.0, 1.0)) as f32);
        let place = Place {
            at: [between(-0.4, 0.4) * far, between(-0.4, 0.4) * far, -far],
            turn: turned * Mat3([[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, z]]),
        };
        let (many, aslant) = (pow(2.0, between(-1.0, 3.0)), between(-0.5, 0.5));
        let from =
            [[many, aslant, 0.1], [-aslant, many * 0.7, 0.3]].map(|row| row.map(|x| x as f32));
        let mut moment = one(place, maps(from, n % 5 == 0));
        moment.things[0].mesh = MeshKey(2 + n as u64 / 3 % 3);
        if n % 4 == 0 {
            moment.camera.flat = Some(Flat {
                across: far,
                toward: [0.0, 0.0, 1.0],
                first: 0.0,
                last: -100.0,
            });
        }
        scene.3.see(Levels::new());
        let (all, _) = scene.draw(&moment);
        let needs = Needs::of(&moment, [128, 128], &scene.1);
        let Some(level) = needs.level(KEY, &shape) else {
            moment.things.clear();
            assert!(scene.draw(&moment).0 == all, "{n}: it is in the picture");
            unseen += 1;
            continue;
        };
        scene.3.see(Levels::from([(KEY, level)]));
        let (is, _) = scene.draw(&moment);
        let here = is.iter().zip(&all).filter(|(a, b)| a != b).count();
        assert!(here < 3, "{n}: {here} from level {level} on");
        others += here;
        // The same when nothing else is there.
        scene.3.start(&scene.0, KEY, shape, level);
        assert_eq!(scene.3.first(KEY), Some(level));
        assert!(scene.draw(&moment).0 == is, "{n}");
        coarser += level;
    }
    assert!(others < 5, "{others}");
    // Or all of this would say nothing.
    assert!(coarser > 100 && unseen < 60, "{coarser} {unseen}");
}

/// Something flat that is seen from the front needs one level more than its points say.
#[test]
fn not_much_more_is_needed_than_is_seen() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let shape = shape([4096; 2]);
    assert!(scene.1.put(&scene.0, MeshKey(2), &block([1.0; 3])));
    let camera = Camera {
        sensor_mm: [36.0; 2],
        ..Camera::default()
    };
    for far in [2.0, 8.0, 40.0, 1000.0] {
        let place = Place {
            at: [0.0, 0.0, -far - 0.5],
            turn: Mat3::IDENTITY,
        };
        let mut moment = one(place, maps([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], false));
        moment.things[0].mesh = MeshKey(2);
        moment.camera = camera;
        let level = Needs::of(&moment, [1000, 1000], &scene.1).level(KEY, &shape);
        let points = 1000.0 * 35.0 / (36.0 * far);
        let exact = log2(4096.0 / points);
        let level = f64::from(level.unwrap());
        assert!(
            (exact - 3.0..=(exact - 1.0).max(0.0)).contains(&level),
            "{far}: {level} {exact}"
        );
    }
    // Behind the camera, and beside what it sees.
    for at in [[0.0, 0.0, 5.0], [30.0, 0.0, -5.0], [0.0, -9.0, -5.0]] {
        let turn = Mat3::IDENTITY;
        let mut moment = one(
            Place { at, turn },
            maps([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], false),
        );
        moment.things[0].mesh = MeshKey(2);
        moment.camera = camera;
        assert_eq!(Needs::of(&moment, [1000, 1000], &scene.1), Needs::default());
    }
}

/// What is there stays when there is room for more or for less, and the ledger knows it.
#[test]
fn a_picture_gets_larger_and_smaller_and_keeps_what_it_has() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let shape = shape([256, 64]);
    let place = boxes().things[1].place;
    let moment = one(place, maps([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], false));
    scene.3.start(&scene.0, KEY, shape, 0);
    noise(&mut scene, shape, 0);
    let (all, _) = scene.draw(&moment);
    assert_eq!(scene.3.bytes(), shape.bytes() as u64);

    scene.3.start(&scene.0, KEY, shape, 4);
    assert_eq!(
        (scene.3.first(KEY), scene.3.bytes()),
        (Some(4), shape.bytes_from(4))
    );
    let (small, _) = scene.draw(&moment);
    assert!(small != all);
    scene.3.start(&scene.0, KEY, shape, 0);
    // Until more comes it is as it was, and then from the first level on that is whole.
    assert_eq!(scene.3.first(KEY), Some(4));
    assert!(scene.draw(&moment).0 == small);
    noise(&mut scene, shape, 0);
    assert_eq!(scene.3.first(KEY), Some(0));
    assert!(scene.draw(&moment).0 == all);

    scene.3.keep(|_| false);
    assert_eq!((scene.3.bytes(), scene.3.first(KEY)), (0, None));
}
