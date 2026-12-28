//! Turns the frames for music into samples: a spectrum in bands, each as loud as it was, with the
//! shape that was left of it (CELT, RFC 6716, section 4.3).

use std::f64::consts::FRAC_PI_2;
use std::ops::Range as Span;

use kino_math::{pow, sin, sqrt};

use super::bands::{BANDS, EDGES, Plan, WIDE, level, roll, shapes};
use super::music_tables::{GIVEN, LOUDNESS, MOST};
use super::range::Range;
use crate::waves::Turn;

/// So many samples of two windows sound at the same time: 2.5 ms.
pub const EDGE: usize = 120;
/// Samples this far back can still be heard in later ones.
const PAST: usize = 1026;
/// How loud the bands usually are, from the lowest one on.
const USUAL: [u8; BANDS] = [
    103, 100, 92, 85, 81, 77, 72, 70, 78, 75, 73, 71, 78, 74, 69, 72, 70, 74, 76, 71, 60,
];
const SILENT: f64 = -28.0;

type Loud = [[f64; BANDS]; 2];

/// Samples that come again after a while, as they do in a tone.
#[derive(Clone, Copy, Default)]
struct Comb {
    after: usize,
    gains: [f64; 3],
}

/// What is left of a channel for the frame that comes next.
struct Channel {
    /// The last samples, and then those of this frame.
    all: Vec<f64>,
    /// The end of its last window.
    rest: [f64; EDGE],
    /// The last sample when the low tones are as loud as they were.
    last: f64,
}

/// Reads frames one after another.
pub struct Music {
    channels: Vec<Channel>,
    /// How loud the bands were in the last frame, in that before it, and in the one before that.
    loud: Loud,
    before: [Loud; 2],
    seed: u32,
    combs: [Comb; 2],
}

/// How windows rise. The same is used wherever one sound follows another one.
pub struct Shapes {
    rising: [f64; EDGE],
    /// For each length of a frame.
    turns: [Turn; 4],
}

impl Shapes {
    pub fn new() -> Self {
        let slope = |i: usize| sin(FRAC_PI_2 * (i as f64 + 0.5) / EDGE as f64);
        Self {
            rising: std::array::from_fn(|i| sin(FRAC_PI_2 * slope(i) * slope(i))),
            turns: std::array::from_fn(|longer| Turn::new(EDGE << longer)),
        }
    }

    /// Goes from one sound to another one, of which both have so many channels.
    pub fn fade(&self, from: &[f64], to: &mut [f64], channels: usize) {
        for (i, (from, to)) in from.iter().zip(to).enumerate().take(EDGE * channels) {
            let by = self.rising[i / channels];
            *to = from + (*to - from) * by * by;
        }
    }
}

impl Music {
    pub fn new(channels: usize) -> Self {
        let channel = || Channel {
            all: vec![0.0; PAST],
            rest: [0.0; EDGE],
            last: 0.0,
        };
        Self {
            channels: (0..channels).map(|_| channel()).collect(),
            loud: [[0.0; BANDS]; 2],
            before: [[[SILENT; BANDS]; 2]; 2],
            seed: 0,
            combs: [Comb::default(); 2],
        }
    }

