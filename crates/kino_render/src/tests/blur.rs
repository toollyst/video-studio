//! How wide a point gets that is not where the lens is sharp, next to what the lens says.

use kino_frame::{Behind, Camera, Moment, Surface};
use kino_math::{Mat3, atan2, sqrt};
use std::f64::consts::PI;

use crate::Skipped;
use crate::scene_pass::Quality;
use crate::tests::{Scene, boxes};

const SIZE: u32 = 256;

/// Something that shines and fills the left half of the picture, `far` away, before black. The
/// lens is sharp at `at`.
fn half(far: f64, at: f64) -> Moment {
    let mut moment = boxes();
    moment.lights.clear();
    moment.background = Behind::Light([0.0; 3]);
    moment.things.truncate(1);
    let shines = 0.9 * moment.camera.white() as f32;
    let thing = &mut moment.things[0];
    thing.surface = Surface {
        base_color: [0.0; 3],
        specular_weight: 0.0,
        emission: [shines; 3],
        ..Surface::default()
    };
    // A block is 0.7 wide.
    let [wide, deep] = [far * 10.0, far * 0.001];
    let scale = [wide, wide, deep].map(|x| x as f32);
    thing.place.turn = Mat3([
        [scale[0], 0.0, 0.0],
        [0.0, scale[1], 0.0],
        [0.0, 0.0, scale[2]],
    ]);
    thing.place.at = [-0.35 * wide, 0.0, -far - 0.35 * deep];
    moment.camera = Camera {
        focal_mm: 85.0,
        focus_m: Some(at),
        ..moment.camera
    };
    moment
}

fn row(scene: &mut Scene, moment: &Moment) -> Vec<f64> {
    let (picture, skipped) = scene.draw_at(SIZE, moment);
    assert_eq!(skipped, Skipped::default());
    let first = (SIZE * SIZE / 2) as usize;
    let row = &picture[first..first + SIZE as usize];
    row.iter().map(|is| f64::from(is[0])).collect()
}

/// Where a row that gets darker has this part of its brightness.
fn falls_to(row: &[f64], part: f64) -> f64 {
    let bright = row[0] * part;
    let at = row.iter().position(|x| *x < bright).unwrap();
    at as f64 - (bright - row[at]) / (row[at - 1] - row[at])
}

/// An edge of which every point became a circle that is `wide` points from its middle to its rim.
fn edge(wide: f64) -> Vec<f64> {
    let covered = |x: u32| {
        let t = ((f64::from(x) + 0.5 - f64::from(SIZE / 2)) / wide).clamp(-1.0, 1.0);
        let rest = sqrt(1.0 - t * t);
        0.5 - (t * rest + atan2(t, rest)) / PI
    };
    (0..SIZE).map(covered).collect()
}

fn blur(places: u32) -> Quality {
    Quality {
        blur: places,
        widest: 0.5,
        ..Quality::PLAIN
    }
}

#[test]
fn a_point_gets_as_wide_as_the_lens_says() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let endless = f64::INFINITY;
    let far = [6.0, 30.0, 2.0, 1.6, 1.0].map(|far| (far, 3.0));
    for places in [32, 96] {
        scene.2.set_quality(blur(places));
        for (far, at) in far.into_iter().chain([(2.0, endless), (6.0, endless)]) {
            for aperture in [0.7, 1.4, 2.8, 5.6, 11.0] {
                let mut moment = half(far, at);
                moment.camera.exposure.aperture = aperture;
                let [all, one] = moment.camera.circles(1.0).unwrap();
                let wide = (all + one / far).abs() * f64::from(SIZE) / 2.0;
                let (is, wanted) = (row(&mut scene, &moment), edge(wide));
                let what = format!("{places} {far} {at} {aperture}: {wide}");
                let part = |row: &[f64]| falls_to(row, 0.15) - falls_to(row, 0.85);
                let (is_wide, wanted_wide) = (part(&is), part(&wanted));
                // Half a point for the picture of half the size, and as much for its edge.
                let most = f64::max(0.9, 0.06 * wanted_wide);
                let fine = (is_wide - wanted_wide).abs() < most;
                assert!(fine, "{what}: {is_wide:.2} {wanted_wide:.2}");
            }
        }
    }
}

#[test]
fn what_is_the_same_everywhere_stays_so() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.2.set_quality(blur(32));
    // It goes on far beyond the picture on all sides.
    for (far, at) in [(6.0, 3.0), (3.0, 3.0), (2.0, 3.0), (0.6, f64::INFINITY)] {
        for aperture in [0.7, 2.8, 11.0] {
            let mut moment = half(far, at);
            moment.things[0].place.at[0] = 0.0;
            moment.camera.exposure.aperture = aperture;
            let (picture, _) = scene.draw_at(SIZE, &moment);
            let parts = picture.iter().map(|is| is[0]);
            let (least, most) = (parts.clone().min(), parts.max());
            assert!(
                least >= Some(228) && most <= Some(231),
                "{far} {at} {aperture}: {least:?} {most:?}"
            );
        }
    }
}

