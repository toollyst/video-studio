//! The sky at an hour of a day: what is seen there, and how much light comes from it.

mod air;
mod bright;
mod hour;
mod photo;
mod sun;
#[cfg(test)]
mod tests;

use std::f64::consts::PI;
use std::sync::Arc;

use kino_frame::Sky;
use kino_math::color::Space;
use kino_math::{cos, sqrt};

use air::{Air, RADIUS, Rgb, smooth};
#[cfg(test)]
pub(crate) use bright::on_floor;
pub(crate) use bright::{Own, ev_for, ev_of};
pub(crate) use hour::hour_of;
pub use hour::{SOMEWHERE, SkyAt, earth_of, hour_at};
pub use photo::PhotoSky;
pub use sun::{Earth, Heaven};

/// The light of the sun outside of the air, in lux.
const SUN: f64 = 122_000.0;
/// What comes from a night with a moon, which is not seen itself, in lux. It is there at any hour.
const NIGHT: f64 = 0.25;
const NIGHT_COLOR: Rgb = [0.55, 0.95, 1.7];
/// So much of the light of a clear day comes through clouds that cover everything.
const THROUGH: f64 = 0.18;
/// How many skies are kept: that of the scene, and of others that are shown beside it.
const KEPT: usize = 4;

/// Everything that a sky depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hour {
    /// Where the sun is, and how the stars are turned.
    pub heaven: Heaven,
    /// How many times as much floats in the air as on a clear day.
    pub haze: f64,
    /// How much of the sky is covered by clouds, up to 1.
    pub clouds: f64,
}

/// The light of a sky. All colors are in the primaries that everything is calculated in.
#[derive(Clone, Debug, PartialEq)]
pub struct Shines {
    /// What is seen of it.
    pub sky: Arc<Sky>,
    /// How much light comes from the sun onto what faces it, in lux, and its color.
    pub sun: (f64, [f32; 3]),
    /// The same for what comes from the sky onto the ground.
    pub around: (f64, [f32; 3]),
}

/// The skies that were needed last. That changes nothing but how long it takes.
#[derive(Debug, Default)]
pub struct Skies {
    air: Option<(f64, Air)>,
    last: Vec<(Hour, Shines)>,
}

impl Skies {
    /// The light of a sky at an hour.
    pub fn at(&mut self, hour: &Hour) -> Shines {
        if let Some(at) = self.last.iter().position(|(is, _)| is == hour) {
            let is = self.last.remove(at);
            self.last.push(is);
        } else {
            let air = match self.air.take() {
                Some((haze, air)) if haze == hour.haze => air,
                _ => Air::new(hour.haze),
            };
            let shines = shines(&air, hour);
            self.air = Some((hour.haze, air));
            if self.last.len() == KEPT {
                self.last.remove(0);
            }
            self.last.push((*hour, shines));
        }
        self.last[self.last.len() - 1].1.clone()
    }
}

/// How bright a color of light is.
fn bright([r, g, b]: Rgb) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// How much it is, and its color, which is as bright as white.
fn split(light: Rgb) -> (f64, [f32; 3]) {
    let much = bright(light);
    let color = match much > 0.0 {
        true => light.map(|x| x / much),
        false => [1.0; 3],
    };
    (much, primaries(color))
}

fn primaries(light: Rgb) -> [f32; 3] {
    Space::Linear.to_acescg(light).map(|x| x.max(0.0) as f32)
}

fn shines(air: &Air, hour: &Hour) -> Shines {
    let high = hour.heaven.sun[1];
    let clouds = hour.clouds;
    let direct = air.arrives(high).map(|x| x * SUN);
    let mut clear = Vec::with_capacity((Sky::ABOVE + Sky::BELOW) * Sky::WIDE);
    for row in 0..Sky::ABOVE + Sky::BELOW {
        let [y, flat] = Sky::high(row);
        let flat = flat * sqrt((1.0 - high * high).max(0.0));
        let angles =
            (0..Sky::WIDE).map(|at| (y * high + flat * cos(Sky::turn(at))).clamp(-1.0, 1.0));
        air.seen(y, high, angles, &mut clear);
    }
    let clear: Vec<Rgb> = clear.into_iter().map(|is| is.map(|x| x * SUN)).collect();
    let night = NIGHT / PI / bright(NIGHT_COLOR);
    let night = NIGHT_COLOR.map(|x| x * night);
    let below = onto(&clear);
    // White clouds, of which the lower ones are darker (Moon and Spencer, 1942).
    let all = (bright(direct) * high.max(0.0) + bright(below)) * THROUGH;
    let cover = |y: f64| all * 9.0 / (7.0 * PI) * (1.0 + 2.0 * y.max(0.0)) / 3.0;
    let ground = all / PI;
    let seen: Vec<Rgb> = (clear.iter().enumerate())
        .map(|(at, is)| {
            let row = at / Sky::WIDE;
            let [y, _] = Sky::high(row);
            let far = 1.0 - 0.8 * smooth(-y * 20.0);
            [0, 1, 2].map(|i| {
                let gray = match row < Sky::ABOVE {
                    true => cover(y),
                    // Far away the ground is lost in what lies over it.
                    false => {
                        let near = smooth(-y * 8.0);
                        cover(0.0) + (ground * air::EARTH[i] - cover(0.0)) * near
                    }
                };
                // So is it in clear air, only further away.
                let clear = match row < Sky::ABOVE {
                    true => is[i],
                    false => {
                        let over = clear[at % Sky::WIDE][i];
                        over + (is[i] - over) * smooth(-y * 20.0)
                    }
                };
                clear + (gray - clear) * clouds + night[i] * far
            })
        })
        .collect();
    let direct = direct.map(|x| x * (1.0 - clouds));
    // What the sun sends comes from so small a part of the sky.
    let disc = direct.map(|x| x / (PI * RADIUS * RADIUS));
    let [x, y, z] = hour.heaven.sun.map(|x| x as f32);
    Shines {
        sun: split(direct),
        around: split(onto(&seen)),
        sky: Arc::new(Sky {
            sun: [x, y, z],
            disc: primaries(disc),
            stars: hour.heaven.stars,
            clear: (1.0 - clouds) as f32,
            table: seen.into_iter().map(primaries).collect(),
        }),
    }
}

/// How much light such a sky sends onto the ground, in lux.
fn onto(table: &[Rgb]) -> Rgb {
    let mut all = [0.0; 3];
    // Each part between two rows and two columns with what is in its middle, more or less.
    for row in 0..Sky::ABOVE - 1 {
        let [low, high] = [Sky::high(row)[0], Sky::high(row + 1)[0]];
        let weight = (high * high - low * low) / 2.0;
        for at in 0..Sky::WIDE - 1 {
            // Both halves of the sky are the same.
            let wide = 2.0 * (Sky::turn(at + 1) - Sky::turn(at));
            let corner = |row: usize, at: usize| table[row * Sky::WIDE + at];
            for (i, all) in all.iter_mut().enumerate() {
                let four = corner(row, at)[i]
                    + corner(row, at + 1)[i]
                    + corner(row + 1, at)[i]
                    + corner(row + 1, at + 1)[i];
                *all += four / 4.0 * weight * wide;
            }
        }
    }
    all
}