    /// Reads a frame of 2.5 ms, doubled `longer` times, which has `coded` channels and only these
    /// bands. All channels of a moment come beside each other.
    pub fn next(
        &mut self,
        shapes_of: &Shapes,
        from: &mut Range,
        coded: usize,
        bands: Span<usize>,
        longer: usize,
    ) -> Vec<f64> {
        let len = EDGE << longer;
        if from.bits() <= 8 {
            return self.lost(shapes_of, longer);
        }
        if coded == 1 {
            let [one, other] = &mut self.loud;
            for (a, b) in one.iter_mut().zip(other) {
                *a = a.max(*b);
            }
        }
        let bits = from.bits();
        let is_silent = from.used() >= bits || from.used() == 1 && from.is(15);
        if is_silent {
            from.use_all();
        }
        let comb = if bands.start == 0 && from.used() + 16 <= bits {
            Comb::read(from)
        } else {
            Comb::default()
        };
        let is_short = longer > 0 && from.used() + 3 <= bits && from.is(3);
        let is_alone = from.used() + 3 <= bits && from.is(3);
        self.loudness(from, coded, &bands, longer, is_alone);
        let finer = finer(from, &bands, longer, is_short);
        let spread = if from.used() + 4 <= bits {
            from.one(&[25, 23, 2, 0], 5)
        } else {
            2
        };
        let (more, most, total) = boosts(from, coded, &bands, longer);
        let trim = if from.used_finely() + 48 <= total {
            from.one(&[126, 124, 119, 109, 87, 41, 19, 9, 4, 2, 0], 7) as i32
        } else {
            5
        };
        let left = bits * 8 - from.used_finely() - 1;
        let may_fill = is_short && longer >= 2 && left >= (longer as i32 + 2) * 8;
        let left = left - i32::from(may_fill) * 8;
        let given = Given {
            channels: coded as i32,
            longer: longer as i32,
            bands: bands.clone(),
            most,
            more,
            trim,
        };
        let (mut plan, fine) = given.plan(from, left);
        plan.total = bits * 8 - i32::from(may_fill) * 8;
        (plan.is_short, plan.spread, plan.finer) = (is_short, spread, finer);
        for band in bands.clone().filter(|band| fine.bits[*band] > 0) {
            for loud in &mut self.loud[..coded] {
                let part = f64::from(from.plain(fine.bits[band] as u32)) + 0.5;
                loud[band] += part / f64::from(1 << fine.bits[band]) - 0.5;
            }
        }
        let mut spectra = vec![vec![0.0; len]; coded];
        let there = shapes(from, &plan, &mut self.seed, &mut spectra);
        let fills = may_fill && from.plain(1) == 1;
        self.finest(from, coded, &bands, &fine);
        if fills {
            self.fill(&mut spectra, &there, &plan);
        }
        for (spectrum, loud) in spectra.iter_mut().zip(&mut self.loud) {
            for band in 0..BANDS {
                let is_there = bands.contains(&band) && !is_silent;
                let by = if is_there {
                    pow(2.0, (loud[band] + f64::from(USUAL[band]) / 16.0).min(32.0))
                } else {
                    0.0
                };
                for x in &mut spectrum[EDGES[band] << longer..EDGES[band + 1] << longer] {
                    *x *= by;
                }
            }
            if is_silent {
                loud.fill(SILENT);
            }
        }
        if self.channels.len() == 1 && coded == 2 {
            let (one, other) = spectra.split_at_mut(1);
            for (a, b) in one[0].iter_mut().zip(&other[0]) {
                *a = f64::midpoint(*a, *b);
            }
        }
        let sound = self.sound(shapes_of, &spectra, longer, is_short, comb);
        self.remember(coded, &bands, is_short);
        self.seed = from.size;
        sound
    }

    /// Lets the last frame fade away where the next one is missing.
    pub fn lost(&mut self, shapes: &Shapes, longer: usize) -> Vec<f64> {
        let silent = vec![vec![0.0; EDGE << longer]];
        self.sound(shapes, &silent, longer, false, Comb::default())
    }

