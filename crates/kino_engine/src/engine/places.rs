//! Where the lens is looked through, and from where on a lamp or a sun its light comes, when a frame
//! is the mean of several pictures.

use std::f64::consts::{FRAC_PI_4, TAU};

use kino_frame::{Lamp, Light, Moment};
use kino_math::{cos, cross, sin, sqrt, unit};

/// Places on something round, one for each picture. The lens and a sun are a disc, and have two
/// numbers for each. What shines of a lamp is a ball that looks like such a disc from everywhere.
pub(super) struct Places {
    lens: Vec<[f64; 3]>,
    suns: Vec<[f64; 3]>,
    lamps: Vec<[f64; 3]>,
    /// Which part of the circles is left for each picture to blur.
    pub blurs: f64,
}

impl Places {
    pub fn new(of: u32) -> Self {
        let all = |place: &dyn Fn(u32) -> [f64; 3], sides: f64| {
            let mut all: Vec<_> = (0..of).map(place).collect();
            spread(&mut all, sides);
            all
        };
        let disc = |[x, y]: [f64; 2]| [x, y, 0.0];
        Self {
            lens: all(&|n| disc(place([n, of])), 2.0),
            // What the lens or the light is next to a moment has to be by chance, or what moves
            // would have its shadow only from one side.
            suns: all(&|n| disc(place([shuffled(n, of, SUNS), of])), 2.0),
            lamps: all(
                &|n| in_ball(shuffled(n, of, SUNS), shuffled(n, of, LAMPS), of),
                3.0,
            ),
            blurs: sqrt(1.0 / f64::from(of.max(1))),
        }
    }

    /// This moment with its lights where the picture `n` has them. Each picture only blurs what lies
    /// between these places. Nothing changes with one alone.
    pub fn light(&self, moment: &mut Moment, n: u32) {
        let blurs = self.blurs as f32;
        for light in &mut moment.lights {
            match light {
                Light::Sun { toward, size, .. } => {
                    let Some(back) = unit(toward.map(f64::from)) else {
                        continue;
                    };
                    let [x, y, _] = self.suns[n as usize].map(|x| x * f64::from(*size));
                    let (right, up) = beside(back);
                    let to = [0, 1, 2].map(|i| back[i] + right[i] * x + up[i] * y);
                    if self.suns.len() > 1 {
                        *toward = to.map(|x| x as f32);
                    }
                    *size *= blurs;
                }
                Light::Lamp(Lamp {
                    at,
                    size,
                    blurs: left,
                    aside,
                    ..
                }) => {
                    let by = self.lamps[n as usize].map(|x| x * f64::from(*size));
                    *at = [0, 1, 2].map(|i| at[i] + by[i]);
                    *aside = by.map(|x| x as f32);
                    *left *= blurs;
                }
                Light::Around { .. } | Light::Photo(_) => {}
            }
        }
    }

    /// This moment through the place `n` of the lens. Nothing changes when all is sharp.
    pub fn look_through(&self, moment: &mut Moment, n: u32) {
        let [x, y, _] = self.lens[n as usize];
        let (at, blurs) = ([x, y], self.blurs);
        let Some(camera) = moment.camera.through(at, blurs) else {
            return;
        };
        moment.camera = camera;
        if let Some(opened) = &mut moment.opened {
            for camera in &mut opened.cameras {
                *camera = camera.through(at, blurs).unwrap_or(*camera);
            }
        }
    }
}

