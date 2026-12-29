//! Photos of a sky that are calculated, so that it is known how much light is in them.

use std::f64::consts::PI;

use kino_frame::PictureShape;
use kino_math::{cos, dot, exp, sin};

use crate::{Found, Levels, prepare};

/// Such a photo as a `.hdr`: how much light comes from each way.
fn photo([width, height]: [u32; 2], light: impl Fn([f64; 3]) -> [f64; 3]) -> Vec<u8> {
    let mut file =
        format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n").into_bytes();
    for y in 0..height {
        for x in 0..width {
            let c = light(way([width, height], [x, y]));
            let most = c[0].max(c[1]).max(c[2]);
            if most <= 0.0 {
                file.extend([0; 4]);
                continue;
            }
            let two = most.log2().floor() as i32 + 1;
            let by = 256.0 / 2.0_f64.powi(two);
            file.extend(c.map(|x| (x * by).min(255.0) as u8));
            file.push((two + 128) as u8);
        }
    }
    file
}

fn way(size: [u32; 2], at: [u32; 2]) -> [f64; 3] {
    let [u, v] = [0, 1].map(|i| (f64::from(at[i]) + 0.5) / f64::from(size[i]));
    let (turn, high) = (2.0 * PI * (u - 0.5), PI * (0.5 - v));
    [sin(turn) * cos(high), sin(high), -cos(turn) * cos(high)]
}

/// The points of the largest level, in lux for each lux on the floor and all around, as light.
fn points(found: &Found, mut levels: Levels) -> Vec<[f64; 3]> {
    let bytes = levels.next().unwrap();
    assert_eq!(
        bytes.len(),
        found.shape.row(0) * found.shape.size[1] as usize
    );
    let one = |point: &[u8; 4]| {
        let is = u32::from_le_bytes(*point);
        let by = 2.0_f64.powi((is >> 27) as i32 - 24) * f64::from(PictureShape::SKY);
        [0, 9, 18].map(|at| f64::from(is >> at & 511) * by)
    };
    bytes.as_chunks::<4>().0.iter().map(one).collect()
}

fn bright(c: [f64; 3]) -> f64 {
    dot(c, [0.272_228_7, 0.674_081_8, 0.053_689_5])
}

/// How much light comes onto something that faces `n`.
fn onto(size: [u32; 2], points: &[[f64; 3]], n: [f64; 3]) -> f64 {
    let covers = 2.0 * PI * PI / f64::from(size[0] * size[1]);
    let mut sum = 0.0;
    for (at, point) in (0..).zip(points) {
        let way = way(size, [at % size[0], at / size[0]]);
        let high = cos(PI * (0.5 - (f64::from(at / size[0]) + 0.5) / f64::from(size[1])));
        sum += bright(*point) * dot(way, n).max(0.0) * covers * high;
    }
    sum
}

const SIZE: [u32; 2] = [1024, 512];
const UP: [f64; 3] = [0.0, 1.0, 0.0];

/// A blue day with haze around a sun that is half a degree wide, as bright as it really is.
fn day(sun: [f64; 3]) -> impl Fn([f64; 3]) -> [f64; 3] {
    let edge = cos(0.265_f64.to_radians());
    move |way| {
        let cos = dot(way, sun);
        let glow = 0.5 * exp((cos - 1.0) * 30.0) + 20.0 * exp((cos - 1.0) * 4000.0);
        let disc = if cos > edge { 60_000.0 } else { 0.0 };
        match way[1] < 0.0 {
            true => [0.2, 0.15, 0.1],
            false => [0.3, 0.5, 1.0].map(|c| c + glow + disc),
        }
    }
}

fn from(high: f64, turn: f64) -> [f64; 3] {
    let (high, turn) = (high.to_radians(), turn.to_radians());
    [sin(turn) * cos(high), sin(high), -cos(turn) * cos(high)]
}

#[test]
fn a_white_sky_gives_the_floor_one_lux() {
    for brightness in [1.0, 0.004, 3000.0] {
        let file = photo([64, 32], |_| [brightness; 3]);
        for wanted in ["sky", "sky-light", "sky-shade"] {
            let (found, levels) = prepare(&file, wanted).unwrap();
            assert_eq!(found.sun, None);
            for point in points(&found, levels) {
                let is = point.map(|x| x * PI);
                assert!(is.iter().all(|x| (x - 1.0).abs() < 0.01), "{is:?}");
            }
        }
    }
}