    /// How loud each band is, compared with the last frame and the band below.
    fn loudness(
        &mut self,
        from: &mut Range,
        coded: usize,
        bands: &Span<usize>,
        longer: usize,
        is_alone: bool,
    ) {
        let (last, below) = if is_alone {
            (0.0, 4915.0)
        } else {
            let last = [29440.0, 26112.0, 21248.0, 16384.0][longer];
            (last, [30147.0, 22282.0, 12124.0, 6554.0][longer])
        };
        let mut sums = [0.0; 2];
        for band in bands.clone() {
            for (loud, sum) in self.loud.iter_mut().zip(&mut sums).take(coded) {
                let left = from.bits() - from.used();
                let steps = if left >= 15 {
                    let [none, fall] = LOUDNESS[longer][usize::from(is_alone)][band];
                    steps(from, u32::from(none) << 7, u32::from(fall) << 6)
                } else if left >= 2 {
                    [0, -1, 1][from.one(&[2, 1, 0], 2)]
                } else {
                    -i32::from(left < 1 || from.is(1))
                };
                let steps = f64::from(steps);
                loud[band] = loud[band].max(-9.0) * last / 32768.0 + *sum + steps;
                *sum += steps - steps * below / 32768.0;
            }
        }
    }

    /// Uses the bits that nobody needed to say how loud the bands are.
    fn finest(&mut self, from: &mut Range, coded: usize, bands: &Span<usize>, fine: &Fine) {
        let mut left = from.bits() - from.used();
        for is_later in [false, true] {
            for band in bands.clone() {
                if left < coded as i32 {
                    return;
                }
                if fine.bits[band] >= 8 || fine.is_later[band] != is_later {
                    continue;
                }
                for loud in &mut self.loud[..coded] {
                    let part = f64::from(from.plain(1)) - 0.5;
                    loud[band] += part / f64::from(2 << fine.bits[band]);
                    left -= 1;
                }
            }
        }
    }

    /// Fills short windows in which nothing is left of a band that was heard before.
    fn fill(&self, spectra: &mut [Vec<f64>], there: &[[u32; 2]; BANDS], plan: &Plan) {
        let mut seed = self.seed;
        let coded = spectra.len();
        for band in plan.bands.clone() {
            let wide = EDGES[band + 1] - EDGES[band];
            let len = wide << plan.longer;
            let depth = (1 + plan.bits[band]) / len as i32;
            let most = 0.5 * pow(2.0, -0.125 * f64::from(depth));
            for (channel, spectrum) in spectra.iter_mut().enumerate() {
                let last = self.before.map(|loud| {
                    if coded == 1 {
                        loud[0][band].max(loud[1][band])
                    } else {
                        loud[channel][band]
                    }
                });
                let more = (self.loud[channel][band] - last[0].min(last[1])).max(0.0);
                let mut by = 2.0 * pow(2.0, -more);
                if plan.longer == 3 {
                    by *= std::f64::consts::SQRT_2;
                }
                let by = by.min(most) / sqrt(len as f64);
                let all = &mut spectrum[EDGES[band] << plan.longer..][..len];
                let mut is_new = false;
                for window in 0..1 << plan.longer {
                    if there[band][channel] >> window & 1 == 1 {
                        continue;
                    }
                    for x in all.iter_mut().skip(window).step_by(1 << plan.longer) {
                        *x = if roll(&mut seed) & 0x8000 == 0 {
                            -by
                        } else {
                            by
                        };
                    }
                    is_new = true;
                }
                if is_new {
                    level(all, 1.0);
                }
            }
        }
    }

    /// Turns spectra into samples. Where there is only one, all channels have it.
    fn sound(
        &mut self,
        shapes: &Shapes,
        spectra: &[Vec<f64>],
        longer: usize,
        is_short: bool,
        comb: Comb,
    ) -> Vec<f64> {
        let len = EDGE << longer;
        let count = self.channels.len();
        let mut to = vec![0.0; len * count];
        for (i, channel) in self.channels.iter_mut().enumerate() {
            let spectrum = &spectra[i.min(spectra.len() - 1)];
            channel.all.drain(..channel.all.len() - PAST);
            if is_short {
                for window in 0..1 << longer {
                    let one = spectrum.iter().skip(window).step_by(1 << longer);
                    channel.add(shapes, 0, &one.copied().collect::<Vec<_>>());
                }
            } else {
                channel.add(shapes, longer, spectrum);
            }
            let [old, last] = self.combs;
            channel.comb(shapes, 0..EDGE, old, last);
            channel.comb(shapes, EDGE..len, last, comb);
            for (to, x) in to[i..].iter_mut().step_by(count).zip(&channel.all[PAST..]) {
                channel.last = x + channel.last * 27853.0 / 32768.0;
                *to = channel.last / 32768.0;
            }
        }
        self.combs = if longer == 0 {
            [self.combs[1], comb]
        } else {
            [comb; 2]
        };
        to
    }

