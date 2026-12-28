//! What the bands of music look like when all of them are as loud (RFC 6716, section 4.3.4).

use kino_math::{cos, sqrt};

use super::music_tables::{BITS, BITS_AT};
use super::range::Range;

/// Where the bands begin, in steps of 200 Hz.
pub const EDGES: [usize; BANDS + 1] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20, 24, 28, 34, 40, 48, 60, 78, 100,
];
pub const BANDS: usize = 21;
/// Eight times the logarithm of how wide they are.
pub const WIDE: [i32; BANDS] = [
    0, 0, 0, 0, 0, 0, 0, 0, 8, 8, 8, 8, 16, 16, 16, 21, 21, 24, 29, 34, 36,
];
/// The widest one in the longest frame.
const WIDEST: usize = 176;
const HALF: f64 = std::f64::consts::FRAC_1_SQRT_2;

type Low = [f64; WIDEST];

/// What a frame says about its bands before their shapes come.
pub struct Plan {
    /// The first band and the one after the last.
    pub bands: std::ops::Range<usize>,
    /// How many of them have bits of their own.
    pub coded: usize,
    /// The bits of each one, eight times, and what was left over by them.
    pub bits: [i32; BANDS],
    pub balance: i32,
    /// All that can be used, eight times.
    pub total: i32,
    /// How often the length doubles from 2.5 ms on.
    pub longer: u32,
    /// Whether the frame has short windows.
    pub is_short: bool,
    /// How much single sounds are spread, from 0 to 3.
    pub spread: usize,
    /// How much finer in time or tone each band is.
    pub finer: [i32; BANDS],
    /// From this band on both sides have the same shape.
    pub same_from: usize,
    /// Whether the sides are on their own before that.
    pub is_apart: bool,
}

struct Reader<'r, 'a> {
    from: &'r mut Range<'a>,
    /// Eight times the bits that are left.
    left: i32,
    seed: u32,
    spread: usize,
    band: usize,
    same: bool,
    finer: i32,
}

/// One part of a band.
#[derive(Clone, Copy)]
struct Part {
    bits: i32,
    /// How many windows are in it.
    windows: usize,
    longer: i32,
    gain: f64,
    /// In which of these windows there is something below that can be used here.
    fill: u32,
}

/// The next number that nobody can foresee, and that is the same everywhere.
pub fn roll(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *seed
}

/// Makes the sum of all squares 1, or the square of `gain`.
pub fn level(all: &mut [f64], gain: f64) {
    let sum: f64 = 1e-15 + all.iter().map(|x| x * x).sum::<f64>();
    let by = gain / sqrt(sum);
    all.iter_mut().for_each(|x| *x *= by);
}

fn times(a: i32, b: i32) -> i32 {
    (16384 + a * b) >> 15
}

/// The cosine of a quarter of a circle in 16384 steps, 32768 times as large.
fn cosine(step: i32) -> i32 {
    let square = (4096 + step * step) >> 13;
    let more = times(square, 8277 + times(-626, square)) - 7651;
    1 + (32767 - square) + times(square, more)
}

/// 2048 times the logarithm of the tangent, out of both sides.
fn tangent(side: i32, middle: i32) -> i32 {
    let log = |x: i32| x.ilog2() as i32 + 1;
    let part = |x: i32| {
        let x = x << (15 - log(x));
        times(x, times(x, -2597) + 7932)
    };
    (log(side) - log(middle)) * 2048 + part(side) - part(middle)
}

/// What sums and differences of neighbours are.
fn neighbours(all: &mut [f64], stride: usize) {
    for block in all.chunks_exact_mut(2 * stride) {
        let (first, second) = block.split_at_mut(stride);
        for (a, b) in first.iter_mut().zip(second) {
            (*a, *b) = ((*a + *b) * HALF, (*a - *b) * HALF);
        }
    }
}

/// The order in which the windows of a long one follow each other.
fn order(windows: usize, is_long: bool, i: usize) -> usize {
    const ORDER: [usize; 30] = [
        1, 0, 3, 0, 2, 1, 7, 0, 4, 3, 6, 1, 5, 2, 15, 0, 8, 7, 12, 3, 11, 4, 14, 1, 9, 6, 13, 2,
        10, 5,
    ];
    if is_long { ORDER[windows - 2 + i] } else { i }
}

