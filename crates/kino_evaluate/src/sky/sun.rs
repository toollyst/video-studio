//! Where the sun stands at a moment, as seen from a place on earth.
//!
//! The formulas are those of the calculator of NOAA, which are from Meeus, "Astronomical
//! Algorithms". They are right to about 0.01 degrees from 1900 to 2100.

use kino_math::{Mat3, atan2, cos, dot, sin, sqrt};

const DEGREE: f64 = std::f64::consts::PI / 180.0;
/// The seconds of a day.
const DAY: f64 = 86_400.0;

/// A place on earth, and how a scene lies there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Earth {
    /// In degrees to the north, and to the east.
    pub latlong: [f64; 2],
    /// How many degrees north is to the right of where a camera looks that is not turned.
    pub north: f64,
    /// How many hours the clocks there are ahead of those in Greenwich.
    pub zone: f64,
}

impl Earth {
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

/// Where the sun is, and how the stars are turned.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heaven {
    /// The way to the sun in the scene, with length 1. The air bends the light, so it is seen a
    /// little higher than it is.
    pub sun: [f64; 3],
    /// Turns a way in the scene into one among the stars.
    pub stars: Mat3,
}

impl Heaven {
    /// At so many seconds after midnight of this day. More than a day of them is the next one.
    #[must_use]
    pub fn at(earth: &Earth, day: i64, seconds: f64) -> Self {
        let (sun, stars) = stands(earth, day, seconds);
        let sun = lifted(sun);
        Self { sun, stars }
    }
}

/// The same without what the air does.
pub(super) fn stands(earth: &Earth, day: i64, seconds: f64) -> ([f64; 3], Mat3) {
    // From noon in Greenwich on the first of January 2000.
    let days = day as f64 - 0.5 + (seconds - earth.zone * 3600.0) / DAY;
    let t = days / 36_525.0;
    let mean = 280.466_46 + t * (36_000.769_83 + t * 0.000_303_2);
    let m = (357.529_11 + t * (35_999.050_29 - t * 0.000_153_7)) * DEGREE;
    let center = sin(m) * (1.914_602 - t * (0.004_817 + t * 0.000_014))
        + sin(2.0 * m) * (0.019_993 - t * 0.000_101)
        + sin(3.0 * m) * 0.000_289;
    let node = (125.04 - 1934.136 * t) * DEGREE;
    let long = (mean + center - 0.005_69 - 0.004_78 * sin(node)) * DEGREE;
    let tilt = 23.439_291 - t * (0.013_004_2 + t * (0.000_000_16 - t * 0.000_000_504));
    let tilt = (tilt + 0.002_56 * cos(node)) * DEGREE;
    // Among the stars: toward the point of spring, a quarter turn to the east, and the pole.
    let sun = [cos(long), cos(tilt) * sin(long), sin(tilt) * sin(long)];
    let turned = 280.460_618_37 + 360.985_647_366_29 * days + earth.latlong[1];
    let axes = among_stars(turned * DEGREE, earth);
    (
        axes.map(|axis| dot(axis, sun)),
        Mat3(axes.map(|axis| axis.map(|x| x as f32))),
    )
}

/// The columns are where right, up and toward the viewer are among the stars, when the point of
/// spring was in the south `turned` ago.
fn among_stars(turned: f64, earth: &Earth) -> [[f64; 3]; 3] {
    let (high, low) = (
        sin(earth.latlong[0] * DEGREE),
        cos(earth.latlong[0] * DEGREE),
    );
    let (s, c) = (sin(turned), cos(turned));
    let east = [-s, c, 0.0];
    let up = [c * low, s * low, high];
    let north = [-c * high, -s * high, low];
    let (s, c) = (sin(earth.north * DEGREE), cos(earth.north * DEGREE));
    let right = [0, 1, 2].map(|i| east[i] * c + north[i] * s);
    let back = [0, 1, 2].map(|i| east[i] * s - north[i] * c);
    [right, up, back]
}

/// A way to something without end as it is seen through the air (Sæmundsson, 1986).
fn lifted([x, y, z]: [f64; 3]) -> [f64; 3] {
    let flat = sqrt(x * x + z * z);
    if flat < 1e-9 {
        return [0.0, y.signum(), 0.0];
    }
    let high = atan2(y, flat) / DEGREE;
    // What is below the horizon is not seen at all, and the formula ends there.
    let part = ((high + 3.0) / 2.0).clamp(0.0, 1.0);
    let by = if part > 0.0 {
        let angle = (high + 10.3 / (high + 5.11)) * DEGREE;
        0.017 * cos(angle) / sin(angle) * part * part * (3.0 - 2.0 * part)
    } else {
        0.0
    };
    let high = (high + by.max(0.0)) * DEGREE;
    let flat = cos(high) / flat;
    [x * flat, sin(high), z * flat]
}