    /// Keeps how loud the bands are.
    fn remember(&mut self, coded: usize, bands: &Span<usize>, is_short: bool) {
        if coded == 1 {
            self.loud[1] = self.loud[0];
        }
        if !is_short {
            self.before = [self.loud, self.before[0]];
        }
        for channel in 0..2 {
            for band in 0..BANDS {
                let is_there = bands.contains(&band);
                let loud = &mut self.loud[channel][band];
                let [last, older] = &mut self.before;
                if !is_there {
                    *loud = 0.0;
                    older[channel][band] = SILENT;
                }
                let last = &mut last[channel][band];
                *last = if is_there { last.min(*loud) } else { SILENT };
            }
        }
    }
}

impl Channel {
    /// Adds a window that begins where the last one began to fall.
    fn add(&mut self, shapes: &Shapes, longer: usize, spectrum: &[f64]) {
        let len = spectrum.len();
        let mut both = vec![0.0; 2 * len];
        shapes.turns[longer].back(spectrum, &mut both, 1.0);
        let both = &both[(len - EDGE) / 2..][..len + EDGE];
        let (rising, falling) = (shapes.rising.iter(), shapes.rising.iter().rev());
        let first = both.iter().zip(rising).zip(self.rest);
        self.all.extend(first.map(|((x, by), rest)| x * by + rest));
        self.all.extend(&both[EDGE..len]);
        for ((rest, x), by) in self.rest.iter_mut().zip(&both[len..]).zip(falling) {
            *rest = x * by;
        }
    }

    /// Adds samples from before to those in this part of a frame, first as `from` says it, and
    /// soon as `to` does.
    fn comb(&mut self, shapes: &Shapes, part: Span<usize>, from: Comb, to: Comb) {
        if from.gains[0] == 0.0 && to.gains[0] == 0.0 {
            return;
        }
        let begins = part.start;
        for i in part {
            let heard = |comb: &Comb| {
                let at = PAST + i - comb.after.max(15);
                let [middle, near, far] = comb.gains;
                middle * self.all[at]
                    + near * (self.all[at - 1] + self.all[at + 1])
                    + far * (self.all[at - 2] + self.all[at + 2])
            };
            let more = match shapes.rising.get(i - begins) {
                Some(by) => (1.0 - by * by) * heard(&from) + by * by * heard(&to),
                None => heard(&to),
            };
            self.all[PAST + i] += more;
        }
    }
}

impl Comb {
    fn read(from: &mut Range) -> Self {
        if !from.is(1) {
            return Self::default();
        }
        let octave = from.even(6);
        let after = (16 << octave) + from.plain(4 + octave) as usize - 1;
        let gain = f64::from(from.plain(3) + 1) * 0.09375;
        let kind = if from.used() + 2 <= from.bits() {
            from.one(&[2, 1, 0], 2)
        } else {
            0
        };
        let gains = [
            [0.306_640_625, 0.217_041_015_6, 0.129_638_671_9],
            [0.463_867_187_5, 0.268_066_406_2, 0.0],
            [0.799_804_687_5, 0.100_097_656_2, 0.0],
        ][kind];
        Self {
            after,
            gains: gains.map(|x| x * gain),
        }
    }
}

