//! Sounds with another number of samples in a second.
//!
//! What stands between two samples is found with a sine cardinal in the window of Kaiser. Its
//! middle is right on the place that is asked for, so nothing comes later than it was.

use std::f64::consts::PI;

use kino_math::{sin, sqrt};

/// So many samples on each side of a place count, where the file has fewer than are wanted.
/// With them whatever is below nine tenths of what can be heard stays as it is, and from eleven
/// tenths on nothing is left: 130 dB less.
const SIDE: usize = 48;
const BETA: f64 = 13.4;
/// More places than this between two samples are not kept. What is between two of these is as good
/// as on a straight line.
const MOST_PLACES: i64 = 2048;
/// So many numbers are added beside each other.
const LANES: usize = 8;

/// How to get from one number of samples in a second to another one.
pub struct Rate {
    /// How many samples in a second the file has.
    pub from: u32,
    /// How many are wanted.
    pub to: u32,
    /// Every `down` samples of the file are `up` of the other ones.
    up: i64,
    down: i64,
    /// How many samples before a place count, and as many after it.
    side: usize,
    /// So many numbers for each place between two samples, and for the place of the next one.
    weights: Vec<f32>,
    places: i64,
}

impl Rate {
    /// Both have to be more than 0.
    #[must_use]
    pub fn new(from: u32, to: u32) -> Self {
        let whole = common(from, to);
        let [up, down] = [to / whole, from / whole].map(i64::from);
        // What the other ones cannot have would be heard as something else.
        let less = (f64::from(to) / f64::from(from)).min(1.0);
        let side = (SIDE as f64 / less).ceil() as usize;
        let side = side.next_multiple_of(LANES / 2);
        let places = up.min(MOST_PLACES);
        let weights = (0..=places).flat_map(|place| {
            let place = place as f64 / places as f64;
            let all = (0..side * 2).map(move |i| {
                let far = i as f64 - (side as f64 - 1.0) - place;
                weight(far * less, far / side as f64)
            });
            // So that what does not change at all is not changed at all.
            let sum: f64 = all.clone().sum();
            all.map(move |weight| (weight / sum) as f32)
        });
        Self {
            from,
            to,
            up,
            down,
            side,
            weights: weights.collect(),
            places,
        }
    }

    /// How many samples there are, when a file has so many.
    #[must_use]
    pub fn count(&self, frames: i64) -> i64 {
        let all = i128::from(frames) * i128::from(self.up);
        let count = (all + i128::from(self.down) - 1).div_euclid(i128::from(self.down));
        i64::try_from(count).unwrap_or(i64::MAX)
    }

    /// The samples of the file that are needed for so many from `first` on: from where, and how
    /// many.
    pub fn needs(&self, first: i64, many: usize) -> (i64, usize) {
        let before = self.side as i64 - 1;
        let from = self.place(first).0 - before;
        let last = self.place(first + many as i64 - 1).0 + self.side as i64;
        (from, (last - from + 1) as usize)
    }

    /// The sample of the file before this one, and how far behind that it is, in parts of which
    /// `up` are one.
    fn place(&self, at: i64) -> (i64, i64) {
        let at = i128::from(at) * i128::from(self.down);
        let up = i128::from(self.up);
        let before = i64::try_from(at.div_euclid(up)).unwrap_or(i64::MAX / 2);
        (before, at.rem_euclid(up) as i64)
    }

    /// Makes the samples from `first` on out of those that they [need](Self::needs). Of `to` only
    /// every `step`th one is written.
    pub fn change(&self, first: i64, line: &[f32], to: &mut [f32], step: usize) {
        let (from, _) = self.needs(first, 1);
        let wide = self.side * 2;
        for (at, to) in (first..).zip(to.iter_mut().step_by(step)) {
            let (before, over) = self.place(at);
            let begins = (before - (self.side as i64 - 1) - from) as usize;
            let line = &line[begins..begins + wide];
            // Which of the kept places that is, and how far it is on the way to the next one.
            let (place, rest) = if self.up == self.places {
                (over, 0)
            } else {
                let all = over * self.places;
                (all / self.up, all % self.up)
            };
            let of = |place: i64| &self.weights[place as usize * wide..][..wide];
            let is = dot(line, of(place));
            *to = if rest == 0 {
                is
            } else {
                let far = (rest as f64 / self.up as f64) as f32;
                is + (dot(line, of(place + 1)) - is) * far
            };
        }
    }
}

/// How much a sample counts that is `far` away, where the window goes from -1 to 1.
fn weight(far: f64, window: f64) -> f64 {
    let sinc = if far == 0.0 {
        1.0
    } else {
        sin(PI * far) / (PI * far)
    };
    let inside = 1.0 - window * window;
    if inside < 0.0 {
        return 0.0;
    }
    sinc * bessel(BETA * sqrt(inside))
}

/// The modified Bessel function of the first kind and of order zero.
fn bessel(x: f64) -> f64 {
    let (mut sum, mut part) = (1.0, 1.0);
    for n in 1..64 {
        let half = x / 2.0 / f64::from(n);
        part *= half * half;
        sum += part;
    }
    sum
}

/// The numbers are added in the same order everywhere, whether a machine can add several at once
/// or not.
fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut sums = [0.0; LANES];
    for (a, b) in a
        .as_chunks::<LANES>()
        .0
        .iter()
        .zip(b.as_chunks::<LANES>().0)
    {
        for i in 0..LANES {
            sums[i] += a[i] * b[i];
        }
    }
    let [a, b, c, d, e, f, g, h] = sums;
    ((a + e) + (b + f)) + ((c + g) + (d + h))
}

/// The largest number that both can be divided by.
fn common(a: u32, b: u32) -> u32 {
    if b == 0 { a.max(1) } else { common(b, a % b) }
}
