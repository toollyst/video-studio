//! Where the lens is looked through when a frame is the mean of several pictures.

use std::f64::consts::{FRAC_PI_4, TAU};

use kino_frame::Moment;
use kino_math::{cos, sin, sqrt};

/// Places on a lens, one for each picture.
pub(super) struct LensPlaces {
    of: u32,
    /// Where the middle of them lies.
    middle: [f64; 2],
    /// By how much to spread them.
    wide: f64,
    /// Which part of the circles is left for each picture to blur.
    blurs: f64,
}

impl LensPlaces {
    pub fn new(of: u32) -> Self {
        let many = f64::from(of.max(1));
        let all = || (0..of).map(|n| place([n, of]));
        let sum = all().fold([0.0; 2], |sum, at| [0, 1].map(|i| sum[i] + at[i]));
        let middle = sum.map(|x| x / many);
        let far = |at: [f64; 2]| (at[0] - middle[0]).powi(2) + (at[1] - middle[1]).powi(2);
        let far = all().map(far).sum::<f64>() / many;
        // A disc as large as its share of the lens is around each of them. Together they are as
        // far from the middle as all of the lens is, which is a half when that is squared.
        let left = 0.5 * (1.0 - 1.0 / many);
        Self {
            of,
            middle,
            wide: if far > 0.0 { sqrt(left / far) } else { 0.0 },
            blurs: sqrt(1.0 / many),
        }
    }

    fn at(&self, n: u32) -> [f64; 2] {
        let at = place([n, self.of]);
        [0, 1].map(|i| (at[i] - self.middle[i]) * self.wide)
    }

    /// This moment through the place `n`. Each picture only blurs what lies between the places.
    /// Nothing changes when all is sharp.
    pub fn look_through(&self, moment: &mut Moment, n: u32) {
        let (at, blurs) = (self.at(n), self.blurs);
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
    fn however_many_there_are_they_are_as_wide_as_the_lens() {
        for of in 1..=70 {
            let places = LensPlaces::new(of);
            let all: Vec<_> = (0..of).map(|n| places.at(n)).collect();
            let mean = |is: fn(&[f64; 2]) -> f64| all.iter().map(is).sum::<f64>() / f64::from(of);
            assert!(mean(|at| at[0]).abs() < 1e-9 && mean(|at| at[1]).abs() < 1e-9);
            let far = mean(|[x, y]| x * x + y * y) + 0.5 * places.blurs * places.blurs;
            assert!((far - 0.5).abs() < 1e-9, "{of}: {far}");
            let farthest = all
                .iter()
                .map(|[x, y]| sqrt(x * x + y * y))
                .fold(0.0, f64::max);
            assert!(farthest < 1.2, "{of}: {farthest}");
        }
    }
}