/// A number that is most likely 0, and the less likely the further away it is.
fn steps(from: &mut Range, none: u32, fall: u32) -> i32 {
    let at = from.look(1 << 15);
    let (mut low, mut wide, mut is) = (0, none, 0);
    if at >= none {
        is = 1;
        low = none;
        wide = (((32768 - 32 - none) * (16384 - fall)) >> 15) + 1;
        while wide > 1 && at >= low + 2 * wide {
            wide *= 2;
            low += wide;
            wide = (((wide - 2) * fall) >> 15) + 1;
            is += 1;
        }
        if wide <= 1 {
            let more = (at - low) >> 1;
            is += more as i32;
            low += 2 * more;
        }
        if at < low + wide {
            is = -is;
        } else {
            low += wide;
        }
    }
    from.take(low, (low + wide).min(1 << 15), 1 << 15);
    is
}

/// How much finer in time (below 0) or in tone each band is.
fn finer(from: &mut Range, bands: &Span<usize>, longer: usize, is_short: bool) -> [i32; BANDS] {
    const LONG: [[[i32; 2]; 2]; 4] = [
        [[0, -1], [0, -1]],
        [[0, -1], [0, -2]],
        [[0, -2], [0, -3]],
        [[0, -2], [0, -3]],
    ];
    let of = if is_short {
        let most = longer as i32;
        [[most, 0], [1, -1]]
    } else {
        LONG[longer]
    };
    let mut is = [0; BANDS];
    let bits = from.bits();
    let first = if is_short { 2 } else { 4 };
    let may_choose = longer > 0 && bits > from.used() + first as i32;
    let most = bits - i32::from(may_choose);
    let (mut now, mut any, mut rare) = (false, false, first);
    for band in bands.clone() {
        if from.used() + rare as i32 <= most {
            now ^= from.is(rare);
            any |= now;
        }
        is[band] = i32::from(now);
        rare = if is_short { 4 } else { 5 };
    }
    let any = usize::from(any);
    let row = usize::from(may_choose && of[0][any] != of[1][any] && from.is(1));
    for band in bands.clone() {
        is[band] = of[row][is[band] as usize];
    }
    is
}

/// The bits that some bands get before all others, the most that each one can use, and how many
/// are left altogether.
fn boosts(
    from: &mut Range,
    coded: usize,
    bands: &Span<usize>,
    longer: usize,
) -> ([i32; BANDS], [i32; BANDS], i32) {
    let wide = |band: usize| ((coded * (EDGES[band + 1] - EDGES[band])) << longer) as i32;
    let most = std::array::from_fn(|band| {
        ((i32::from(MOST[longer][coded - 1][band]) + 64) * wide(band)) >> 2
    });
    let mut more = [0; BANDS];
    let mut total = from.bits() * 8;
    let mut first = 6;
    for band in bands.clone() {
        let step = (wide(band) << 3).min(wide(band).max(48));
        let mut rare = first;
        while from.used_finely() + (rare as i32 * 8) < total && more[band] < most[band] {
            if !from.is(rare) {
                break;
            }
            more[band] += step;
            total -= step;
            rare = 1;
        }
        if more[band] > 0 {
            first = 2.max(first - 1);
        }
    }
    (more, most, total)
}

/// How exactly the loudness of each band is said.
struct Fine {
    bits: [i32; BANDS],
    /// Whether these can wait for what is left at the end.
    is_later: [bool; BANDS],
}

/// What the bits are shared out by.
struct Given {
    channels: i32,
    longer: i32,
    bands: Span<usize>,
    most: [i32; BANDS],
    more: [i32; BANDS],
    trim: i32,
}

impl Given {
    fn wide(&self, bands: Span<usize>) -> i32 {
        (EDGES[bands.end] - EDGES[bands.start]) as i32
    }

    /// Fewer bits than that are none.
    fn least(&self, band: usize) -> i32 {
        let wide = self.wide(band..band + 1);
        (self.channels * 8).max((3 * wide) << self.longer << 3 >> 4)
    }