/// Puts what belongs to one window side by side, or back again.
fn sort(all: &mut [f64], windows: usize, is_long: bool, is_back: bool) {
    let each = all.len() / windows;
    let mut old = [0.0; WIDEST];
    old[..all.len()].copy_from_slice(all);
    for i in 0..windows {
        let to = order(windows, is_long, i) * each;
        for j in 0..each {
            let (beside, mixed) = (to + j, j * windows + i);
            if is_back {
                all[mixed] = old[beside];
            } else {
                all[beside] = old[mixed];
            }
        }
    }
}

/// How many pulses the number `i` stands for.
fn pulses(i: usize) -> usize {
    if i < 8 {
        i
    } else {
        (8 + (i & 7)) << ((i >> 3) - 1)
    }
}

/// Turns numbers that far apart around each other, up and down again.
fn turn(all: &mut [f64], stride: usize, c: f64, s: f64) {
    let Some(pairs) = all.len().checked_sub(stride) else {
        return;
    };
    for i in (0..pairs).chain((0..pairs.saturating_sub(stride)).rev()) {
        let (a, b) = (all[i], all[i + stride]);
        (all[i], all[i + stride]) = (c * a - s * b, c * b + s * a);
    }
}

/// Spreads single pulses over what is beside them, as far as `spread` says.
fn blur(all: &mut [f64], windows: usize, pulses: usize, spread: usize) {
    let len = all.len();
    if 2 * pulses >= len || spread == 0 {
        return;
    }
    let gain = len as f64 / (len + [15, 10, 5][spread - 1] * pulses) as f64;
    let angle = std::f64::consts::FRAC_PI_4 * gain * gain;
    let (c, s) = (cos(angle), kino_math::sin(angle));
    let mut far = 0;
    if len >= 8 * windows {
        far = 1;
        while (far * far + far) * windows + (windows >> 2) < len {
            far += 1;
        }
    }
    for one in all.chunks_exact_mut(len / windows) {
        if far > 0 {
            turn(one, far, s, c);
        }
        turn(one, 1, c, s);
    }
}

