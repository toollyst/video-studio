//! A photo of all around: it is seen where it was taken, and lights what is there from there.

use std::f64::consts::PI;

use kino_frame::{Behind, Light, Photo, PictureKey, PictureKind, PictureShape};
use kino_math::{cos, exp, sin, sqrt};

use crate::tests::Scene;
use crate::tests::around::{matte, mean, metal, off, plate_alone, sent, ways};

const SHAPE: PictureShape = PictureShape {
    size: [512, 256],
    kind: PictureKind::Light9e5,
    space: None,
};

/// Ahead and to its right it is bright, above it is so for a part, and below it is dark.
pub(crate) fn field([x, y, z]: [f64; 3]) -> f64 {
    let near = (x * 0.6 + y * 0.48 - z * 0.64 - 1.0) * 8.0;
    0.2 + 0.1 * y + 3.0 * exp(near)
}

/// Three times the same number as a card keeps it.
fn kept(light: f64) -> [u8; 4] {
    let light = light / f64::from(PictureShape::SKY);
    // The least exponent with which nine bits are enough.
    let parts = |up: u32| light * f64::from(1 << 24) / f64::from(1_u32 << up);
    let up = (0..31).find(|up| parts(*up) < 511.0).unwrap_or(31);
    let part = (parts(up).round() as u32).min(511);
    (part | part << 9 | part << 18 | up << 27).to_le_bytes()
}

/// Puts one on the card where this comes from each way in it.
pub(crate) fn put(scene: &mut Scene, key: PictureKey, light: impl Fn([f64; 3]) -> f64) {
    let [width, height] = SHAPE.size.map(|side| side as usize);
    let way = |at: usize| {
        let turn = ((at % width) as f64 + 0.5) / width as f64 * 2.0 * PI - PI;
        let high = PI / 2.0 - ((at / width) as f64 + 0.5) / height as f64 * PI;
        [sin(turn) * cos(high), sin(high), -cos(turn) * cos(high)]
    };
    let mut points: Vec<f64> = (0..width * height).map(|at| light(way(at))).collect();
    scene.3.start(&scene.0, key, SHAPE, 0);
    for level in 0..SHAPE.levels() {
        let bytes: Vec<_> = points.iter().flat_map(|light| kept(*light)).collect();
        assert!(scene.3.rows(&scene.0, key, level, 0, &bytes));
        let [wide, high] = SHAPE.level(level).map(|side| side as usize);
        let [half, less] = SHAPE.level(level + 1).map(|side| side as usize);
        let four = |at: usize| {
            let (x, y) = (at % half * 2, at / half * 2);
            let there = |x: usize, y: usize| points[y.min(high - 1) * wide + x.min(wide - 1)];
            (there(x, y) + there(x + 1, y) + there(x, y + 1) + there(x + 1, y + 1)) / 4.0
        };
        points = (0..half * less).map(four).collect();
    }
}

fn photo(key: u64, turn: f64) -> Photo {
    Photo {
        picture: PictureKey(key),
        turn,
        lux: 2.0,
    }
}

#[test]
fn each_way_is_seen_where_the_photo_has_it() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    put(&mut scene, PictureKey(1), field);
    let is = photo(1, 90.0);
    let near = |a: [f64; 3], b: [f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12);
    // What was ahead is to the right.
    assert!(near(is.in_world([0.0, 0.0, -1.0]), [1.0, 0.0, 0.0]));
    assert!(near(is.from_world([1.0, 0.0, 0.0]), [0.0, 0.0, -1.0]));
    for turn in [0.0, 90.0, -37.0] {
        let photo = photo(1, turn);
        let last = [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]];
        for way in ways(24).chain(last) {
            // The camera looks the other way than where the plate faces.
            let mut moment = plate_alone(way.map(|x| -x), matte());
            moment.things.clear();
            moment.background = Behind::Photo(photo);
            let wanted = 2.0 * field(photo.from_world(way));
            let is = sent(&mut scene, &mut moment, wanted);
            assert!(
                (is / wanted - 1.0).abs() < 0.02,
                "{turn} {way:?} {is} {wanted}"
            );
        }
    }
}

#[test]
fn a_photo_lights_from_where_it_is_bright() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    put(&mut scene, PictureKey(1), field);
    let mut all = Vec::new();
    for turn in [0.0, 120.0] {
        let photo = photo(1, turn);
        let light = |way| 2.0 * field(photo.from_world(way));
        for n in ways(12) {
            for (surface, wanted) in [
                (matte(), mean(light, n, |part| (sqrt(1.0 - part), 1.0))),
                (metal(0.0), light(n)),
            ] {
                let mut moment = plate_alone(n, surface);
                moment.lights.push(Light::Photo(photo));
                all.push([sent(&mut scene, &mut moment, wanted), wanted]);
            }
        }
    }
    let [each, of_all] = off(&all);
    assert!(each < 0.04 && of_all < 0.02, "{each} {of_all}");
}

/// A small sun is not missed, wherever it is.
#[test]
fn the_light_of_a_sun_in_a_photo_is_all_there() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let wide = 0.05;
    for (key, high) in (2..).zip([0.2, 0.6, 0.95]) {
        let out = sqrt(1.0 - high * high);
        let sun = [out * 0.8, high, out * -0.6];
        let spot = |way: [f64; 3]| {
            let near = way.iter().zip(sun).map(|(a, b)| a * b).sum::<f64>();
            if near > cos(wide) { 5000.0 } else { 0.0 }
        };
        put(&mut scene, PictureKey(key), spot);
        let mut moment = plate_alone([0.0, 1.0, 0.0], matte());
        moment.lights.push(Light::Photo(photo(key, 0.0)));
        let wanted = 2.0 * 5000.0 * sin(wide) * sin(wide) * high;
        let is = sent(&mut scene, &mut moment, wanted);
        assert!((is / wanted - 1.0).abs() < 0.12, "{high}: {is} {wanted}");
    }
}

/// Until it is there, and when it can never be, all is as bright as with it.
#[test]
fn as_long_as_there_is_no_photo_light_is_even() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    for wrong in [false, true] {
        if wrong {
            scene.3.is_wrong(PictureKey(1));
        }
        for n in ways(4) {
            let mut moment = plate_alone(n, matte());
            moment.lights.push(Light::Photo(photo(1, 20.0)));
            moment.background = Behind::Photo(photo(1, 20.0));
            let is = sent(&mut scene, &mut moment, 2.0 / PI);
            assert!((is * PI - 2.0).abs() < 0.02, "{is}");
            moment.things.clear();
            let is = sent(&mut scene, &mut moment, 2.0 / PI);
            assert!((is * PI - 2.0).abs() < 0.02, "{is}");
        }
    }
}