    /// What this row of the table gives a band.
    fn row(&self, row: usize, band: usize) -> i32 {
        let wide = self.wide(band..band + 1);
        let is = (self.channels * wide * i32::from(GIVEN[row][band])) << self.longer >> 2;
        if is == 0 {
            return 0;
        }
        self.tilted(is, band)
    }

    /// The same when low or high bands get more, as `trim` says.
    fn tilted(&self, bits: i32, band: usize) -> i32 {
        let above = (self.bands.end - band - 1) as i32;
        let wide = self.wide(band..band + 1);
        let tilt = self.channels * wide * (self.trim - 5 - self.longer) * above;
        let single = i32::from(wide << self.longer == 1) * self.channels * 8;
        (bits + ((tilt * (8 << self.longer)) >> 6) - single).max(0)
    }

    /// How many bits all bands take when each one gets that many. Those above the last one with
    /// enough get no shape.
    fn sum(&self, of: impl Fn(usize) -> i32) -> i32 {
        self.shared(of).iter().sum()
    }

    fn shared(&self, of: impl Fn(usize) -> i32) -> [i32; BANDS] {
        let mut all = [0; BANDS];
        let mut is_enough = false;
        for band in self.bands.clone().rev() {
            let is = of(band);
            is_enough |= is >= self.least(band);
            all[band] = if is_enough {
                is.min(self.most[band])
            } else if is >= self.channels * 8 {
                self.channels * 8
            } else {
                0
            };
        }
        all
    }

