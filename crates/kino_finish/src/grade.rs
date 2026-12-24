//! What is done to the light before it becomes colours: brightness, white, strong colours and
//! contrast, in this order.

use kino_frame::Finish;
use kino_math::color::{AP1, CONES, Rows, after, back, scaled, through, to_xyz, white};
use kino_math::{log2, pow, sqrt};

/// The most that a 16 bit float can hold.
pub const MOST: f64 = 65504.0;
/// What stays the same whatever the contrast is.
pub const MIDDLE: f64 = 0.18;

/// How far the colours may be from grey before they are pulled in, how far the strongest are
/// that end up at the edge, and how sharp the bend is. From the published specification of the
/// ACES Reference Gamut Compression 1.3.
const FREE: [f64; 3] = [0.815, 0.803, 0.880];
const FAR: [f64; 3] = [1.147, 1.264, 1.312];
pub const BEND: f64 = 1.2;

/// Where light starts to be pulled in, and over how much.
pub fn pull() -> [[f64; 3]; 2] {
    let over = [0, 1, 2].map(|i| {
        let (free, far) = (FREE[i], FAR[i]);
        let at = pow((1.0 - free) / (far - free), -BEND) - 1.0;
        (far - free) / pow(at, 1.0 / BEND)
    });
    [FREE, over]
}

/// Pulls colours in that are too strong, each of the three numbers by how far it is from the
/// largest one.
pub fn compress(light: [f64; 3]) -> [f64; 3] {
    let [free, over] = pull();
    let most = light[0].max(light[1]).max(light[2]);
    if most <= 0.0 {
        return light;
    }
    [0, 1, 2].map(|i| {
        let far = (most - light[i]) / most;
        if far < free[i] {
            return light[i];
        }
        let x = (far - free[i]) / over[i];
        let x = x / pow(1.0 + pow(x, BEND), 1.0 / BEND);
        most - (free[i] + over[i] * x) * most
    })
}

pub fn contrast(light: [f64; 3], by: f64) -> [f64; 3] {
    light.map(|x| match x {
        _ if by == 1.0 => x,
        0.0 => 0.0,
        _ => (MIDDLE * pow(2.0, (by * log2(x / MIDDLE)).min(20.0))).min(MOST),
    })
}

/// Brightness and white in one matrix.
pub fn balance(how: &Finish) -> Rows {
    let bright = pow(2.0, how.bright);
    let usual = Finish::default();
    if (how.temperature, how.tint) == (usual.temperature, usual.tint) {
        return [[bright, 0.0, 0.0], [0.0, bright, 0.0], [0.0, 0.0, bright]];
    }
    let [from, to] = [how, &usual].map(|how| through(&CONES, white_of(how.temperature, how.tint)));
    // A very warm white with a lot of green in it is outside of what an eye can see.
    let by = [0, 1, 2].map(|i| bright * to[i] / from[i].max(0.01));
    let to_cones = after(&CONES, &to_xyz(AP1));
    after(&back(&to_cones), &scaled(&to_cones, by))
}

/// The XYZ of the light that becomes white. A tint above 0 is for a light that is greener than
/// what glows at this temperature, so that the picture gets more magenta.
fn white_of(kelvin: f64, tint: f64) -> [f64; 3] {
    let ([u, v], [a, b]) = (glow(kelvin), glow(kelvin + 1.0));
    // Colder is to the left, so this points up.
    let (across, up) = (b - v, u - a);
    let by = tint / 3000.0 / sqrt(across * across + up * up);
    let (u, v) = (u + across * by, v + up * by);
    let all = 2.0 * u - 8.0 * v + 4.0;
    white([3.0 * u / all, 2.0 * v / all])
}

/// Where the light of something that glows is, as u and v of 1960. The formula is from M.
/// Krystek, "An algorithm to calculate correlated colour temperature", 1985.
fn glow(t: f64) -> [f64; 2] {
    let u = (0.860_117_757 + 1.541_182_54e-4 * t + 1.286_412_12e-7 * t * t)
        / (1.0 + 8.424_202_35e-4 * t + 7.081_451_63e-7 * t * t);
    let v = (0.317_398_726 + 4.228_062_45e-5 * t + 4.204_816_91e-8 * t * t)
        / (1.0 - 2.897_418_16e-5 * t + 1.614_560_53e-7 * t * t);
    [u, v]
}
