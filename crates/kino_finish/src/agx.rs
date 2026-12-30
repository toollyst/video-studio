//! Our own fit of a softer curve, in which strong light turns white. Does not match other
//! programs' AgX pixel for pixel.

use kino_math::color::{AP1, REC709, Rows, after, back, between, light, on_screen, through};
use kino_math::{log2, pow};

/// How much of each number comes from the two others. That is what turns strong light white.
const MIXED: [f64; 3] = [0.18, 0.12, 0.22];
/// Middle grey, as the makers of this formula have it.
const MIDDLE: f64 = 0.18;
/// Stops below middle grey, and all of them.
pub const BELOW: f64 = 10.0;
pub const STOPS: f64 = 16.5;
/// How steep the curve is at middle grey.
const STEEP: f64 = 2.2;

/// Before the curve, and after it.
pub fn mixing() -> [Rows; 2] {
    let mix: Rows = [0, 1, 2].map(|i| {
        let other = MIXED[i] / 2.0;
        [0, 1, 2].map(|j| if i == j { 1.0 - MIXED[i] } else { other })
    });
    [mix, after(&between(AP1, REC709), &back(&mix))]
}

/// Where middle grey is on the curve, and the exponents below and above it.
pub fn curve() -> [f64; 4] {
    let (x, y) = (BELOW / STOPS, on_screen(MIDDLE));
    [x, y, STEEP * x / y, STEEP * (1.0 - x) / (1.0 - y)]
}

pub fn linear(of: [f64; 3]) -> [f64; 3] {
    let [before, behind] = mixing();
    let [mid_x, mid_y, below, above] = curve();
    let curved = through(&before, of).map(|c| {
        let x = (log2(c.max(1e-10) / MIDDLE) + BELOW) / STOPS;
        let x = x.clamp(0.0, 1.0);
        light(if x < mid_x {
            mid_y * pow(x / mid_x, below)
        } else {
            1.0 - (1.0 - mid_y) * pow((1.0 - x) / (1.0 - mid_x), above)
        })
    });
    through(&behind, curved)
}
