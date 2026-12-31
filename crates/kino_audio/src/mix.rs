//! Many sounds become one: a sound goes into a bus, that into another one, and in the end there
//! is a left and a right side.
//!
//! Nothing here remembers what was before, so every part of a film sounds the same, whoever asks
//! for it and in which pieces.

use std::f64::consts::FRAC_PI_2;
use std::ops::Range;

use kino_frame::{Heard, Sounding};
use kino_math::sin;

use crate::packets::{Reading, Sound};
use crate::rate::Rate;

/// So many moments are mixed at once.
const BLOCK: usize = 480;

/// A file, what is in it, and how it gets as many samples in a second as the film has. A file that
/// has them already does without that.
pub type Opened<'a> = (&'a Sound, &'a [u8], Option<&'a Rate>);

/// One of the sounds with its file.
struct Voice<'a> {
    is: &'a Sounding,
    file: Reading<'a>,
    /// Where in the film it ends.
    end: i64,
    /// Where all of it would begin and end if nothing of it was cut off. Whoever cut it did not
    /// know how much is in the file, and nothing goes on after that.
    whole: [i64; 2],
    /// How much of each channel goes to the left and to the right.
    sides: Vec<[f32; 2]>,
}

/// Mixes the sounds of a film.
pub struct Mixer<'a> {
    heard: &'a Heard,
    voices: Vec<Voice<'a>>,
    /// What comes together in each bus.
    sums: Vec<Vec<[f32; 2]>>,
    samples: Vec<f32>,
}

impl<'a> Mixer<'a> {
    /// For a `part` of the film: of all the sounds of a long one only a few are heard in it.
    /// `find` gives the file with this hash. A sound without one is silent.
    pub fn new(
        heard: &'a Heard,
        part: Range<i64>,
        find: &dyn Fn(&str) -> Option<Opened<'a>>,
    ) -> Self {
        let voices = heard.sounds.iter().filter_map(|is| {
            let end = is.start.saturating_add(is.len.unwrap_or(i64::MAX).max(0));
            if part.end <= is.start || end <= part.start {
                return None;
            }
            let (sound, bytes, rate) = find(&is.file)?;
            let has = rate.map_or(sound.rate, |rate| rate.to);
            let file = (has == heard.rate).then(|| Reading::new(sound, bytes, rate))?;
            let left = file.frames().saturating_sub(is.from);
            let most = is.start.saturating_add(left);
            let end = is
                .start
                .saturating_add(left.min(is.len.unwrap_or(i64::MAX)));
            Some(Voice {
                is,
                file,
                end,
                whole: [
                    is.start.saturating_sub(is.faded[0]),
                    end.saturating_add(is.faded[1]).min(most),
                ],
                sides: sound.sides(),
            })
        });
        Self {
            heard,
            voices: voices.collect(),
            sums: vec![vec![[0.0; 2]; BLOCK]; heard.buses.len().max(1)],
            samples: Vec::new(),
        }
    }

    /// What is heard from the moment `first` on.
    pub fn mix(&mut self, first: i64, to: &mut [[f32; 2]]) {
        let end = first.saturating_add(to.len() as i64);
        let near: Vec<usize> = (0..self.voices.len())
            .filter(|i| self.voices[*i].is.start < end && first < self.voices[*i].end)
            .collect();
        let mut at = first;
        for to in to.chunks_mut(BLOCK) {
            for sum in &mut self.sums {
                sum.fill([0.0; 2]);
            }
            for i in &near {
                self.add(*i, at, to.len());
            }
            for bus in (0..self.sums.len()).rev() {
                let gain = self.heard.buses.get(bus).map_or(1.0, |bus| bus.gain);
                let (before, these) = self.sums.split_at_mut(bus);
                let these = &these[0][..to.len()];
                let into = match self.heard.buses.get(bus) {
                    Some(joined) if bus > 0 => &mut before[joined.to.min(bus - 1)][..],
                    _ => &mut *to,
                };
                if bus == 0 {
                    into.fill([0.0; 2]);
                }
                for (into, these) in into.iter_mut().zip(these) {
                    into[0] += these[0] * gain;
                    into[1] += these[1] * gain;
                }
            }
            at += to.len() as i64;
        }
    }

    /// Adds one sound to its bus: from the moment `first` on, so many.
    fn add(&mut self, voice: usize, first: i64, many: usize) {
        let Voice {
            is,
            file,
            end,
            whole,
            sides,
        } = &mut self.voices[voice];
        let (from, to) = (first.max(is.start), (first + many as i64).min(*end));
        if from >= to {
            return;
        }
        let (skip, many) = ((from - first) as usize, (to - from) as usize);
        let channels = sides.len();
        self.samples.resize(BLOCK * channels, 0.0);
        let samples = &mut self.samples[..many * channels];
        file.read(is.from + (from - is.start), samples);
        let [comes, goes] = is.fades;
        let [begins, stops] = is.soft;
        // One whose file is over before that ends by itself.
        let is_cut = is
            .len
            .is_some_and(|len| is.start.saturating_add(len) == *end);
        let stops = if is_cut { stops } else { 0 };
        let is_same = from >= whole[0].saturating_add(comes).max(is.start + begins)
            && to <= whole[1].saturating_sub(goes).min(*end - stops)
            && is.gain.len() < 2;
        let part = |at: i64| {
            let part = |far: i64, whole: i64| match far < whole {
                true => sin(far as f64 / whole as f64 * FRAC_PI_2) as f32,
                false => 1.0,
            };
            let fades = part(at - whole[0], comes) * part(whole[1] - at, goes);
            fades * part(at - is.start, begins) * part(*end - at, stops)
        };
        let bus = is.bus.min(self.sums.len() - 1);
        let sum = &mut self.sums[bus][skip..skip + many];
        for (channel, side) in sides.iter().enumerate() {
            let samples = samples.iter().skip(channel).step_by(channels);
            let first = is.gain.first().map_or(1.0, |(_, gain)| *gain);
            let [left, right] = side.map(|side| side * first);
            if *side == [0.0; 2] {
                continue;
            }
            if is_same {
                for (sum, x) in sum.iter_mut().zip(samples) {
                    sum[0] += x * left;
                    sum[1] += x * right;
                }
            } else {
                // Where nothing changes this has to be the same as above, to the last bit.
                let mut next = 0;
                for ((sum, x), at) in sum.iter_mut().zip(samples).zip(from..) {
                    let gain = part(at) * louder(&is.gain, is.from + (at - is.start), &mut next);
                    sum[0] += x * (side[0] * gain);
                    sum[1] += x * (side[1] * gain);
                }
            }
        }
    }
}

/// How loud it is at a sample of the file. `next` is the first point after the last one that was
/// asked for, because one sample follows the other.
fn louder(gain: &[(i64, f32)], at: i64, next: &mut usize) -> f32 {
    if *next == 0 {
        *next = gain.partition_point(|(is, _)| *is <= at);
    }
    while gain.get(*next).is_some_and(|(is, _)| *is <= at) {
        *next += 1;
    }
    let before = next.checked_sub(1).and_then(|n| gain.get(n));
    match (before, gain.get(*next)) {
        (Some((a, from)), Some((b, to))) => {
            from + (to - from) * ((at - a) as f64 / (b - a) as f64) as f32
        }
        (Some((_, gain)), None) | (None, Some((_, gain))) => *gain,
        (None, None) => 1.0,
    }
}