impl Reader<'_, '_> {
    /// The table of bits for a band of this length.
    fn costs(&self, longer: i32) -> &'static [u8] {
        let row = &BITS_AT[(longer + 1) as usize];
        let at = usize::try_from(row[self.band]).unwrap_or(0);
        &BITS[at..=at + usize::from(BITS[at])]
    }

    /// Reads where so many pulses are.
    fn places(&mut self, to: &mut [i32], mut pulses: usize) {
        // In so many ways `k` pulses can be in what is left without beginning with one below 0.
        let mut ways = [0_u32; 130];
        let ways = &mut ways[..pulses + 2];
        for (k, ways) in ways.iter_mut().enumerate().skip(1) {
            *ways = 2 * k as u32 - 1;
        }
        for _ in 2..to.len() {
            let mut old = 0;
            for k in 1..ways.len() {
                let more = ways[k].wrapping_add(old).wrapping_add(ways[k - 1]);
                old = std::mem::replace(&mut ways[k], more);
            }
        }
        let mut is = self
            .from
            .even(ways[pulses].wrapping_add(ways[pulses + 1]).max(2));
        for to in to {
            let is_below = is >= ways[pulses + 1];
            if is_below {
                is -= ways[pulses + 1];
            }
            let before = pulses;
            while pulses > 0 && ways[pulses] > is {
                pulses -= 1;
            }
            is -= ways[pulses];
            let many = (before - pulses) as i32;
            *to = if is_below { -many } else { many };
            let mut left = 0;
            for k in 1..pulses + 2 {
                let less = ways[k].wrapping_sub(ways[k - 1]).wrapping_sub(left);
                ways[k - 1] = std::mem::replace(&mut left, less);
            }
            ways[pulses + 1] = left;
        }
    }

    /// Reads a part that is not split any more, and says in which windows there is something.
    fn leaf(&mut self, all: &mut [f64], low: Option<&[f64]>, part: Part) -> u32 {
        let costs = self.costs(part.longer);
        let cost = |i: usize| if i == 0 { 0 } else { i32::from(costs[i]) + 1 };
        let (mut few, mut many) = (0, costs.len() - 1);
        for _ in 0..6 {
            let middle = (few + many).div_ceil(2);
            if i32::from(costs[middle]) >= part.bits - 1 {
                many = middle;
            } else {
                few = middle;
            }
        }
        let below = part.bits - cost(few);
        let mut best = if below <= cost(many) - part.bits {
            few
        } else {
            many
        };
        while best > 0 && cost(best) > self.left {
            best -= 1;
        }
        self.left -= cost(best);
        if best > 0 {
            return self.shape(all, pulses(best), part);
        }
        let every = (1 << part.windows) - 1;
        let fill = part.fill & every;
        if fill == 0 {
            all.fill(0.0);
            return 0;
        }
        match low {
            None => all
                .iter_mut()
                .for_each(|x| *x = f64::from(roll(&mut self.seed) as i32 >> 20)),
            Some(low) => {
                for (x, low) in all.iter_mut().zip(low) {
                    let is_up = roll(&mut self.seed) & 0x8000 != 0;
                    *x = low + if is_up { 1.0 / 256.0 } else { -1.0 / 256.0 };
                }
            }
        }
        level(all, part.gain);
        if low.is_some() { fill } else { every }
    }

    /// Reads what is made of so many pulses.
    fn shape(&mut self, all: &mut [f64], pulses: usize, part: Part) -> u32 {
        let mut places = [0; WIDEST];
        let places = &mut places[..all.len()];
        self.places(places, pulses);
        let sum: f64 = places.iter().map(|x| f64::from(x * x)).sum();
        let by = part.gain / sqrt(sum);
        for (x, pulses) in all.iter_mut().zip(&*places) {
            *x = by * f64::from(*pulses);
        }
        blur(all, part.windows, pulses, self.spread);
        if part.windows == 1 {
            return 1;
        }
        let each = all.len() / part.windows;
        let windows = places.chunks_exact(each).enumerate();
        windows.fold(0, |there, (i, one)| {
            there | u32::from(one.iter().any(|x| *x != 0)) << i
        })
    }

    /// How two parts share what they have: a quarter of a circle in 16384 steps. It says too
    /// whether the second one is upside down, and how many bits that took.
    fn angle(&mut self, len: usize, part: Part, is_long: bool, is_pair: bool) -> (i32, bool, i32) {
        const STEPS: [i32; 8] = [16384, 17866, 19483, 21247, 23170, 25267, 27554, 30048];
        let cap = WIDE[self.band] + part.longer * 8;
        let two = is_pair && len == 2;
        let offset = (cap >> 1) - if two { 16 } else { 4 };
        let numbers = 2 * len as i32 - if two { 2 } else { 1 };
        let bits = (part.bits - cap - 32).min((part.bits + numbers * offset) / numbers);
        let bits = bits.min(64);
        let steps = if bits < 4 || (is_pair && self.same) {
            1
        } else {
            ((STEPS[(bits & 7) as usize] >> (14 - (bits >> 3))) + 1) >> 1 << 1
        };
        let before = self.from.used_finely();
        let (mut angle, mut is_down) = (0, false);
        if steps == 1 {
            if is_pair && part.bits > 16 && self.left > 16 {
                is_down = self.from.is(2);
            }
        } else {
            let half = steps as u32 / 2;
            let step = if is_pair && len > 2 {
                // The first half is three times as likely.
                let first = (half + 1) * 3;
                let is = self.from.look(first + half);
                let step = if is < first {
                    is / 3
                } else {
                    is - first + half + 1
                };
                let from = if step <= half {
                    3 * step
                } else {
                    step - 1 - half + first
                };
                let wide = if step <= half { 3 } else { 1 };
                self.from.take(from, from + wide, first + half);
                step
            } else if is_pair || !is_long {
                self.from.even(steps as u32 + 1)
            } else {
                // What is in the middle is more likely.
                let of = (half + 1) * (half + 1);
                let is = self.from.look(of);
                let (step, from, wide) = if is < half * (half + 1) / 2 {
                    let step = ((8 * is + 1).isqrt() - 1) / 2;
                    (step, step * (step + 1) / 2, step + 1)
                } else {
                    let end = steps as u32 + 1;
                    let step = (2 * end - (8 * (of - is - 1) + 1).isqrt()) / 2;
                    let wide = end - step;
                    (step, of - wide * (wide + 1) / 2, wide)
                };
                self.from.take(from, from + wide, of);
                step
            };
            angle = step as i32 * 16384 / steps;
        }
        (angle, is_down, self.from.used_finely() - before)
    }

    /// Reads a part, in halves as long as there are too many bits for one.
    fn split(&mut self, all: &mut [f64], low: Option<&[f64]>, part: Part) -> u32 {
        let costs = self.costs(part.longer.max(-1));
        let most = i32::from(costs[costs.len() - 1]);
        if part.longer == -1 || part.bits <= most + 12 || all.len() <= 2 {
            return self.leaf(all, low, part);
        }
        let is_long = part.windows == 1;
        let shift = part.windows as u32 >> 1;
        let mut half = Part {
            longer: part.longer - 1,
            windows: part.windows.div_ceil(2),
            ..part
        };
        if is_long {
            half.fill = part.fill & 1 | part.fill << 1;
        }
        let len = all.len() / 2;
        let (first, second) = all.split_at_mut(len);
        let low = low.map(|low| low.split_at(len));
        let (angle, _, used) = self.angle(len, half, is_long, false);
        half.bits -= used;
        let mut share = Share::new(angle, len, &mut half);
        if !is_long && angle & 0x3fff != 0 {
            share.more = if angle > 8192 {
                share.more - (share.more >> (4 - half.longer))
            } else {
                0.min(share.more + ((len as i32) << 3 >> (5 - half.longer)))
            };
        }
        self.left -= used;
        self.both(half, share, |is, is_first, bits| {
            let (all, low, gain, fill) = if is_first {
                (&mut *first, low.map(|low| low.0), share.middle, half.fill)
            } else {
                let fill = half.fill >> half.windows;
                (&mut *second, low.map(|low| low.1), share.side, fill)
            };
            let gain = half.gain * gain;
            let there = is.split(
                all,
                low,
                Part {
                    bits,
                    gain,
                    fill,
                    ..half
                },
            );
            if is_first { there } else { there << shift }
        })
    }

    /// Reads two halves, the one with more bits first. The other one gets what that did not need.
    fn both(
        &mut self,
        part: Part,
        share: Share,
        mut read: impl FnMut(&mut Self, bool, i32) -> u32,
    ) -> u32 {
        let middle = part.bits.min((part.bits - share.more) / 2).max(0);
        let side = part.bits - middle;
        let is_first = middle >= side;
        let (bits, mut others) = if is_first {
            (middle, side)
        } else {
            (side, middle)
        };
        let before = self.left;
        let there = read(self, is_first, bits);
        let more = bits - (before - self.left);
        let is_one = share.angle == if is_first { 0 } else { 16384 };
        if more > 24 && !is_one {
            others += more - 24;
        }
        there | read(self, !is_first, others)
    }

    /// Reads a whole band of one channel, and writes what later ones can use too.
    fn band(
        &mut self,
        all: &mut [f64],
        low: Option<Low>,
        out: Option<&mut [f64]>,
        part: Part,
    ) -> u32 {
        const JOINED: [u32; 16] = [0, 1, 1, 1, 2, 3, 3, 3, 2, 3, 3, 3, 2, 3, 3, 3];
        if all.len() == 1 {
            all[0] = self.sign();
            if let Some(out) = out {
                out[0] = all[0];
            }
            return 1;
        }
        let len = all.len();
        let is_long = part.windows == 1;
        let mut low = low;
        let mut low = low.as_mut().map(|low| &mut low[..len]);
        let mut inner = part;
        let joined = self.finer.max(0) as u32;
        for k in 0..joined {
            if let Some(low) = &mut low {
                neighbours(low, 1 << k);
            }
            let fill = inner.fill as usize;
            inner.fill = JOINED[fill & 15] | JOINED[fill >> 4 & 15] << 2;
        }
        inner.windows >>= joined;
        let mut cut = 0;
        while cut < -self.finer && (len / inner.windows).is_multiple_of(2) {
            if let Some(low) = &mut low {
                neighbours(low, inner.windows);
            }
            inner.fill |= inner.fill << inner.windows;
            inner.windows *= 2;
            cut += 1;
        }
        let sorted = inner.windows << joined;
        if inner.windows > 1
            && let Some(low) = &mut low
        {
            sort(low, sorted, is_long, false);
        }
        let mut there = self.split(all, low.as_deref(), inner);
        if inner.windows > 1 {
            sort(all, sorted, is_long, true);
        }
        let mut windows = inner.windows;
        for _ in 0..cut {
            windows /= 2;
            there |= there >> windows;
            neighbours(all, windows);
        }
        for k in 0..joined {
            // Each window is two again.
            there = (0..4).fold(0, |all, i| all | ((there >> i & 1) * 3) << (2 * i));
            neighbours(all, 1 << k);
        }
        if let Some(out) = out {
            let by = sqrt(len as f64);
            for (out, x) in out.iter_mut().zip(&*all) {
                *out = by * x;
            }
        }
        there & ((1 << (windows << joined)) - 1)
    }

    /// A single number is as loud as the band, and only its sign is written.
    fn sign(&mut self) -> f64 {
        if self.left < 8 {
            return 1.0;
        }
        self.left -= 8;
        1.0 - 2.0 * f64::from(self.from.plain(1))
    }

    /// Reads a band of two channels: what they have in common and what they differ in.
    fn pair(
        &mut self,
        [left, right]: [&mut [f64]; 2],
        low: Option<Low>,
        out: &mut [f64],
        part: Part,
    ) -> u32 {
        let len = left.len();
        if len == 1 {
            left[0] = self.sign();
            right[0] = self.sign();
            out[0] = left[0];
            return 1;
        }
        let mut half = part;
        let (angle, is_down, used) = self.angle(len, part, part.windows == 1, true);
        half.bits -= used;
        let share = Share::new(angle, len, &mut half);
        let there;
        if len == 2 {
            // The second one stands upright on the first one, and only its side is missing.
            let sign = i32::from(share.side != 0.0 && share.middle != 0.0) * 8;
            self.left -= used + sign;
            let bits = part.bits - used - sign;
            let (one, other) = if angle > 8192 {
                (&mut *right, &mut *left)
            } else {
                (&mut *left, &mut *right)
            };
            let sign = if sign > 0 {
                1.0 - 2.0 * f64::from(self.from.plain(1))
            } else {
                1.0
            };
            there = self.band(one, low, Some(out), Part { bits, ..part });
            (other[0], other[1]) = (-sign * one[1], sign * one[0]);
            for (l, r) in left.iter_mut().zip(right.iter_mut()) {
                let (middle, side) = (share.middle * *l, share.side * *r);
                (*l, *r) = (middle - side, middle + side);
            }
        } else {
            self.left -= used;
            there = self.both(half, share, |is, is_first, bits| {
                if is_first {
                    is.band(left, low, Some(&mut *out), Part { bits, ..half })
                } else {
                    let (gain, fill) = (share.side, half.fill >> half.windows);
                    is.band(
                        right,
                        None,
                        None,
                        Part {
                            bits,
                            gain,
                            fill,
                            ..half
                        },
                    )
                }
            });
            merge(left, right, share.middle);
        }
        if is_down {
            right.iter_mut().for_each(|x| *x = -*x);
        }
        there
    }
}

