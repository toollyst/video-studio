//! Where the lamps of a scene are and which way they shine, for whoever looks around in it.

use kino_frame::{Camera, Lamp, Light};
use kino_math::{cos, cross, length, sin, sqrt, subtract, unit};
use kino_render::Stroke;

const COLOR: [u8; 4] = [255, 221, 51, 230];
/// How long the lines are, as a part of how much one sees there from the top to the bottom.
const STAR: f64 = 0.012;
const CONE: f64 = 0.12;
/// Of so many pieces is the end of a cone.
const ROUND: usize = 24;

/// Lines that show the lamps among these to somebody who looks through `camera`.
pub fn over(lights: &[Light], camera: &Camera) -> Vec<Stroke> {
    let lamps = lights.iter().filter_map(|light| match light {
        Light::Lamp(lamp) => Some(lamp),
        _ => None,
    });
    let [_, high] = camera.scale(1.0);
    let mut all = Vec::new();
    for lamp in lamps {
        let far = match camera.flat {
            Some(_) => 1.0,
            None => length(subtract(lamp.at, camera.place.at)),
        };
        star(lamp, far * STAR * 2.0 / high, &mut all);
        cone(lamp, far * CONE * 2.0 / high, &mut all);
    }
    all
}

fn line(from: [f64; 3], to: [f64; 3]) -> Stroke {
    Stroke {
        ends: [from, to],
        color: COLOR,
        wide: 2.0,
    }
}

fn star(lamp: &Lamp, long: f64, to: &mut Vec<Stroke>) {
    let long = long.max(f64::from(lamp.size));
    for axis in 0..3 {
        let end = |way: f64| {
            let mut end = lamp.at;
            end[axis] += way * long;
            end
        };
        to.push(line(end(-1.0), end(1.0)));
    }
}

/// The edges of what a spot lights, up to so far away.
fn cone(lamp: &Lamp, long: f64, to: &mut Vec<Stroke>) {
    let Some(cone) = lamp.cone else { return };
    let Some(way) = unit(cone.toward.map(f64::from)) else {
        return;
    };
    // The axis to which it is least close.
    let least = way.map(f64::abs);
    let axis = (0..3).fold(0, |a, b| if least[b] < least[a] { b } else { a });
    let mut other = [0.0; 3];
    other[axis] = 1.0;
    let Some(right) = unit(cross(way, other)) else {
        return;
    };
    let up = cross(right, way);
    let along = f64::from(cone.cos[1]);
    let beside = sqrt((1.0 - along * along).max(0.0));
    let end = |part: usize| {
        let angle = std::f64::consts::TAU * part as f64 / ROUND as f64;
        let (x, y) = (cos(angle) * beside, sin(angle) * beside);
        [0, 1, 2].map(|i| lamp.at[i] + long * (along * way[i] + x * right[i] + y * up[i]))
    };
    for part in 0..ROUND {
        to.push(line(end(part), end(part + 1)));
        if part % (ROUND / 4) == 0 {
            to.push(line(lamp.at, end(part)));
        }
    }
}
