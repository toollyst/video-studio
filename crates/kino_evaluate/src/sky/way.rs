//! Where a sun stands at a moment, as seen from a place.
//!
//! What goes by a calendar is calculated with the formulas of the calculator of NOAA, which are
//! from Meeus, "Astronomical Algorithms". Their numbers are those of a world and not known here.

use std::f64::consts::{PI, TAU};

use kino_document::{Calendar, SunWay};
use kino_math::{Mat3, Time, atan2, cos, dot, sin, sqrt};

use super::hour::at_least;

const DEGREE: f64 = PI / 180.0;
/// The seconds of a day of the dates that people write.
const DAY: f64 = 86_400.0;

/// A place on a world, and how a scene lies there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// In degrees to the north, and to the east.
    pub latlong: [f64; 2],
    /// How many degrees north is to the right of where a camera looks that is not turned.
    pub north: f64,
    /// How many hours the clocks there are ahead of those in Greenwich.
    pub zone: f64,
}

impl Spot {
    /// With the clocks that such a place would have if there were no borders.
    #[must_use]
    pub fn new(latlong: [f64; 2], north: f64, zone: Option<f64>) -> Self {
        let own = (latlong[1] / 15.0 + 0.5).floor();
        Self {
            latlong,
            north,
            zone: zone.unwrap_or(own),
        }
    }
}

/// When it is: the day, counted from 1970-01-01, and so many seconds after its midnight. More than
/// a day of them is the next one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct When {
    pub day: i64,
    pub seconds: f64,
}

impl When {
    /// Days from noon in Greenwich on the first of January 2000.
    fn days(self, spot: &Spot) -> f64 {
        self.day as f64 - 0.5 + (self.seconds - spot.zone * 3600.0) / DAY
    }
}

/// `a + t * (b + t * (c + …))`
fn row(all: &[f64], t: f64) -> f64 {
    let mut all = all.iter().rev().copied();
    let last = all.next().unwrap_or(0.0);
    all.fold(last, |sum, one| one + t * sum)
}

/// The way to a sun in the scene, with length 1, and which of its rounds it is. `at` is the moment
/// of the scene, for what somebody says about it over time.
pub(super) fn stands(
    way: &SunWay,
    spin: [f64; 2],
    spot: &Spot,
    when: When,
    at: Time,
) -> ([f64; 3], f64) {
    match (way.kind.as_str(), &way.calendar) {
        ("calendar", Some(calendar)) => {
            let sun = by_calendar(calendar, spin, spot, when);
            let sun = calendar.bends.map_or(sun, |bends| lifted(sun, bends));
            (sun, (when.seconds / DAY).floor())
        }
        ("circle", _) => {
            let round = (when.seconds - way.highest) / way.every;
            let round = if round.is_finite() { round } else { 0.0 };
            (on_circle(way, spot, round, at), (round + 0.5).floor())
        }
        _ => {
            let [high, around] = [&way.high, &way.around].map(|is| at_least(is, at, 0.0));
            (seen(high, around, spot), 0.0)
        }
    }
}

/// The way to what is so many degrees high, and around from the north to the east.
fn seen(high: f64, around: f64, spot: &Spot) -> [f64; 3] {
    let (high, turn) = (high * DEGREE, (around + spot.north) * DEGREE);
    [sin(turn) * cos(high), sin(high), -cos(turn) * cos(high)]
}

fn on_circle(way: &SunWay, spot: &Spot, round: f64, at: Time) -> [f64; 3] {
    let [high, around] = [&way.high, &way.around].map(|is| at_least(is, at, 0.0));
    let pole = seen(way.pole, around, spot);
    // A quarter away from the pole: where it is highest, and to the west of that.
    let up = seen(90.0 - way.pole, around + 180.0, spot);
    let west = seen(0.0, around - 90.0, spot);
    let off = (high + way.pole - 90.0) * DEGREE;
    let turn = (round - round.floor()) * TAU;
    let (s, c) = (sin(turn), cos(turn));
    [0, 1, 2].map(|i| cos(off) * (c * up[i] + s * west[i]) + sin(off) * pole[i])
}

/// Without what the air does.
pub(super) fn by_calendar(is: &Calendar, spin: [f64; 2], spot: &Spot, when: When) -> [f64; 3] {
    let t = when.days(spot) / is.each;
    let mean = row(&is.mean, t);
    let m = row(&is.anomaly, t) * DEGREE;
    let mut center = 0.0;
    for (n, all) in is.center.iter().enumerate() {
        center += sin((n + 1) as f64 * m) * row(all, t);
    }
    let node = row(&is.node, t) * DEGREE;
    let long = (mean + center + is.shift[0] + is.shift[1] * sin(node)) * DEGREE;
    let tilt = (row(&is.tilt, t) + is.sway * cos(node)) * DEGREE;
    // Among the stars: toward the point of spring, a quarter turn to the east, and the pole.
    let sun = [cos(long), cos(tilt) * sin(long), sin(tilt) * sin(long)];
    among_stars(turned(spin, spot, when), spot).map(|axis| dot(axis, sun))
}

/// How the stars are turned: this turns a way in the scene into one among them.
pub(super) fn stars(spin: [f64; 2], spot: &Spot, when: When) -> Mat3 {
    let axes = among_stars(turned(spin, spot, when), spot);
    Mat3(axes.map(|axis| axis.map(|x| x as f32)))
}

/// How far the point of spring went on since it was in the south.
fn turned([at, each]: [f64; 2], spot: &Spot, when: When) -> f64 {
    (at + each * when.days(spot) + spot.latlong[1]) * DEGREE
}

/// The columns are where right, up and toward the viewer are among the stars.
fn among_stars(turned: f64, spot: &Spot) -> [[f64; 3]; 3] {
    let (high, low) = (sin(spot.latlong[0] * DEGREE), cos(spot.latlong[0] * DEGREE));
    let (s, c) = (sin(turned), cos(turned));
    let east = [-s, c, 0.0];
    let up = [c * low, s * low, high];
    let north = [-c * high, -s * high, low];
    let (s, c) = (sin(spot.north * DEGREE), cos(spot.north * DEGREE));
    let right = [0, 1, 2].map(|i| east[i] * c + north[i] * s);
    let back = [0, 1, 2].map(|i| east[i] * s - north[i] * c);
    [right, up, back]
}

/// A way to something without end as it is seen through the air (Sæmundsson, 1986).
fn lifted([x, y, z]: [f64; 3], [much, a, b]: [f64; 3]) -> [f64; 3] {
    let flat = sqrt(x * x + z * z);
    if flat < 1e-9 {
        return [0.0, y.signum(), 0.0];
    }
    let high = atan2(y, flat) / DEGREE;
    // What is below the horizon is not seen at all, and the formula ends there.
    let part = ((high + 3.0) / 2.0).clamp(0.0, 1.0);
    let by = if part > 0.0 {
        let angle = (high + a / (high + b)) * DEGREE;
        much * cos(angle) / sin(angle) * part * part * (3.0 - 2.0 * part)
    } else {
        0.0
    };
    let by = if by.is_finite() { by } else { 0.0 };
    let high = (high + by.max(0.0)) * DEGREE;
    let flat = cos(high) / flat;
    [x * flat, sin(high), z * flat]
}