#[test]
fn what_is_sharp_stays_as_it_was_whatever_was_drawn_before() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.2.set_quality(blur(32));
    let mut moment = boxes();
    let (all_sharp, _) = scene.draw_at(SIZE, &moment);
    // Their front, and far behind the one on the right.
    moment.camera.focus_m = Some(3.65);
    moment.camera.exposure.aperture = 1.0;
    moment.things[2].place.at[2] = -12.0;
    moment.things[2].place.at[0] = 4.0;
    let (before, _) = scene.draw_at(SIZE, &moment);
    let middle = |x: u32, y: u32| (y * SIZE + x) as usize;
    for (x, y) in [(128, 128), (120, 120), (136, 136)] {
        assert_eq!(before[middle(x, y)], all_sharp[middle(x, y)]);
    }
    assert!(before != all_sharp);
    scene.draw_at(SIZE / 2, &half(2.0, 3.0));
    assert!(scene.draw_at(SIZE, &moment).0 == before);

    // Without anything that says so, or without places to look at, all of it is sharp.
    scene.2.set_quality(blur(0));
    let (none, _) = scene.draw_at(SIZE, &moment);
    scene.2.set_quality(blur(32));
    moment.camera.focus_m = None;
    assert!(scene.draw_at(SIZE, &moment).0 == none && none != before);
}

#[test]
fn no_circle_is_wider_than_the_widest() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.2.set_quality(Quality {
        widest: 0.03,
        ..blur(64)
    });
    let mut moment = half(1.0, 3.0);
    moment.camera.exposure.aperture = 0.5;
    let (is, wanted) = (row(&mut scene, &moment), edge(0.03 * f64::from(SIZE)));
    let part = |row: &[f64]| falls_to(row, 0.15) - falls_to(row, 0.85);
    assert!((part(&is) - part(&wanted)).abs() < 0.9);
}

/// How soft something in front is only depends on where it is itself.
#[test]
fn what_stands_behind_does_not_make_an_edge_sharper() {
    what_stands_behind_a_blur_of(32);
}

#[test]
fn what_stands_behind_does_not_make_a_fine_edge_sharper() {
    what_stands_behind_a_blur_of(96);
}

fn what_stands_behind_a_blur_of(places: u32) {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    // With something dark before what shines, and with something that shines before the dark.
    let (mut worst, mut all_of_it) = ([0.0; 2], [0.0; 2]);
    scene.2.set_quality(blur(places));
    for (near, aperture, at) in [
        (2.0, 1.4, 1000.0),
        (4.0, 1.4, 1000.0),
        (4.0, 2.8, 1000.0),
        (4.0, 1.4, 2.0),
        (4.0, 1.4, 3.0),
        (4.0, 2.8, 3.0),
        (4.0, 1.4, 6.0),
    ] {
        let mut rows = Vec::new();
        // Between 1.7 and 2.8 a circle is gathered partly from the half picture.
        let fars = [1.005, 1.5, 1.7, 1.85, 2.0, 2.1, 2.25, 2.5, 2.75, 3.0];
        for far in fars.into_iter().chain([4.0, 6.0, 8.0, 10.0, 25.0, 250.0]) {
            let far = near * far;
            let mut moment = half(far, at);
            moment.things[0].place.at[0] = 0.0;
            let mut before = half(near, at).things.remove(0);
            before.number = 1;
            moment.things.push(before);
            moment.camera.exposure.aperture = aperture;
            rows.push([1, 0].map(|dark| {
                let mut moment = moment.clone();
                moment.things[dark].surface.emission = [0.0; 3];
                // How far light goes that is much too bright is seen best.
                if dark == 0 {
                    moment.things[1].surface.emission =
                        moment.things[1].surface.emission.map(|x| x * 4.0);
                }
                row(&mut scene, &moment)
            }));
        }
        for is in &rows {
            for n in [0, 1] {
                let off = is[n].iter().zip(&rows[0][n]).map(|(a, b)| (a - b).abs());
                all_of_it[n] = off.clone().sum::<f64>().max(all_of_it[n]);
                worst[n] = off.fold(worst[n], f64::max);
            }
        }
    }
    // Without saying who is in front it was 92. Each card rounds in its own way.
    assert!(worst.iter().all(|is| *is <= 21.0), "{worst:?}");
    // Before light had a circle of its own it was 170, because it went further than that.
    assert!(all_of_it.iter().all(|is| *is <= 120.0), "{all_of_it:?}");
}

/// A colour of the screen is put behind everything last, by how much of a point is covered.
#[test]
fn as_much_as_there_is_of_something_covers_what_is_behind_everything() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let covered = |scene: &mut Scene, moment: &Moment| -> Vec<f64> {
        let (picture, _) = scene.draw_at(SIZE, moment);
        let first = (SIZE * SIZE / 2) as usize;
        let row = &picture[first..first + SIZE as usize];
        row.iter().map(|is| f64::from(is[3])).collect()
    };
    for (far, at) in [(6.0, 3.0), (3.0, 3.0), (1.6, 3.0), (1.0, 3.0)] {
        for aperture in [0.7, 2.8] {
            for shines in [0.9, 0.0] {
                let mut moment = half(far, at);
                moment.camera.exposure.aperture = aperture;
                moment.background = Behind::Screen([1.0; 3]);
                if shines == 0.0 {
                    moment.things[0].surface.emission = [0.0; 3];
                }
                scene.2.set_quality(blur(96));
                let is = covered(&mut scene, &moment);
                let [all, one] = moment.camera.circles(1.0).unwrap();
                let wide = (all + one / far).abs() * f64::from(SIZE) / 2.0;
                let what = format!("{far} {at} {aperture} {shines}: {wide} {is:?}");
                assert!(is[0] == 255.0 && is[SIZE as usize - 1] == 0.0, "{what}");
                let wanted = edge(wide.max(0.5));
                let part = |row: &[f64]| falls_to(row, 0.15) - falls_to(row, 0.85);
                let most = f64::max(1.0, 0.1 * part(&wanted));
                assert!((part(&is) - part(&wanted)).abs() < most, "{what}");
            }
        }
    }
}