/// What was taken out of the picture comes from the sun: on the floor and on anything else.
#[test]
fn the_sun_is_found_and_taken_out() {
    for (high, turn) in [(62.0, 10.0), (35.0, -140.0), (12.0, 179.9), (88.0, 40.0)] {
        let sun = from(high, turn);
        let file = photo(SIZE, day(sun));
        let (found, levels) = prepare(&file, "sky-light").unwrap();
        let with = points(&found, levels);
        let (same, levels) = prepare(&file, "sky-shade").unwrap();
        let without = points(&same, levels);
        assert_eq!(found, same);
        assert_eq!(found.shape.size, SIZE);
        let is = found.sun.expect("a sun");
        let toward = is.toward.map(f64::from);
        let off = dot(toward, sun).min(1.0).acos().to_degrees();
        let light = bright(is.light.map(f64::from));
        println!("{high}° {turn}°: {off:.3}° off, {light:.3} lux");
        assert!(off < 0.2, "{off}");
        for n in [UP, from(20.0, turn + 30.0), sun, from(50.0, turn - 60.0)] {
            let all = onto(SIZE, &with, n);
            let parts = onto(SIZE, &without, n) + light * dot(toward, n).max(0.0);
            assert!(
                (parts / all - 1.0).abs() < 0.02,
                "{high} {n:?}: {parts} {all}"
            );
        }
        assert!((onto(SIZE, &with, UP) - 1.0).abs() < 0.02);
        // Nothing in there is much brighter than what is beside it any more.
        let most = |all: &[[f64; 3]]| all.iter().map(|c| bright(*c)).fold(0.0, f64::max);
        assert!(most(&without) < 0.01 * most(&with));
    }
}

#[test]
fn not_everything_bright_is_a_sun() {
    // Clouds everywhere, a large window, and a sun below the floor.
    let window = |way: [f64; 3]| {
        let is = way[2] < -0.7 && way[0].abs() < 0.3 && (0.1..0.5).contains(&way[1]);
        [if is { 50.0 } else { 0.1 }; 3]
    };
    let clouds = |way: [f64; 3]| [1.0 + 2.0 * way[1].max(0.0); 3];
    let below = from(-40.0, 0.0);
    let night = |way: [f64; 3]| {
        [if dot(way, below) > 0.999_9 {
            900.0
        } else {
            0.1
        }; 3]
    };
    for file in [photo(SIZE, window), photo(SIZE, clouds), photo(SIZE, night)] {
        assert_eq!(prepare(&file, "sky-shade").unwrap().0.sun, None);
    }
}

/// What lights has fewer points than what is seen, and as much light.
#[test]
fn what_lights_is_smaller() {
    let sun = from(40.0, 60.0);
    let file = photo([2050, 1025], day(sun));
    let (seen, _) = prepare(&file, "sky").unwrap();
    assert_eq!(seen.shape.size, [2050, 1025]);
    let (light, levels) = prepare(&file, "sky-shade").unwrap();
    assert_eq!(light.shape.size, [512, 256]);
    assert_eq!(seen.sun, light.sun);
    let sun = light.sun.unwrap();
    let floor = onto(light.shape.size, &points(&light, levels), UP)
        + bright(sun.light.map(f64::from)) * f64::from(sun.toward[1]);
    assert!((floor - 1.0).abs() < 0.02, "{floor}");
    let line = light.line();
    assert!(line.len() < 200, "{line}");
    assert_eq!(Found::read(&line), Some(light));
}

/// A picture without any light in it, or with a single point, is a sky all the same.
#[test]
fn a_black_sky_is_one_too() {
    for (size, brightness) in [([8, 4], 0.0), ([1, 1], 2.0), ([3, 1], 1e-9)] {
        let file = photo(size, |_| [brightness; 3]);
        for wanted in ["sky", "sky-light", "sky-shade"] {
            let (found, levels) = prepare(&file, wanted).unwrap();
            let all = points(&found, levels);
            let is_good = |x: &f64| x.is_finite() && (*x > 0.0) == (brightness > 0.0);
            assert!(all.as_flattened().iter().all(is_good), "{all:?}");
        }
    }
    assert!(prepare(&photo([2, 1], |_| [1.0; 3]), "sky-blue").is_err());
}

/// A sun that did not fit into the file is as bright there as nothing can be. It must not be all
/// that is left of the photo.
#[test]
fn what_is_too_bright_is_the_brightest_that_fits() {
    let size = [256, 128];
    let there = way(size, [150, 30]);
    let one = |sun: f64, rest: f64| {
        let is_there = move |way: [f64; 3]| dot(way, there) > 1.0 - 1e-9;
        let file = photo(size, |way| [if is_there(way) { sun } else { rest }; 3]);
        let (found, levels) = prepare(&file, "sky").unwrap();
        (found, points(&found, levels))
    };
    let (found, wanted) = one(65_504.0, 1.0);
    assert!(
        found.sun.is_some() && wanted[0][0] > 0.02,
        "{:?}",
        wanted[0]
    );
    for endless in [1.1e10, 1e30, 1e38] {
        let (is, seen) = one(endless, 1.0);
        let off = (seen[0][0] / wanted[0][0] - 1.0).abs();
        assert!(is.sun.is_some() && off < 0.01, "{endless}: {:?}", seen[0]);
    }
    // What another program wrote in cd/m² stays, and next to that the sun is not weaker.
    let (found, seen) = one(1.6e9, 5000.0);
    assert!(found.sun.is_some() && seen[0][0] > 0.01, "{:?}", seen[0]);
}
