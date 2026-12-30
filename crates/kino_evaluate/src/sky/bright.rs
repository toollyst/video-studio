//! With which exposure a camera would take a picture under a sky, without looking at that picture:
//! the same moment always looks the same, whatever was seen before it.

use kino_math::{atan2, log2, pow, sqrt};

use super::{Hour, NIGHT, THROUGH};

/// How much light a level floor gets on a clear day when the sun is so many degrees high: from
/// everything, and from the sky without the sun. In lux.
const FLOOR: [(f64, f64, f64); 25] = [
    (-15.0, 0.2503, 0.2503),
    (-12.0, 0.2591, 0.2591),
    (-10.0, 0.311, 0.311),
    (-9.0, 0.484, 0.484),
    (-8.0, 0.876, 0.876),
    (-7.0, 2.31, 2.31),
    (-6.0, 7.2, 7.2),
    (-5.0, 19.96, 19.96),
    (-4.0, 58.9, 58.9),
    (-3.0, 143.8, 143.8),
    (-2.0, 317.0, 317.0),
    (-1.0, 594.0, 594.0),
    (0.0, 977.0, 977.0),
    (1.0, 1571.0, 1407.0),
    (2.0, 2404.0, 1839.0),
    (3.0, 3468.0, 2247.0),
    (4.0, 4740.0, 2630.0),
    (6.0, 7740.0, 3284.0),
    (10.0, 14_822.0, 4248.0),
    (15.0, 24_502.0, 5066.0),
    (20.0, 34_375.0, 5658.0),
    (30.0, 53_579.0, 6518.0),
    (45.0, 79_118.0, 7419.0),
    (60.0, 98_837.0, 8039.0),
    (90.0, 115_511.0, 8545.0),
];
/// The light that a picture with an exposure value of 0 is taken in, in lux. So a sunny day has 15.
const AT_0: f64 = 2.5;
/// How many stops darker a picture is than one of a day, for so much light. What is seen in the
/// evening should look like it, and a face at night should still be seen.
const DARKER: [(f64, f64); 4] = [(0.25, 1.3), (8.0, 1.3), (1000.0, 0.7), (16_000.0, 0.0)];

/// How many stops darker still while the sun is so many degrees high: under a clear sky, and under
/// clouds. A low sun gives a floor less than all that stands, and the sky is brighter than both.
/// Where the sun went down it is up to ten times as bright as all around, and an evening should not
/// get lighter before it gets dark.
const LOW: [(f64, f64, f64); 9] = [
    (-12.0, 0.5, 0.5),
    (-9.5, 0.95, 0.4),
    (-7.5, 1.2, 0.3),
    (-5.5, 1.2, 0.2),
    (0.0, 1.2, 0.0),
    (3.0, 1.2, 0.0),
    (10.0, 0.8, 0.0),
    (20.0, 0.4, 0.0),
    (45.0, 0.0, 0.0),
];

/// The lights of a scene that say themselves how bright they are, in lux on a level floor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Own {
    pub sun: Option<f64>,
    pub moon: Option<f64>,
}

/// What stands at `at` between two of these, straight in the middle of each two.
fn between<const N: usize>(all: [(f64, f64); N], at: f64) -> f64 {
    let next = all.iter().position(|(x, _)| at < *x);
    match next {
        Some(0) => all[0].1,
        Some(next) => {
            let ((x, from), (end, to)) = (all[next - 1], all[next]);
            from + (to - from) * (at - x) / (end - x)
        }
        None => all[N - 1].1,
    }
}

/// How many degrees above the horizon the sun is.
fn height(hour: &Hour) -> f64 {
    let y = hour.heaven.sun[1].clamp(-1.0, 1.0);
    atan2(y, sqrt(1.0 - y * y)).to_degrees()
}

/// How much light a level floor gets, in lux: from the sky, and from the sun or a moon.
fn parts(hour: &Hour, own: Own) -> [f64; 2] {
    let high = height(hour);
    let all = pow(2.0, between(FLOOR.map(|(x, all, _)| (x, log2(all))), high));
    let sky = pow(2.0, between(FLOOR.map(|(x, _, sky)| (x, log2(sky))), high));
    let clouds = hour.clouds;
    let through = (all - NIGHT).max(0.0) * THROUGH + NIGHT;
    let around = sky + (through - sky) * clouds;
    let sun = own.sun.unwrap_or((all - sky).max(0.0) * (1.0 - clouds));
    [around, sun.max(own.moon.unwrap_or_default())]
}

/// How much light a level floor gets, in lux.
#[cfg(test)]
pub(crate) fn on_floor(hour: &Hour, own: Own) -> f64 {
    parts(hour, own).iter().sum()
}

/// The exposure value for the light of an hour. A moon that somebody put there is brighter than
/// the sky so that one sees by it.
pub(crate) fn ev_of(hour: &Hour, own: Own) -> f64 {
    let [around, one] = parts(hour, own);
    let counts = (1.0 - own.moon.unwrap_or_default() / around).max(0.0);
    let clear = between(LOW.map(|(x, clear, _)| (x, clear)), height(hour));
    let clouded = between(LOW.map(|(x, _, clouded)| (x, clouded)), height(hour));
    ev_for(around + one) + (clear + (clouded - clear) * hour.clouds) * counts
}

/// The exposure value for so much light.
pub(crate) fn ev_for(lux: f64) -> f64 {
    let lux = lux.clamp(1e-3, 1e9);
    let darker = between(DARKER.map(|(x, by)| (log2(x), by)), log2(lux));
    log2(lux / AT_0) + darker
}
