//! Turns spectra into sound, for everything that is packed that way, and lets the windows of AAC
//! follow each other (ISO/IEC 14496-3, 4.6.11).

use std::f64::consts::PI;

use kino_math::{cos, pow, sin, sqrt};

/// So many samples come out of a packet, for each channel.
pub const EACH: usize = 1024;
/// So many are in one of its eight short windows.
pub const SHORT: usize = EACH / 8;
/// Where the first short window begins to rise, and how long nothing changes beside it.
const FLAT: usize = (EACH - SHORT) / 2;

type Two = [f64; 2];

/// How the windows of a packet follow each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Windows {
    /// A long one.
    #[default]
    Long,
    /// A long one that ends like a short one.
    Start,
    /// Eight short ones.
    Eight,
    /// A long one that begins like a short one.
    Stop,
}

/// What is left of a channel for the packet that comes next.
#[derive(Clone)]
pub struct Rest {
    sound: [f64; EACH],
    /// Whether its last window was one of Kaiser.
    is_round: bool,
}

impl Rest {
    pub fn new() -> Self {
        Self {
            sound: [0.0; EACH],
            is_round: false,
        }
    }
}

/// Turns spectra with so many numbers into twice as many samples.
pub struct Turn {
    /// Turns a number before and after everything else.
    around: Vec<Two>,
    /// The steps of a circle.
    steps: Vec<Two>,
}

/// One of the two lengths of windows, and how both kinds of them rise.
struct Size {
    turn: Turn,
    rising: [Vec<f64>; 2],
}

/// What is needed for the windows of AAC.
pub struct Waves {
    long: Size,
    short: Size,
}

impl Waves {
    pub fn new() -> Self {
        Self {
            long: Size::new(EACH, 4.0),
            short: Size::new(SHORT, 6.0),
        }
    }

    /// The samples of one channel out of its spectrum. They follow those of the packet before it.
    pub fn sound(
        &self,
        windows: Windows,
        is_round: bool,
        spectrum: &[f64],
        rest: &mut Rest,
    ) -> [f64; EACH] {
        let mut both = [0.0; 2 * EACH];
        let kinds = [rest.is_round, is_round].map(usize::from);
        if windows == Windows::Eight {
            let short = &self.short;
            for (i, spectrum) in spectrum.as_chunks::<SHORT>().0.iter().enumerate() {
                let mut one = [0.0; 2 * SHORT];
                short.turn.back(spectrum, &mut one, 1.0 / SHORT as f64);
                let before = if i == 0 { kinds[0] } else { kinds[1] };
                let rising = [before, kinds[1]].map(|kind| &short.rising[kind]);
                window(&mut one, rising[0], rising[1]);
                for (to, x) in both[FLAT + i * SHORT..].iter_mut().zip(one) {
                    *to += x;
                }
            }
        } else {
            self.long.turn.back(spectrum, &mut both, 1.0 / EACH as f64);
            let (from, to) = match windows {
                Windows::Start => (&self.long, &self.short),
                Windows::Stop => (&self.short, &self.long),
                _ => (&self.long, &self.long),
            };
            window(&mut both, &from.rising[kinds[0]], &to.rising[kinds[1]]);
        }
        let (first, second) = both.split_at(EACH);
        let sound = std::array::from_fn(|i| rest.sound[i] + first[i]);
        rest.sound.copy_from_slice(second);
        rest.is_round = is_round;
        sound
    }

    /// The other way: the spectrum of twice as many samples. These windows rise like a sine.
    pub fn spectrum(&self, windows: Windows, sound: &[f64]) -> Vec<f64> {
        let mut spectrum = vec![0.0; EACH];
        let [long, short] = [&self.long, &self.short].map(|size| &size.rising[0][..]);
        if windows == Windows::Eight {
            for (i, to) in spectrum.as_chunks_mut::<SHORT>().0.iter_mut().enumerate() {
                let mut one = sound[FLAT + i * SHORT..][..2 * SHORT].to_vec();
                window(&mut one, short, short);
                self.short.turn.forth(&one, to);
            }
            return spectrum;
        }
        let mut both = sound.to_vec();
        let [rising, falling] = match windows {
            Windows::Start => [long, short],
            Windows::Stop => [short, long],
            _ => [long, long],
        };
        window(&mut both, rising, falling);
        self.long.turn.forth(&both, &mut spectrum);
        spectrum
    }
}

