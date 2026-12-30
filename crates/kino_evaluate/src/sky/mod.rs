//! The sky at an hour of a day: what is seen there, and how much light comes from it. What it is
//! made of is in the project, see [`kino_document::World`].

mod air;
mod bright;
mod hour;
mod photo;
#[cfg(test)]
mod tests;
mod way;

use std::f64::consts::PI;
use std::sync::{Arc, Mutex, PoisonError};

use kino_document::WorldExposure;
use kino_frame::Sky;
use kino_math::color::Space;
use kino_math::{Mat3, cos, sqrt};

use air::{Air, AirIs, Rgb, smooth};
pub(crate) use bright::{Own, ev_for, ev_of};
pub(crate) use hour::hour_of;
pub use hour::{SkyAt, SunSeen, hour_at, spot_of, suns_seen, world_of};
pub use photo::PhotoSky;
pub use way::Spot;

/// How many skies are kept, and how many sorts of air: what is seen on several screens at once,
/// and what several threads calculate.
const KEPT: [usize; 2] = [16, 8];

/// A sun at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunAt {
    /// The way to it in the scene, with length 1.
    pub toward: [f64; 3],
    /// Its light where no air is before it, in lux of red, green and blue.
    pub light: [f64; 3],
    /// The sine of half of what it takes up of the sky.
    pub radius: f64,
    /// Whether things throw shadows in it.
    pub shadows: bool,
}

/// Everything that a sky depends on.
#[derive(Clone, Debug, PartialEq)]
pub struct Hour {
    /// All that shine, the first one first.
    pub suns: Vec<SunAt>,
    /// Turns a way in the scene into one among the stars.
    pub stars: Mat3,
    /// How many times as bright as ours those are.
    pub starlight: f64,
    /// How many times as much floats in the air as on a clear day.
    pub haze: f64,
    /// How much of the sky is covered by clouds, up to 1, and how much of all light still comes
    /// through where they cover everything.
    pub clouds: f64,
    /// See `clouds`.
    pub through: f64,
    /// The air and the ground.
    pub air: AirIs,
    /// What is seen everywhere at any hour, in cd/m² of red, green and blue.
    pub night: [f64; 3],
    /// With which exposure a picture is taken under it.
    pub exposure: WorldExposure,
}

/// The light of a sun on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunLight {
    /// The way to it.
    pub toward: [f32; 3],
    /// How much of it comes onto what faces it, in lux.
    pub lux: f64,
    /// Its color, as bright as white.
    pub color: [f32; 3],
    /// The tangent of half of what it takes up of the sky.
    pub size: f32,
    /// Whether things throw shadows in it.
    pub shadows: bool,
}

/// The light of a sky. All colors are in the primaries that everything is calculated in.
#[derive(Clone, Debug, PartialEq)]
pub struct Shines {
    /// What is seen of it.
    pub sky: Arc<Sky>,
    /// The suns that send light, as they stand in [`Hour`].
    pub suns: Vec<SunLight>,
    /// How much light comes from the sky onto the ground, in lux, and its color.
    pub around: (f64, [f32; 3]),
    /// How bright the sky is above the horizon, in cd/m², for whoever looks one way after the
    /// other all around.
    pub(crate) views: [f64; bright::VIEWS],
}

/// The skies that were needed last, and what they are made with. That changes nothing but how long
/// it takes.
struct Skies {
    airs: Vec<(Made, Arc<Air>)>,
    last: Vec<(Hour, Shines)>,
}

/// Which air it is, how hazy that is, and for how large a sun.
type Made = (AirIs, f64, f64);

static SKIES: Mutex<Skies> = Mutex::new(Skies {
    airs: Vec::new(),
    last: Vec::new(),
});

/// What is kept of this, if anything. What was needed last stays the longest.
fn kept<K: PartialEq, T: Clone>(all: &mut Vec<(K, T)>, what: &K) -> Option<T> {
    let at = all.iter().position(|(is, _)| is == what)?;
    let is = all.remove(at);
    let found = is.1.clone();
    all.push(is);
    Some(found)
}

fn keep<K: PartialEq, T>(all: &mut Vec<(K, T)>, what: K, is: T, most: usize) {
    if all.iter().any(|(is, _)| *is == what) {
        return;
    }
    if all.len() >= most {
        all.remove(0);
    }
    all.push((what, is));
}

impl Hour {
    /// Suns that stand in the scene are where its own would be, one for the other, and the sky is
    /// as bright as with those. What the sky has no sun for lights it as it is itself.
    pub(crate) fn led_by(&mut self, suns: &[SunAt]) {
        let all = suns.iter().enumerate().map(|(n, sun)| SunAt {
            toward: sun.toward,
            ..*self.suns.get(n).unwrap_or(sun)
        });
        self.suns = all.take(Sky::MOST).collect();
    }