/// Two ways that stand on this one and on each other.
fn beside(back: [f64; 3]) -> ([f64; 3], [f64; 3]) {
    let up = if back[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let right = unit(cross(up, back)).unwrap_or([1.0, 0.0, 0.0]);
    (right, cross(back, right))
}

/// Puts the middle of all into the middle, and lets them reach as far as they should: around each is
/// a disc as large as its share, and together with that they are as far from the middle as all of the
/// disc is. That is a quarter along each side when it is squared.
fn spread(all: &mut [[f64; 3]], sides: f64) {
    let many = all.len() as f64;
    let sum = (all.iter()).fold([0.0; 3], |sum, at| [0, 1, 2].map(|i| sum[i] + at[i]));
    for at in &mut *all {
        *at = [0, 1, 2].map(|i| at[i] - sum[i] / many);
    }
    let far = all.iter().flatten().map(|x| x * x).sum::<f64>() / many;
    let left = sides / 4.0 * (1.0 - 1.0 / many);
    let wide = if far > 0.0 { sqrt(left / far) } else { 0.0 };
    for x in all.iter_mut().flatten() {
        *x *= wide;
    }
}

/// Which seeds the order of the lights has.
const SUNS: u32 = 0x9e37_79b9;
const LAMPS: u32 = 0x7f4a_7c15;

/// Another order of the numbers below `of`. What was in the same half, quarter … is so afterwards, so
/// any part of the time still has places from everywhere (Burley, "Practical hash-based Owen
/// scrambling", 2020).
fn shuffled(n: u32, of: u32, seed: u32) -> u32 {
    let bits = of.next_power_of_two().trailing_zeros();
    let one = |n: u32| {
        // Each bit is turned by what is said by those above it.
        (0..bits).rev().fold(0, |is, bit| {
            let above = u64::from(n >> bit >> 1) | 1 << 32 | u64::from(bit) << 40;
            let mixed = (above ^ u64::from(seed)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let turned = (mixed ^ mixed >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 63;
            is | (n >> bit & 1 ^ turned as u32) << bit
        })
    };
    // Whoever lands outside goes on from there, and comes back in some time.
    let mut is = one(n);
    while is >= of {
        is = one(is);
    }
    is
}

/// A place in a ball with a radius of 1 that looks like an even disc from everywhere: it is what is
/// seen of an even one on the ball that has a side more.
fn in_ball(n: u32, turn: u32, of: u32) -> [f64; 3] {
    let [x, y] = place([n, of]);
    let left = sqrt((1.0 - x * x - y * y).max(0.0));
    let turn = (f64::from(turn) + 0.5) / f64::from(of);
    [x, y, left * cos(TAU * turn)]
}

/// A place on a disc with a radius of 1. Any 2, 4, 8 … of them one after the other lie evenly on
/// it, so that they do so as well for any part of the time in which a frame is made (Sobol', 1967).
fn place([n, of]: [u32; 2]) -> [f64; 2] {
    let mut second = 0;
    let mut way = 1_u32 << 31;
    for bit in 0..32 {
        if n >> bit & 1 == 1 {
            second ^= way;
        }
        way ^= way >> 1;
    }
    // Each stands in the middle of what it is there for, and not at its corner.
    let half = 0.5 / f64::from(of.next_power_of_two());
    let [x, y] = [second, n.reverse_bits()]
        .map(|x| (f64::from(x) / f64::from(u32::MAX) + half).min(1.0) * 2.0 - 1.0);
    on_disc(x, y)
}

/// What lies beside each other on the square lies beside each other on the disc, and all of it
/// gets as much room (Shirley and Chiu, 1997).
fn on_disc(x: f64, y: f64) -> [f64; 2] {
    let (far, turn) = if x.abs() > y.abs() {
        (x, FRAC_PI_4 * y / x)
    } else if y == 0.0 {
        (0.0, 0.0)
    } else {
        (y, TAU / 4.0 - FRAC_PI_4 * x / y)
    };
    [far * cos(turn), far * sin(turn)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_part_of_them_lies_evenly_on_the_lens() {
        for from in [0, 16, 32, 48] {
            let all: Vec<_> = (from..from + 16).map(|n| place([n, 64])).collect();
            assert!(all.iter().all(|[x, y]| x * x + y * y <= 1.0));
            // One in each of sixteen parts that are equally large: four rings, four ways.
            let mut there = [false; 16];
            for [x, y] in &all {
                let ring = ((x * x + y * y) * 4.0) as usize;
                let way = usize::from(*x > 0.0) * 2 + usize::from(*y > 0.0);
                there[ring.min(3) * 4 + way] = true;
            }
            let many = there.iter().filter(|is| **is).count();
            assert!(many >= 12, "{from}: {many}");
        }
    }

    #[test]
    fn however_many_there_are_they_are_as_wide_as_what_they_are_on() {
        for of in 1..=70 {
            let places = Places::new(of);
            let many = f64::from(of);
            for (all, sides) in [(&places.lens, 2), (&places.suns, 2), (&places.lamps, 3)] {
                let mean = |is: &dyn Fn(&[f64; 3]) -> f64| all.iter().map(is).sum::<f64>() / many;
                assert!((0..3).all(|i| mean(&|at| at[i]).abs() < 1e-9));
                let far = mean(&|at| at.iter().map(|x| x * x).sum());
                let far = far / f64::from(sides) + 0.25 * places.blurs * places.blurs;
                assert!((far - 0.25).abs() < 1e-9, "{of}: {far}");
                let far = all.iter().map(|at| kino_math::length(*at));
                assert!(far.fold(0.0, f64::max) < 1.3, "{of}");
            }
        }
    }

    #[test]
    fn another_order_has_all_of_them_and_every_part_from_everywhere() {
        for of in 1..=130 {
            let mut all: Vec<_> = (0..of).map(|n| shuffled(n, of, SUNS)).collect();
            all.sort_unstable();
            assert!(all.into_iter().eq(0..of), "{of}");
        }
        for part in 0..4 {
            let mut all: Vec<_> = (part * 16..part * 16 + 16)
                .map(|n| shuffled(n, 64, LAMPS) / 16)
                .collect();
            all.dedup();
            assert_eq!(all.len(), 1);
        }
        let order = |seed| (0..16).map(|n| shuffled(n, 16, seed)).collect::<Vec<_>>();
        assert!(order(SUNS) != order(LAMPS) && order(SUNS) != (0..16).collect::<Vec<_>>());
    }

    /// From wherever a lamp is seen, as much of its light comes from each half of what is seen of it.
    #[test]
    fn a_lamp_looks_like_an_even_disc_from_everywhere() {
        let all: Vec<_> = (0..256)
            .map(|n| in_ball(shuffled(n, 256, SUNS), shuffled(n, 256, LAMPS), 256))
            .collect();
        for way in [
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.6, 0.0, 0.8],
            [0.0, 0.8, -0.6],
        ] {
            let within = all.iter().filter(|at| {
                let along = kino_math::dot(way, **at);
                let far = kino_math::length(**at);
                far * far - along * along < 0.5
            });
            let part = within.count() as f64 / 256.0;
            assert!((part - 0.5).abs() < 0.06, "{way:?}: {part}");
        }
    }
}