/// How two halves share what they have.
#[derive(Clone, Copy)]
struct Share {
    angle: i32,
    middle: f64,
    side: f64,
    /// How many more bits the second one needs.
    more: i32,
}

impl Share {
    /// Leaves out what a silent half could have used.
    fn new(angle: i32, len: usize, part: &mut Part) -> Self {
        let every = (1 << part.windows) - 1;
        let [middle, side, more] = match angle {
            0 => {
                part.fill &= every;
                [32767, 0, -16384]
            }
            16384 => {
                part.fill &= every << part.windows;
                [0, 32767, 16384]
            }
            _ => {
                let [middle, side] = [angle, 16384 - angle].map(cosine);
                let more = times((len as i32 - 1) << 7, tangent(side, middle));
                [middle, side, more]
            }
        };
        let [middle, side] = [middle, side].map(|x| f64::from(x) / 32768.0);
        Self {
            angle,
            middle,
            side,
            more,
        }
    }
}

/// Makes left and right out of the middle and the side, each as loud as the band.
fn merge(left: &mut [f64], right: &mut [f64], middle: f64) {
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let (both, side) = (middle * dot(left, right), dot(right, right));
    let [l, r] = [-2.0, 2.0].map(|by| middle * middle + side + by * both);
    if l < 6e-4 || r < 6e-4 {
        right.copy_from_slice(left);
        return;
    }
    let [l, r] = [l, r].map(|x| 1.0 / sqrt(x));
    for (a, b) in left.iter_mut().zip(right) {
        let (m, s) = (middle * *a, *b);
        (*a, *b) = (l * (m - s), r * (m + s));
    }
}