    /// Shares out so many bits, eight times. This is said nowhere: whoever writes a frame does the
    /// same.
    fn plan(&self, from: &mut Range, total: i32) -> (Plan, Fine) {
        /// The logarithm of a number, eight times and rounded up.
        const LOGS: [i32; 24] = [
            0, 8, 13, 16, 19, 21, 23, 24, 26, 27, 28, 29, 30, 31, 32, 32, 33, 34, 34, 35, 36, 36,
            37, 37,
        ];
        let begins = self.bands.start;
        let mut total = total.max(0);
        let skips = if total >= 8 { 8 } else { 0 };
        total -= skips;
        let (mut same, mut apart) = (0, 0);
        if self.channels == 2 {
            same = LOGS[self.bands.len()];
            if same > total {
                same = 0;
            } else {
                total -= same;
                apart = if total >= 8 { 8 } else { 0 };
                total -= apart;
            }
        }
        // The best row that is not too much, and then a part of the way to the next one.
        let (mut low, mut high) = (1, GIVEN.len() - 1);
        while low <= high {
            let middle = usize::midpoint(low, high);
            if self.sum(|band| self.row(middle, band) + self.more[band]) > total {
                high = middle - 1;
            } else {
                low = middle + 1;
            }
        }
        let row = low - 1;
        let one: [i32; BANDS] = std::array::from_fn(|band| {
            let more = if row > 0 { self.more[band] } else { 0 };
            if self.bands.contains(&band) {
                self.row(row, band) + more
            } else {
                0
            }
        });
        let step: [i32; BANDS] = std::array::from_fn(|band| {
            if !self.bands.contains(&band) {
                return 0;
            }
            let next = if row + 1 < GIVEN.len() {
                self.row(row + 1, band)
            } else {
                self.tilted(self.most[band], band)
            };
            (next + self.more[band] - one[band]).max(0)
        });
        let at = |part: i32| move |band: usize| one[band] + ((part * step[band]) >> 6);
        let (mut low, mut high) = (0, 64);
        for _ in 0..6 {
            let middle = i32::midpoint(low, high);
            if self.sum(at(middle)) > total {
                high = middle;
            } else {
                low = middle;
            }
        }
        let mut bits = self.shared(at(low));
        let mut sum: i32 = bits.iter().sum();
        // The highest bands can be left out, so that more is left for the others.
        let boosted = self.bands.clone().rev().find(|band| self.more[*band] > 0);
        let first = boosted.unwrap_or(begins);
        let floor = self.channels * 8;
        let mut coded = self.bands.end;
        loop {
            let band = coded - 1;
            if band <= first {
                total += skips;
                break;
            }
            let wide = self.wide(begins..coded);
            let left = total - sum;
            let each = left / wide;
            let rest = left - wide * each;
            let rest = (rest - self.wide(begins..band)).max(0);
            let mut its = bits[band] + each * self.wide(band..coded) + rest;
            if its >= self.least(band).max(floor + 8) {
                if from.is(1) {
                    break;
                }
                sum += 8;
                its -= 8;
            }
            sum -= bits[band] + same;
            if same > 0 {
                same = LOGS[band - begins];
            }
            sum += same;
            bits[band] = if its >= floor { floor } else { 0 };
            sum += bits[band];
            coded -= 1;
        }
        let same_from = if same > 0 {
            begins + from.even((coded + 1 - begins) as u32) as usize
        } else {
            0
        };
        if same_from <= begins {
            total += apart;
            apart = 0;
        }
        let is_apart = apart > 0 && from.is(1);
        let wide = self.wide(begins..coded);
        let left = total - sum;
        let each = left / wide;
        let mut left = left - wide * each;
        for (band, bits) in bits.iter_mut().enumerate().take(coded).skip(begins) {
            let wide = self.wide(band..band + 1);
            *bits += each * wide + left.min(wide);
            left -= left.min(wide);
        }
        let mut fine = Fine {
            bits: [0; BANDS],
            is_later: [false; BANDS],
        };
        let mut balance = 0;
        for band in self.bands.clone() {
            if band >= coded {
                fine.bits[band] = (bits[band] / self.channels) >> 3;
                bits[band] = 0;
                fine.is_later[band] = fine.bits[band] < 1;
                continue;
            }
            let is_pair = !is_apart && band < same_from;
            let mut its = bits[band] + balance;
            let more = self.fine(band, &mut its, is_pair, &mut fine);
            let mut left = more;
            if more > 0 {
                let extra = ((more / self.channels) >> 3).min(8 - fine.bits[band]);
                fine.bits[band] += extra;
                let used = extra * self.channels * 8;
                fine.is_later[band] = used >= more - balance;
                left -= used;
            }
            (bits[band], balance) = (its, left);
        }
        let plan = Plan {
            bands: self.bands.clone(),
            coded,
            bits,
            balance,
            total: 0,
            longer: self.longer as u32,
            is_short: false,
            spread: 0,
            finer: [0; BANDS],
            same_from,
            is_apart,
        };
        (plan, fine)
    }

    /// Takes some of the bits of a band to say how loud it is, and returns those it cannot use.
    fn fine(&self, band: usize, its: &mut i32, is_pair: bool, fine: &mut Fine) -> i32 {
        let channels = self.channels;
        let len = self.wide(band..band + 1) << self.longer;
        if len == 1 {
            let more = (*its - channels * 8).max(0);
            *its -= more;
            fine.is_later[band] = true;
            return more;
        }
        let more = (*its - self.most[band]).max(0);
        *its -= more;
        let numbers = channels * len + i32::from(channels == 2 && len > 2 && is_pair);
        let logs = numbers * (WIDE[band] + self.longer * 8);
        let mut offset = (logs >> 1) - numbers * 21;
        if len == 2 {
            offset += (numbers * 8) >> 2;
        }
        if *its + offset < numbers * 16 {
            offset += logs >> 2;
        } else if *its + offset < numbers * 24 {
            offset += logs >> 3;
        }
        let mut bits = ((*its + offset + numbers * 4) / (numbers * 8)).max(0);
        if channels * bits > *its >> 3 {
            bits = (*its / channels) >> 3;
        }
        let bits = bits.min(8);
        fine.bits[band] = bits;
        fine.is_later[band] = bits * numbers * 8 >= *its + offset;
        *its -= channels * bits * 8;
        more
    }
}
