//! What is done to the light before it becomes colours: brightness, white, strong colours and
//! contrast, in this order.

use kino_frame::Finish;
use kino_math::color::{AP1, CONES, Rows, after, back, scaled, through, to_xyz, white_of};
use kino_math::{log2, pow};

/// The most that a 16 bit float can hold.
pub const MOST: f64 = 65504.0;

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

/// Makes what is brighter than `middle` brighter still, and what is darker darker.
pub fn contrast(light: [f64; 3], by: f64, middle: f64) -> [f64; 3] {
    light.map(|x| match x {
        _ if by == 1.0 => x,
        0.0 => 0.0,
        _ => (middle * pow(2.0, (by * log2(x / middle)).min(20.0))).min(MOST),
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