/// Reads the shapes of all bands. It says for each band and channel in which windows there is
/// something, and what nobody could foresee goes on with `seed`.
pub fn shapes(
    from: &mut Range,
    plan: &Plan,
    seed: &mut u32,
    channels: &mut [Vec<f64>],
) -> [[u32; 2]; BANDS] {
    let at = |band: usize| EDGES[band] << plan.longer;
    let begins = plan.bands.start;
    let windows = if plan.is_short { 1 << plan.longer } else { 1 };
    let every = (1_u32 << windows) - 1;
    let mut there = [[0; 2]; BANDS];
    // What was read, as loud as noise would be, for the bands above that have no bits.
    let mut below = [vec![0.0; at(BANDS)], vec![0.0; at(BANDS)]];
    let mut is_apart = plan.is_apart;
    let mut balance = plan.balance;
    let (mut uses, mut may_change) = (0, true);
    let mut is = Reader {
        from,
        left: 0,
        seed: *seed,
        spread: plan.spread,
        band: 0,
        same: false,
        finer: 0,
    };
    for band in plan.bands.clone() {
        let (first, end) = (at(band), at(band + 1));
        let len = end - first;
        let used = is.from.used_finely();
        if band != begins {
            balance -= used;
        }
        is.left = plan.total - used - 1;
        is.band = band;
        is.finer = plan.finer[band];
        is.same = band >= plan.same_from;
        let bits = if band < plan.coded {
            let more = balance / 3.min(plan.coded - band) as i32;
            (is.left + 1).min(plan.bits[band] + more).clamp(0, 16383)
        } else {
            0
        };
        if (first >= at(begins) + len || band == begins + 1) && (may_change || uses == 0) {
            uses = band;
        }
        if band == begins + 1 {
            // The second band can be wider than the first one, and then uses it twice.
            let (had, more) = (first - at(begins), len.saturating_sub(first - at(begins)));
            for below in &mut below {
                below.copy_within(at(begins) + had - more..at(begins) + had, first);
            }
        }
        let mut low = None;
        let mut fills = [every; 2];
        if uses != 0 && (plan.spread != 3 || windows > 1 || is.finer < 0) {
            let from = at(begins).max(at(uses).saturating_sub(len));
            low = Some(from);
            let mut one = uses - 1;
            while at(one) > from {
                one -= 1;
            }
            fills = [0; 2];
            loop {
                fills[0] |= there[one][0];
                fills[1] |= there[one][1];
                one += 1;
                if one >= band || at(one) >= from + len {
                    break;
                }
            }
        }
        if is_apart && band == plan.same_from {
            is_apart = false;
            let [one, other] = &mut below;
            for (a, b) in one[at(begins)..first].iter_mut().zip(&other[at(begins)..]) {
                *a = f64::midpoint(*a, *b);
            }
        }
        let low = |below: &[f64]| {
            low.map(|from| {
                let mut all = [0.0; WIDEST];
                all[..len].copy_from_slice(&below[from..from + len]);
                all
            })
        };
        let part = Part {
            bits,
            windows,
            longer: plan.longer as i32,
            gain: 1.0,
            fill: fills[0] | fills[1],
        };
        there[band] = match channels {
            [left, right] if is_apart => {
                let mut all = [left, right].into_iter().zip(&mut below).zip(fills);
                std::array::from_fn(|_| {
                    all.next().map_or(0, |((all, below), fill)| {
                        let (bits, low) = (bits / 2, low(below));
                        let part = Part { bits, fill, ..part };
                        is.band(
                            &mut all[first..end],
                            low,
                            Some(&mut below[first..end]),
                            part,
                        )
                    })
                })
            }
            [left, right] => {
                let low = low(&below[0]);
                let both = [&mut left[first..end], &mut right[first..end]];
                [is.pair(both, low, &mut below[0][first..end], part); 2]
            }
            [one, ..] => {
                let low = low(&below[0]);
                let out = Some(&mut below[0][first..end]);
                [is.band(&mut one[first..end], low, out, part); 2]
            }
            [] => [0; 2],
        };
        balance += plan.bits[band] + used;
        may_change = bits > (len as i32) << 3;
    }
    *seed = is.seed;
    there
}