/// Lets samples rise in the middle of their first half and fall in that of the second one.
pub fn window(both: &mut [f64], rising: &[f64], falling: &[f64]) {
    let half = both.len() / 2;
    let (first, second) = both.split_at_mut(half);
    let edge = |shape: &[f64]| (half - shape.len()) / 2;
    let (silent, sounds) = first.split_at_mut(edge(rising));
    silent.fill(0.0);
    for (x, by) in sounds.iter_mut().zip(rising) {
        *x *= by;
    }
    let (sounds, silent) = second.split_at_mut(half - edge(falling));
    silent.fill(0.0);
    for (x, by) in sounds.iter_mut().rev().zip(falling) {
        *x *= by;
    }
}

fn plus(a: Two, b: Two) -> Two {
    [a[0] + b[0], a[1] + b[1]]
}

fn minus(a: Two, b: Two) -> Two {
    [a[0] - b[0], a[1] - b[1]]
}

fn times(a: Two, b: Two) -> Two {
    [a[0] * b[0] - a[1] * b[1], a[0] * b[1] + a[1] * b[0]]
}

impl Size {
    /// The window of Kaiser has this `alpha`.
    fn new(half: usize, alpha: f64) -> Self {
        let sine = (0..half).map(|n| sin(PI / (2.0 * half as f64) * (n as f64 + 0.5)));
        Self {
            turn: Turn::new(half),
            rising: [sine.collect(), kaiser(half, alpha)],
        }
    }
}

impl Turn {
    /// For spectra with `half` numbers, which is a power of two, or that a few times.
    pub fn new(half: usize) -> Self {
        let circle = |part: f64| [cos(2.0 * PI * part), sin(2.0 * PI * part)];
        let (whole, few) = (2.0 * half as f64, half / 2);
        let around = (0..few).map(|k| circle((k as f64 + 0.125) / whole));
        let steps = (0..few).map(|k| circle(k as f64 / few as f64));
        Self {
            around: around.collect(),
            steps: steps.collect(),
        }
    }

    /// What `spectrum` sounds like: the sum of a cosine for each of its numbers, `by` times as
    /// loud, found with a fast Fourier transform of a quarter of the length.
    pub fn back(&self, spectrum: &[f64], to: &mut [f64], by: f64) {
        let half = spectrum.len();
        let few = half / 2;
        let mut all = vec![[0.0; 2]; few];
        let (bits, odd) = (few.trailing_zeros(), few >> few.trailing_zeros());
        let forth = spectrum.iter().step_by(2);
        let back = spectrum.iter().rev().step_by(2);
        for (k, ((x, y), turn)) in back.zip(forth).zip(&self.around).enumerate() {
            let two = [x * by, y * by];
            // In the order in which the transform needs them.
            let place = (k as u32).reverse_bits() >> (32 - bits);
            all[place as usize * odd + (k >> bits)] = times(two, *turn);
        }
        self.whirl(&mut all);
        for (two, turn) in all.iter_mut().zip(&self.around) {
            *two = times(*two, *turn);
        }
        let quarter = few / 2;
        let last = few - 1;
        for k in 0..quarter {
            // The second quarter mirrors the first one, and the fourth one the third one.
            to[2 * k] = all[quarter + k][1];
            to[2 * k + 1] = -all[quarter - 1 - k][0];
            to[few + 2 * k] = all[k][0];
            to[few + 2 * k + 1] = -all[last - k][1];
            to[half + 2 * k] = all[quarter + k][0];
            to[half + 2 * k + 1] = -all[quarter - 1 - k][1];
            to[half + few + 2 * k] = -all[k][1];
            to[half + few + 2 * k + 1] = all[last - k][0];
        }
    }

    /// The other way: how much of each cosine is in these samples, twice.
    fn forth(&self, both: &[f64], spectrum: &mut [f64]) {
        let half = spectrum.len();
        let (quarter, last) = (half / 2, half * 3 / 2);
        // Four parts of the samples are folded onto two, and these are turned as they always are.
        let folded: Vec<f64> = (0..half)
            .map(|i| match i.checked_sub(quarter) {
                Some(more) => both[more] - both[last - 1 - i],
                None => -both[last - 1 - i] - both[last + i],
            })
            .collect();
        let mut to = vec![0.0; 2 * half];
        self.back(&folded, &mut to, 2.0);
        for (i, x) in spectrum.iter_mut().enumerate() {
            *x = match i.checked_sub(quarter) {
                Some(more) => to[more],
                None => -to[last - 1 - i],
            };
        }
    }