    /// The light of this sky.
    #[must_use]
    pub fn shines(&self) -> Shines {
        // Nobody waits here for what somebody else calculates.
        let there = || SKIES.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(is) = kept(&mut there().last, self) {
            return is;
        }
        let is = shines(self, &|radius| {
            let what = (self.air, self.haze, radius);
            let (found, like) = {
                let mut there = there();
                let like = |(is, _): &&(Made, Arc<Air>)| (is.0, is.1) == (what.0, what.1);
                let like = there.airs.iter().find(like).map(|(_, air)| Arc::clone(air));
                (kept(&mut there.airs, &what), like)
            };
            found.unwrap_or_else(|| {
                let air = Arc::new(Air::new(self.air, self.haze, radius, like.as_deref()));
                keep(&mut there().airs, what, Arc::clone(&air), KEPT[1]);
                air
            })
        });
        keep(&mut there().last, self.clone(), is.clone(), KEPT[0]);
        is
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

fn shines(hour: &Hour, air_for: &dyn Fn(f64) -> Arc<Air>) -> Shines {
    let clouds = hour.clouds;
    let dip = hour.air.dip();
    let high: Vec<[f64; 2]> = (0..Sky::ROWS).map(|row| Sky::high(row, dip)).collect();
    // Where there is no sun it is as if one were there that sends nothing.
    let none = [SunAt {
        toward: [0.0, 1.0, 0.0],
        light: [0.0; 3],
        radius: 1e-3,
        shadows: false,
    }];
    let all = if hour.suns.is_empty() {
        &none[..]
    } else {
        &hour.suns
    };
    let (mut suns, mut lights) = (Vec::new(), Vec::new());
    let mut around = [0.0; 3];
    for (n, sun) in all.iter().enumerate() {
        let air = air_for(sun.radius);
        let night = if n == 0 { hour.night } else { [0.0; 3] };
        let (direct, seen) = under(&air, hour, sun, night, &high);
        let its = onto(&seen, &high);
        around = [0, 1, 2].map(|i| around[i] + its[i]);
        let direct = direct.map(|x| x * (1.0 - clouds));
        // What the sun sends comes from so small a part of the sky.
        let disc = direct.map(|x| x / (PI * sun.radius * sun.radius));
        let toward = sun.toward.map(|x| x as f32);
        suns.push(kino_frame::SkySun {
            toward,
            disc: primaries(disc),
            radius: sun.radius as f32,
            table: seen.into_iter().map(primaries).collect(),
        });
        let (lux, color) = split(direct);
        if lux > 0.0 {
            lights.push(SunLight {
                toward,
                lux,
                color,
                size: (sun.radius / sqrt(1.0 - sun.radius * sun.radius)) as f32,
                shadows: sun.shadows,
            });
        }
    }
    let views = bright::views(&suns);
    Shines {
        views,
        suns: lights,
        around: split(around),
        sky: Arc::new(Sky {
            suns,
            stars: hour.stars,
            starlight: hour.starlight as f32,
            clear: (1.0 - clouds) as f32,
            dip: dip as f32,
        }),
    }
}

/// What comes from a sun by itself, and what is seen of the sky in its light. Light only adds up,
/// so with many suns each one has its own.
fn under(air: &Air, hour: &Hour, sun: &SunAt, night: Rgb, high: &[[f64; 2]]) -> (Rgb, Vec<Rgb>) {
    let y = sun.toward[1];
    let clouds = hour.clouds;
    let direct = air.arrives(y);
    let direct = [0, 1, 2].map(|i| direct[i] * sun.light[i]);
    let mut clear = Vec::with_capacity(Sky::ROWS * Sky::WIDE);
    for [up, flat] in high {
        let flat = flat * sqrt((1.0 - y * y).max(0.0));
        let angles = (0..Sky::WIDE).map(|at| (up * y + flat * cos(Sky::turn(at))).clamp(-1.0, 1.0));
        air.seen(*up, y, angles, &mut clear);
    }
    let clear: Vec<Rgb> = (clear.into_iter())
        .map(|is| [0, 1, 2].map(|i| is[i] * sun.light[i]))
        .collect();
    let below = onto(&clear, high);
    // White clouds, of which the lower ones are darker (Moon and Spencer, 1942).
    let all = (bright(direct) * y.max(0.0) + bright(below)) * hour.through;
    let cover = |y: f64| all * 9.0 / (7.0 * PI) * (1.0 + 2.0 * y.max(0.0)) / 3.0;
    let ground = all / PI;
    let seen = (clear.iter().enumerate())
        .map(|(at, is)| {
            let row = at / Sky::WIDE;
            let [y, _] = high[row];
            let far = 1.0 - 0.8 * smooth(-y * 20.0);
            [0, 1, 2].map(|i| {
                let gray = match row < Sky::ABOVE {
                    true => cover(y),
                    // Far away the ground is lost in what lies over it.
                    false => {
                        let near = smooth(-y * 8.0);
                        cover(0.0) + (ground * hour.air.color[i] - cover(0.0)) * near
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
    (direct, seen)
}

/// How much light such a sky sends onto the ground, in lux.
fn onto(table: &[Rgb], high: &[[f64; 2]]) -> Rgb {
    let mut all = [0.0; 3];
    // Each part between two rows and two columns with what is in its middle, more or less.
    for row in 0..Sky::ABOVE - 1 {
        let [low, up] = [high[row][0], high[row + 1][0]];
        let weight = (up * up - low * low) / 2.0;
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
