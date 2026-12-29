use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt;

use kino_math::{Mat3, cos, sin};

use crate::PictureKey;

/// A photo of all that is around. In it, what is ahead is in the middle, what is behind is at its
/// left and right edges, and what is above is at the upper one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Photo {
    /// One that gives a level floor one lux, see [`crate::PictureShape::SKY`].
    pub picture: PictureKey,
    /// By how many degrees it is turned to the right.
    pub turn: f64,
    /// How many times as much light there is.
    pub lux: f32,
}

impl Photo {
    /// A way in the photo as one in the world.
    #[must_use]
    pub fn in_world(&self, way: [f64; 3]) -> [f64; 3] {
        turned(way, self.turn)
    }

    /// The other way around.
    #[must_use]
    pub fn from_world(&self, way: [f64; 3]) -> [f64; 3] {
        turned(way, -self.turn)
    }
}

/// So many degrees to the right, for somebody who stands upright.
fn turned([x, y, z]: [f64; 3], by: f64) -> [f64; 3] {
    let by = by.to_radians();
    let (s, c) = (sin(by), cos(by));
    [x * c - z * s, y, z * c + x * s]
}

/// What is seen behind everything where there is a sky. All light is in cd/m² and in the
/// primaries that everything is calculated in.
#[derive(Clone, PartialEq)]
pub struct Sky {
    /// The way to the sun, with length 1.
    pub sun: [f32; 3],
    /// How bright the sun itself is.
    pub disc: [f32; 3],
    /// Turns a way in the world into one among the stars.
    pub stars: Mat3,
    /// How much of the sky no cloud covers.
    pub clear: f32,
    /// The light from every direction. Each row is one height, from where the sun is to the other
    /// side: first those from the horizon up, and then those from there down.
    pub table: Vec<[f32; 3]>,
}

impl Sky {
    /// How many there are in a row of the table.
    pub const WIDE: usize = 48;
    /// How many rows go up.
    pub const ABOVE: usize = 64;
    /// How many go down.
    pub const BELOW: usize = 16;
    /// The sine of how far below the horizon the first of those is. In between nothing is
    /// calculated, because there the earth is round.
    pub const DIP: f64 = 0.0057;

    /// How bright it is straight above.
    #[must_use]
    pub fn zenith(&self) -> f32 {
        let at = (Self::ABOVE - 1) * Self::WIDE;
        self.table
            .get(at)
            .map_or(0.0, |[r, g, b]| r.max(*g).max(*b))
    }

    /// How high the ways of a row go, as a sine and a cosine. There are more of them near the
    /// horizon, where most changes.
    #[must_use]
    pub fn high(row: usize) -> [f64; 2] {
        let part = |n: usize, all: usize| {
            let part = n as f64 / (all - 1) as f64;
            part * part
        };
        let high = match row.checked_sub(Self::ABOVE) {
            None => part(row, Self::ABOVE) * FRAC_PI_2,
            Some(row) => -(Self::DIP + part(row, Self::BELOW) * (FRAC_PI_2 - Self::DIP)),
        };
        [sin(high), cos(high)]
    }

    /// How far around from the sun the ways of a column go. There are more of them near it.
    #[must_use]
    pub fn turn(at: usize) -> f64 {
        let part = at as f64 / (Self::WIDE - 1) as f64;
        part * part * PI
    }
}

impl fmt::Debug for Sky {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Two that differ anywhere look different, without thousands of numbers.
        let all = self.table.iter().flatten();
        let sum = all.fold(0xcbf2_9ce4_8422_2325_u64, |sum, x| {
            (sum ^ u64::from(x.to_bits())).wrapping_mul(0x0100_0000_01b3)
        });
        f.debug_struct("Sky")
            .field("sun", &self.sun)
            .field("disc", &self.disc)
            .field("stars", &self.stars)
            .field("clear", &self.clear)
            .field("table", &sum)
            .finish_non_exhaustive()
    }
}