    /// A fast Fourier transform, four parts at once as long as there are four.
    fn whirl(&self, all: &mut [Two]) {
        let len = all.len();
        let mut each = len >> len.trailing_zeros();
        if each > 1 {
            let mut old = vec![[0.0; 2]; each];
            for some in all.chunks_exact_mut(each) {
                old.copy_from_slice(some);
                for (k, to) in some.iter_mut().enumerate() {
                    let turned =
                        |(n, x): (usize, &Two)| times(*x, self.steps[n * k % each * (len / each)]);
                    *to = old.iter().enumerate().map(turned).fold([0.0; 2], plus);
                }
            }
        }
        if len.trailing_zeros() % 2 == 1 {
            for block in all.chunks_exact_mut(2 * each) {
                let (first, second) = block.split_at_mut(each);
                for (i, (a, b)) in first.iter_mut().zip(second).enumerate() {
                    if i > 0 {
                        *b = times(*b, self.steps[i * (len / (2 * each))]);
                    }
                    (*a, *b) = (plus(*a, *b), minus(*a, *b));
                }
            }
            each *= 2;
        }
        while each < all.len() {
            let step = all.len() / (4 * each);
            for block in all.chunks_exact_mut(4 * each) {
                let (first, second) = block.split_at_mut(2 * each);
                let (first, second) = (first.split_at_mut(each), second.split_at_mut(each));
                let first = first.0.iter_mut().zip(first.1);
                let second = second.0.iter_mut().zip(second.1);
                for (i, ((a, b), (c, d))) in first.zip(second).enumerate() {
                    let turned = |x: Two, by: usize| times(x, self.steps[by * i * step]);
                    let [x, y, z] = [turned(*b, 2), turned(*c, 1), turned(*d, 3)];
                    let (sum, less) = (plus(*a, x), minus(*a, x));
                    let (more, aside) = (plus(y, z), minus(y, z));
                    let aside = [-aside[1], aside[0]];
                    (*a, *b) = (plus(sum, more), plus(less, aside));
                    (*c, *d) = (minus(sum, more), minus(less, aside));
                }
            }
            each *= 4;
        }
    }
}

/// How a window of Kaiser and Bessel with `half` samples on each side rises.
fn kaiser(half: usize, alpha: f64) -> Vec<f64> {
    let middle = half as f64 / 2.0;
    let bessel = |n: usize| {
        let far = (n as f64 - middle) / middle;
        let square = pow(PI * alpha / 2.0, 2.0) * (1.0 - far * far);
        let (mut part, mut sum) = (1.0, 1.0);
        for i in 1..60 {
            part *= square / f64::from(i * i);
            sum += part;
        }
        sum
    };
    let mut sum = 0.0;
    let mut all: Vec<f64> = (0..half)
        .map(|n| {
            sum += bessel(n);
            sum
        })
        .collect();
    sum += bessel(half);
    all.iter_mut().for_each(|x| *x = sqrt(*x / sum));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fast_way_is_the_same_as_the_long_one() {
        for half in [32, SHORT, 512, EACH, 4096, 120, 240, 480, 960] {
            let turn = Turn::new(half);
            let spectrum: Vec<f64> = (0..half)
                .map(|k| ((k * 7919 % 1009) as f64 - 500.0) * 3.0)
                .collect();
            let mut to = vec![0.0; 2 * half];
            turn.back(&spectrum, &mut to, 1.0 / half as f64);
            let whole = 2.0 * half as f64;
            let middle = f64::midpoint(half as f64, 1.0);
            for n in (0..2 * half).step_by(13) {
                let each = spectrum.iter().enumerate().map(|(k, x)| {
                    x * cos(2.0 * PI / whole * (n as f64 + middle) * (k as f64 + 0.5))
                });
                let is = 2.0 / whole * each.sum::<f64>();
                assert!((is - to[n]).abs() < 1e-8, "{half} {n}: {is} {}", to[n]);
            }
        }
    }

    #[test]
    fn what_falls_and_what_rises_are_one_together() {
        for size in [Size::new(EACH, 4.0), Size::new(SHORT, 6.0)] {
            for rising in &size.rising {
                for (a, b) in rising.iter().zip(rising.iter().rev()) {
                    assert!((a * a + b * b - 1.0).abs() < 1e-12);
                }
            }
        }
    }
}
