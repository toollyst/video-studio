//! Turns the frames for voices into samples: what comes out of a throat, through a mouth
//! (SILK, RFC 6716, section 4.2). All of it is whole numbers, as the rules say.

use super::range::Range;
use super::voice_tables::*;

/// The most samples a frame has, and its longest filter.
const MOST: usize = 320;
const ORDER: usize = 16;

/// What makes a sound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    /// Nobody speaks.
    #[default]
    Quiet,
    /// Only air, as in an s.
    Air,
    /// A voice.
    Voice,
}

/// Which numbers of a frame are written as differences from the frame before it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum After {
    Nothing,
    /// Nothing, but the filter of a voice stays as it is.
    Skipped,
    Frame,
}

/// How long a frame is.
#[derive(Clone, Copy)]
struct Size {
    /// How many samples there are in a millisecond: 8, 12 or 16.
    khz: usize,
    /// How many parts of 5 ms it has: 2 or 4.
    quarters: usize,
}

/// What a frame of one channel says.
struct Said {
    kind: Kind,
    is_high: bool,
    gains: [i32; 4],
    shape: usize,
    left: [i32; ORDER],
    /// How far the filter goes from that of the last frame to its own, in quarters.
    between: i32,
    lags: [usize; 4],
    filters: [[i32; 5]; 4],
    scale: i32,
    seed: i32,
}

/// The noise that is heard where nobody speaks.
#[derive(Clone)]
struct Quiet {
    shape: [i32; ORDER],
    gain: i32,
    sound: [i32; MOST],
    last: [i32; ORDER],
    seed: i32,
}

/// Samples with another number of them in a second.
#[derive(Clone)]
struct Faster {
    khz: usize,
    late: Vec<i32>,
    state: [i32; 6],
    held: [i32; 8],
}

/// One channel.
#[derive(Clone)]
struct Channel {
    khz: usize,
    /// The last 20 ms, and room for two quarters.
    sound: [i32; MOST + 160],
    last: [i32; ORDER],
    level: i32,
    gain: i32,
    shape: [i32; ORDER],
    /// Whether nothing was read before.
    is_new: bool,
    said_lag: i32,
    said_kind: Kind,
    quiet: Quiet,
    faster: Faster,
}

/// Reads frames one after another.
pub struct Voice {
    channels: [Channel; 2],
    /// How many channels the last frame had.
    coded: usize,
    /// The last two samples of the middle and of the side.
    ends: [[i32; 2]; 2],
    /// How much of the middle is in the side.
    parts: [i32; 2],
    had_no_side: bool,
}

/// The upper 32 bits of what 16 bits of `b` make of it.
fn part(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b as i16)) >> 16) as i32
}

fn product(a: i32, b: i32) -> i32 {
    ((i64::from(a) * i64::from(b)) >> 16) as i32
}

fn round(x: i32, bits: u32) -> i32 {
    ((x >> (bits - 1)) + 1) >> 1
}

fn round_long(x: i64, bits: u32) -> i32 {
    (((x >> (bits - 1)) + 1) >> 1) as i32
}

fn short(x: i32) -> i32 {
    x.clamp(-32768, 32767)
}

fn roll(seed: i32) -> i32 {
    seed.wrapping_mul(196_314_165).wrapping_add(907_633_515)
}

/// `x` moved up, or down where that is below 0.
fn moved(x: i32, down: i32) -> i32 {
    if down < 0 {
        (i64::from(x) << -down).clamp(i32::MIN.into(), i32::MAX.into()) as i32
    } else {
        x.checked_shr(down as u32).unwrap_or(0)
    }
}

/// 2 to the power of `bits` through `x`, nearly.
fn one_through(x: i32, bits: i32) -> i32 {
    let lead = x.unsigned_abs().leading_zeros() as i32 - 1;
    let x = x << lead;
    let by = (i32::MAX >> 2) / (x >> 16);
    let left = ((1 << 29) - part(x, by)) << 3;
    moved((by << 16).wrapping_add(product(left, by)), 61 - lead - bits)
}

/// `a` through `b`, 65536 times as large, nearly.
fn through(a: i32, b: i32) -> i32 {
    let [first, second] = [a, b].map(|x| x.unsigned_abs().leading_zeros() as i32 - 1);
    let (a, b) = (a << first, b << second);
    let by = (i32::MAX >> 2) / (b >> 16);
    let is = part(a, by);
    let much = ((i64::from(b) * i64::from(is)) >> 32) as i32;
    let left = a.wrapping_sub(much << 3);
    moved(is.wrapping_add(part(left, by)), 29 + first - second - 16)
}

fn root(x: i32) -> i32 {
    if x <= 0 {
        return 0;
    }
    let lead = x.leading_zeros();
    let more = x.rotate_right(24_u32.wrapping_sub(lead) & 31) & 0x7f;
    let y = if lead & 1 == 1 { 32768 } else { 46214 } >> (lead >> 1);
    y + part(y, 213 * more)
}

/// 2 to the power of `log` through 128, nearly.
fn power(log: i32) -> i32 {
    let (is, more) = (1 << (log >> 7), log & 0x7f);
    let more = more + part(more * (128 - more), -174);
    if log < 2048 {
        is + ((is * more) >> 7)
    } else {
        is + (is >> 7) * more
    }
}

impl Size {
    /// For frames of that many milliseconds. Those longer than 20 are several.
    fn new(khz: usize, ms: usize) -> Self {
        let quarters = if ms == 10 { 2 } else { 4 };
        Self { khz, quarters }
    }

    fn quarter(self) -> usize {
        5 * self.khz
    }

    fn len(self) -> usize {
        self.quarters * self.quarter()
    }

    fn order(self) -> usize {
        if self.khz == 16 { 16 } else { 10 }
    }
}

/// The filter that stands for these frequencies, which rise from 0 to 32768.
fn filter(all: &[i32]) -> [i32; ORDER] {
    const PLACES: [usize; 16] = [0, 15, 8, 7, 4, 11, 12, 3, 2, 13, 10, 5, 6, 9, 14, 1];
    const PLACES_LOW: [usize; 10] = [0, 9, 6, 3, 4, 5, 8, 1, 2, 7];
    let order = all.len();
    let half = order / 2;
    let places = if order == 16 {
        &PLACES[..]
    } else {
        &PLACES_LOW
    };
    let mut waves = [0; ORDER];
    for (x, place) in all.iter().zip(places) {
        let (at, more) = ((x >> 8) as usize, x & 0xff);
        let [a, b] = [at, at + 1].map(|at| i32::from(COSINE[at]));
        waves[*place] = round((a << 8) + (b - a) * more, 4);
    }
    let both = [0, 1].map(|first| {
        let mut is = [0_i32; ORDER / 2 + 1];
        is[0] = 1 << 16;
        is[1] = -waves[first];
        for k in 1..half {
            let wave = waves[first + 2 * k];
            let by = |x: i32| round_long(i64::from(wave) * i64::from(x), 16);
            is[k + 1] = (is[k - 1] << 1).wrapping_sub(by(is[k]));
            for n in (2..=k).rev() {
                is[n] = is[n].wrapping_add(is[n - 2]).wrapping_sub(by(is[n - 1]));
            }
            is[1] = is[1].wrapping_sub(wave);
        }
        is
    });
    let mut long = [0_i32; ORDER];
    for k in 0..half {
        let sum = both[0][k + 1].wrapping_add(both[0][k]);
        let less = both[1][k + 1].wrapping_sub(both[1][k]);
        long[k] = less.wrapping_neg().wrapping_sub(sum);
        long[order - 1 - k] = less.wrapping_sub(sum);
    }
    let long = &mut long[..order];
    // A number that is too large makes all of them smaller.
    let mut fits = false;
    for _ in 0..10 {
        let (mut most, mut at) = (0, 0);
        for (k, x) in long.iter().enumerate() {
            if x.wrapping_abs() > most {
                (most, at) = (x.wrapping_abs(), k as i32);
            }
        }
        let most = round(most, 5);
        if most <= 32767 {
            fits = true;
            break;
        }
        let most = most.min(163_838);
        narrow(
            long,
            65470 - ((most - 32767) << 14) / ((most * (at + 1)) >> 2),
        );
    }
    let mut is = [0; ORDER];
    for (is, x) in is.iter_mut().zip(long.iter_mut()) {
        *is = round(*x, 5);
        if !fits {
            *is = short(*is);
            *x = *is << 5;
        }
    }
    for i in 0..16 {
        if is_steady(&is[..order]) {
            break;
        }
        narrow(long, 65536 - (2 << i));
        for (is, x) in is.iter_mut().zip(&*long) {
            *is = round(*x, 5);
        }
    }
    is
}

/// Makes a filter ring less.
fn narrow(all: &mut [i32], by: i32) {
    let mut now = by;
    for x in all {
        *x = product(now, *x);
        now += round(now.wrapping_mul(by - 65536), 16);
    }
}

/// Whether what goes through a filter never gets louder and louder.
fn is_steady(all: &[i32]) -> bool {
    const MOST: i32 = 16_773_022;
    if all.iter().sum::<i32>() >= 4096 {
        return false;
    }
    let mut now = [0; ORDER];
    for (now, x) in now.iter_mut().zip(all) {
        *now = x << 12;
    }
    let upper = |a: i32, b: i32| ((i64::from(a) * i64::from(b)) >> 32) as i32;
    let mut gain = 1 << 30;
    for k in (0..all.len()).rev() {
        if now[k].abs() > MOST {
            return false;
        }
        let back = -(now[k] << 7);
        let less = (1 << 30) - upper(back, back);
        gain = upper(gain, less) << 2;
        if k == 0 {
            break;
        }
        let bits = 32 - less.leading_zeros() as i32;
        let more = i64::from(one_through(less, bits + 30));
        let old = now;
        for (n, now) in now.iter_mut().enumerate().take(k) {
            let mirrored = round_long(i64::from(old[k - 1 - n]) * i64::from(back), 31);
            let x = i64::from(old[n].saturating_sub(mirrored)) * more;
            let x = ((x >> (bits - 1)) + 1) >> 1;
            let Ok(x) = i32::try_from(x) else {
                return false;
            };
            *now = x;
        }
    }
    gain >= 107_374
}

/// Keeps frequencies so far apart as each of them has to be.
fn part_them(all: &mut [i32], apart: &[i16]) {
    let order = all.len();
    let apart = |i: usize| i32::from(apart[i]);
    for _ in 0..20 {
        let room = |i: usize| {
            let below = if i == 0 { 0 } else { all[i - 1] };
            let above = if i == order { 1 << 15 } else { all[i] };
            above - below - apart(i)
        };
        let worst = (0..=order).min_by_key(|i| room(*i)).unwrap_or(0);
        if room(worst) >= 0 {
            return;
        }
        if worst == 0 {
            all[0] = apart(0);
        } else if worst == order {
            all[order - 1] = (1 << 15) - apart(order);
        } else {
            let half = apart(worst) >> 1;
            let least = (0..worst).map(apart).sum::<i32>() + half;
            let most = (1 << 15) - (worst + 1..=order).map(apart).sum::<i32>() - half;
            let middle = round(all[worst - 1] + all[worst], 1);
            let middle = middle.min(most).max(least);
            all[worst - 1] = middle - half;
            all[worst] = all[worst - 1] + apart(worst);
        }
    }
    all.sort_unstable();
    let mut below = 0;
    for (i, x) in all.iter_mut().enumerate() {
        *x = (*x).max(short(below + apart(i)));
        below = *x;
    }
    let mut above = 1 << 15;
    for (i, x) in all.iter_mut().enumerate().rev() {
        *x = (*x).min(above - apart(i + 1));
        above = *x;
    }
}

/// The frequencies that a frame says.
fn frequencies(size: Size, shape: usize, left: &[i32; ORDER]) -> [i32; ORDER] {
    let order = size.order();
    let mut is = [0; ORDER];
    let its = &mut is[..order];
    let usual: &[u8] = if order == 16 {
        &SHAPES_HIGH[shape]
    } else {
        &SHAPES_LOW[shape]
    };
    for (x, usual) in its.iter_mut().zip(usual) {
        *x = i32::from(*usual) << 7;
    }
    let step = if order == 16 { 9830 } else { 11796 };
    let mut more = [0; ORDER];
    let mut next = 0;
    for i in (0..order).rev() {
        let (_, share) = left_how(order, shape, i);
        let x = left[i] << 10;
        next = ((next * share) >> 8) + part(x - x.signum() * 102, step);
        more[i] = next;
    }
    let near = |a: i32, b: i32| (1 << 17) / (b - a).max(1);
    let weights: [i32; ORDER] = std::array::from_fn(|i| {
        if i >= order {
            return 0;
        }
        let below = if i == 0 { 0 } else { its[i - 1] };
        let above = its.get(i + 1).copied().unwrap_or(1 << 15);
        (near(below, its[i]) + near(its[i], above)).min(32767)
    });
    for ((x, more), weight) in its.iter_mut().zip(more).zip(weights) {
        *x = (*x + (more << 14) / root(weight << 16)).clamp(0, 32767);
    }
    let apart: &[i16] = if order == 16 { &APART_HIGH } else { &APART_LOW };
    part_them(its, apart);
    is
}

/// How what is left of a frequency is written, and how much of the next one is in it.
fn left_how(order: usize, shape: usize, i: usize) -> (usize, i32) {
    let (how, next): (u8, [&[u8]; 2]) = if order == 16 {
        (
            LEFT_HOW_HIGH[shape][i / 2],
            [&LEFT_NEXT_HIGH[0], &LEFT_NEXT_HIGH[1]],
        )
    } else {
        (
            LEFT_HOW_LOW[shape][i / 2],
            [&LEFT_NEXT_LOW[0], &LEFT_NEXT_LOW[1]],
        )
    };
    let how = usize::from(how >> (4 * (i % 2)));
    let next = next[how & 1].get(i).copied().unwrap_or(0);
    (how >> 1 & 7, i32::from(next))
}

/// Reads how the numbers of a frame are, each one times its sign.
fn numbers(from: &mut Range, kind: Kind, is_high: bool, len: usize) -> [i32; MOST] {
    fn halves(from: &mut Range, sum: i32, to: &mut [i32]) {
        if sum == 0 {
            return;
        }
        let half = to.len() / 2;
        if half == 0 {
            to[0] = sum;
            return;
        }
        let table = match half {
            1 => &HALVES_2,
            2 => &HALVES_4,
            4 => &HALVES_8,
            _ => &HALVES_16,
        };
        let first = from.of(&table[usize::from(HALVES_AT[sum as usize])..]);
        let (left, right) = to.split_at_mut(half);
        halves(from, first, left);
        halves(from, sum - first, right);
    }
    let mut all = [0; MOST];
    let rate = from.of(&RATE[kind as usize >> 1]) as usize;
    let mut sums = [(0, 0); MOST / 16];
    let sums = &mut sums[..len.div_ceil(16)];
    for (sum, low) in &mut *sums {
        *sum = from.of(&SUMS[rate]);
        while *sum == 17 {
            *low += 1;
            // After ten times it is enough.
            *sum = from.of(&SUMS[9][usize::from(*low == 10)..]);
        }
    }
    for ((sum, _), to) in sums.iter().zip(all.as_chunks_mut::<16>().0) {
        halves(from, *sum, to);
    }
    for ((_, low), to) in sums.iter().zip(all.as_chunks_mut::<16>().0) {
        for x in to {
            for _ in 0..*low {
                *x = *x << 1 | from.of(&[120, 0]);
            }
        }
    }
    let signs = &SIGNS[2 * kind as usize + usize::from(is_high)];
    for ((sum, _), to) in sums.iter().zip(all.as_chunks_mut::<16>().0) {
        let sign = [signs[6.min(*sum as usize)], 0];
        for x in to.iter_mut().filter(|x| **x > 0) {
            if from.of(&sign) == 0 {
                *x = -*x;
            }
        }
    }
    all
}

/// Puts the last samples through a filter.
fn sing(last: &[i32], filter: &[i32]) -> i32 {
    let known = last.iter().rev().zip(filter);
    let half = filter.len() as i32 / 2;
    known.fold(half, |sum, (x, by)| sum.wrapping_add(part(*x, *by)))
}

impl Quiet {
    fn new(order: usize) -> Self {
        let step = 32767 / (order as i32 + 1);
        let mut shape = [0; ORDER];
        for (i, x) in (1..).zip(&mut shape[..order]) {
            *x = i * step;
        }
        Self {
            shape,
            gain: 0,
            sound: [0; MOST],
            last: [0; ORDER],
            seed: 3_176_576,
        }
    }

    /// Learns from a frame in which nobody speaks.
    fn learn(&mut self, size: Size, shape: &[i32; ORDER], gains: &[i32], sound: &[i32]) {
        for (x, new) in self.shape.iter_mut().zip(shape) {
            *x += part(new - *x, 16348);
        }
        let quarter = size.quarter();
        let mut loudest = 0;
        for (i, gain) in gains.iter().enumerate() {
            if *gain > gains[loudest] {
                loudest = i;
            }
        }
        self.sound.copy_within(..size.len() - quarter, quarter);
        self.sound[..quarter].copy_from_slice(&sound[loudest * quarter..][..quarter]);
        for gain in gains {
            self.gain += part(gain - self.gain, 4634);
        }
    }

    /// Adds noise to a frame.
    fn add(&mut self, size: Size, to: &mut [i32]) {
        let order = size.order();
        let filter = filter(&self.shape[..order]);
        let mut every = 255;
        while every > to.len() {
            every >>= 1;
        }
        let mut all = self.last.to_vec();
        for to in to {
            self.seed = roll(self.seed);
            let is = self.sound[(self.seed >> 24) as usize & every];
            let is = short(product(is, self.gain >> 4));
            let sum = sing(&all, &filter[..order]);
            all.push(is.wrapping_add(sum << 4));
            *to = short(*to + round(sum, 6));
        }
        self.last.copy_from_slice(&all[all.len() - ORDER..]);
    }
}

impl Faster {
    fn new(khz: usize) -> Self {
        let late = match khz {
            8 => 0,
            12 => 4,
            _ => 7,
        };
        Self {
            khz,
            late: vec![0; late],
            state: [0; 6],
            held: [0; 8],
        }
    }

    /// The same sound with 48 samples in a millisecond.
    fn next(&mut self, sound: &[i32]) -> Vec<i32> {
        let mut all = std::mem::take(&mut self.late);
        let late = all.len();
        all.extend(sound);
        self.late = all.split_off(all.len() - late);
        let mut to = Vec::with_capacity(sound.len() * 48 / self.khz);
        let (first, rest) = all.split_at(self.khz);
        for some in std::iter::once(first).chain(rest.chunks(10 * self.khz)) {
            self.some(some, &mut to);
        }
        to
    }

    fn some(&mut self, sound: &[i32], to: &mut Vec<i32>) {
        const FILTERS: [[i32; 3]; 2] = [[1746, 14986, -26453], [6854, 25769, -9994]];
        let mut all = self.held.to_vec();
        for x in sound {
            for (state, filter) in self.state.as_chunks_mut::<3>().0.iter_mut().zip(FILTERS) {
                let mut now = x << 10;
                for (i, (state, by)) in state.iter_mut().zip(filter).enumerate() {
                    let less = now.wrapping_sub(*state);
                    let more = if i == 2 {
                        less.wrapping_add(part(less, by))
                    } else {
                        part(less, by)
                    };
                    let next = state.wrapping_add(more);
                    *state = now.wrapping_add(more);
                    now = next;
                }
                all.push(short(round(now, 10)));
            }
        }
        // So far two samples of the output are apart, 65536 times as far, and never less.
        let step = (self.khz * 2 * 65536).div_ceil(48);
        for at in (0..sound.len() << 17).step_by(step) {
            let place = ((at & 0xffff) * 12) >> 16;
            let from = &all[at >> 16..][..8];
            let sum: i32 = (0..4)
                .map(|i| {
                    from[i] * i32::from(BETWEEN[place][i])
                        + from[7 - i] * i32::from(BETWEEN[11 - place][i])
                })
                .sum();
            to.push(short(round(sum, 15)));
        }
        self.held.copy_from_slice(&all[all.len() - 8..]);
    }
}

impl Channel {
    fn new(khz: usize) -> Self {
        Self {
            khz,
            sound: [0; MOST + 160],
            last: [0; ORDER],
            level: 10,
            gain: 1 << 16,
            shape: [0; ORDER],
            is_new: true,
            said_lag: 0,
            said_kind: Kind::Quiet,
            quiet: Quiet::new(if khz == 16 { 16 } else { 10 }),
            faster: Faster::new(khz),
        }
    }

    /// Goes on with another number of samples.
    fn set(&mut self, khz: usize) {
        if self.khz != khz {
            *self = Self {
                gain: self.gain,
                said_lag: self.said_lag,
                said_kind: self.said_kind,
                ..Self::new(khz)
            };
        }
    }

    /// Reads all numbers of a frame that come before its samples.
    fn said(&mut self, from: &mut Range, size: Size, speaks: bool, after: After) -> Said {
        let how = if speaks {
            from.of(&KIND_SPEAKS) + 2
        } else {
            from.of(&KIND_SILENT)
        };
        let kind = [Kind::Quiet, Kind::Air, Kind::Voice][how as usize >> 1];
        let mut gains = [0; 4];
        for (i, gain) in gains.iter_mut().enumerate().take(size.quarters) {
            *gain = if i > 0 || after == After::Frame {
                from.of(&LOUDER)
            } else {
                from.of(&LOUD[kind as usize]) << 3 | from.of(&EIGHT)
            };
        }
        let order = size.order();
        let is_voice = kind == Kind::Voice;
        let shapes = if order == 16 { &SHAPE_HIGH } else { &SHAPE_LOW };
        let shape = from.of(&shapes[usize::from(is_voice)]) as usize;
        let mut left = [0; ORDER];
        for (i, left) in left.iter_mut().enumerate().take(order) {
            const FURTHER: [u8; 7] = [100, 40, 16, 7, 3, 1, 0];
            let (how, _) = left_how(order, shape, i);
            let table = if order == 16 { &LEFT_HIGH } else { &LEFT_LOW };
            *left = from.of(&table[how]) - 4;
            if left.abs() == 4 {
                *left += left.signum() * from.of(&FURTHER);
            }
        }
        let between = if size.quarters == 4 {
            from.of(&[243, 221, 192, 181, 0])
        } else {
            4
        };
        let mut said = Said {
            kind,
            is_high: how & 1 == 1,
            gains,
            shape,
            left,
            between,
            lags: [0; 4],
            filters: [[0; 5]; 4],
            scale: 0,
            seed: 0,
        };
        if is_voice {
            self.voice(from, size, after, &mut said);
        }
        self.said_kind = kind;
        said.seed = from.of(&[192, 128, 64, 0]);
        said
    }

    /// Reads how a voice repeats itself.
    fn voice(&mut self, from: &mut Range, size: Size, after: After, said: &mut Said) {
        let khz = size.khz as i32;
        let is_known = after == After::Frame && self.said_kind == Kind::Voice;
        let more = if is_known { from.of(&LAG_MORE) } else { 0 };
        self.said_lag = if more > 0 {
            self.said_lag + more - 9
        } else {
            let high = from.of(&LAG) * (khz >> 1);
            high + match khz {
                16 => from.of(&EIGHT),
                12 => from.of(&[213, 171, 128, 85, 43, 0]),
                _ => from.of(&[192, 128, 64, 0]),
            }
        };
        let mut bent = |bends: &[u8], bent: &[&[i8]]| {
            let which = from.of(bends) as usize;
            for (lag, bent) in said.lags.iter_mut().zip(bent) {
                let is = 2 * khz + self.said_lag + i32::from(bent[which]);
                *lag = is.clamp(2 * khz, 18 * khz) as usize;
            }
        };
        match (khz, size.quarters) {
            (8, 4) => bent(&BENDS_LOW, &BENT_LOW.each_ref().map(|x| &x[..])),
            (8, _) => bent(&BENDS_SHORT_LOW, &BENT_SHORT_LOW.each_ref().map(|x| &x[..])),
            (_, 4) => bent(&BENDS, &BENT.each_ref().map(|x| &x[..])),
            _ => bent(&BENDS_SHORT, &BENT_SHORT.each_ref().map(|x| &x[..])),
        }
        let (table, filters): (&[u8], &[[i8; 5]]) = match from.of(&VOICE_LIST) {
            0 => (&VOICE_0, &VOICE_FILTERS_0),
            1 => (&VOICE_1, &VOICE_FILTERS_1),
            _ => (&VOICE_2, &VOICE_FILTERS_2),
        };
        for filter in &mut said.filters[..size.quarters] {
            *filter = filters[from.of(table) as usize].map(|x| i32::from(x) << 7);
        }
        let scale = if after == After::Nothing {
            from.of(&[128, 64, 0])
        } else {
            0
        };
        said.scale = [15565, 12288, 8192][scale as usize];
    }

    /// How loud each quarter is.
    fn gains(&mut self, size: Size, said: &Said, after: After) -> [i32; 4] {
        let mut gains = [0; 4];
        for (i, gain) in gains.iter_mut().enumerate().take(size.quarters) {
            let is = said.gains[i];
            self.level = if i == 0 && after != After::Frame {
                is.max(self.level - 16)
            } else {
                let (is, large) = (is - 4, 8 + self.level);
                self.level + if is > large { 2 * is - large } else { is }
            };
            self.level = self.level.clamp(0, 63);
            *gain = power((part(1_907_825, self.level) + 2090).min(3967));
        }
        gains
    }

    /// Reads a frame.
    fn next(&mut self, from: &mut Range, size: Size, speaks: bool, after: After) -> Vec<i32> {
        let said = self.said(from, size, speaks, after);
        let numbers = numbers(from, said.kind, said.is_high, size.len());
        let gains = self.gains(size, &said, after);
        self.sound(size, &said, &gains, &numbers)
    }

    fn sound(&mut self, size: Size, said: &Said, gains: &[i32; 4], numbers: &[i32]) -> Vec<i32> {
        let (order, quarter, len) = (size.order(), size.quarter(), size.len());
        let past = 20 * size.khz;
        let shape = frequencies(size, said.shape, &said.left);
        let last = filter(&shape[..order]);
        let changes = said.between < 4 && !self.is_new;
        let first = if changes {
            let mut between = self.shape;
            for (x, new) in between.iter_mut().zip(&shape) {
                *x += (said.between * (new - *x)) >> 2;
            }
            filter(&between[..order])
        } else {
            last
        };
        self.shape = shape;
        let offset = [[100, 240], [32, 100]][said.kind as usize >> 1][usize::from(said.is_high)];
        let mut seed = said.seed;
        let mut comes = [0; MOST];
        for (to, x) in comes[..len].iter_mut().zip(numbers) {
            seed = roll(seed);
            let is = (x << 14) - ((x.signum() * 80) << 4) + (offset << 4);
            *to = if seed < 0 { -is } else { is };
            seed = seed.wrapping_add(*x);
        }
        // What the voice sounded like before the mouth, twice as large.
        let mut voice = [0; 2 * MOST];
        let mut to = vec![0; len];
        let mut all = [0; ORDER + 80];
        all[..ORDER].copy_from_slice(&self.last);
        for k in 0..size.quarters {
            let filter = if k < 2 { &first } else { &last };
            let filter = &filter[..order];
            let gain = gains[k];
            let mut less = one_through(gain, 47);
            let mut by = 1 << 16;
            if gain != self.gain {
                by = through(self.gain, gain);
                all[..ORDER].iter_mut().for_each(|x| *x = product(by, *x));
            }
            self.gain = gain;
            let begins = k * quarter;
            let mut its = [0; 80];
            let its = &mut its[..quarter];
            its.copy_from_slice(&comes[begins..begins + quarter]);
            if said.kind == Kind::Voice {
                let lag = said.lags[k];
                let known = past + begins - lag - 2..past + begins;
                if k == 0 || k == 2 && changes {
                    // Another mouth: what it was before is found out of the sound.
                    if k == 2 {
                        self.sound[past..past + begins].copy_from_slice(&to[..begins]);
                    } else {
                        less = part(less, said.scale) << 2;
                    }
                    for at in known {
                        let own = self.sound[at - order..at].iter().rev();
                        let sum = own
                            .zip(filter)
                            .fold(0_i32, |sum, (x, by)| sum.wrapping_add(x.wrapping_mul(*by)));
                        let is = (self.sound[at] << 12).wrapping_sub(sum);
                        voice[at] = part(less, short(round(is, 12)));
                    }
                } else if by != 1 << 16 {
                    voice[known].iter_mut().for_each(|x| *x = product(by, *x));
                }
                for (i, x) in its.iter_mut().enumerate() {
                    let at = past + begins + i;
                    let near = voice[at - lag - 2..=at - lag + 2].iter().rev();
                    let sum = near
                        .zip(said.filters[k])
                        .fold(2_i32, |sum, (x, by)| sum.wrapping_add(part(*x, by)));
                    *x = x.wrapping_add(sum << 1);
                    voice[at] = x.wrapping_shl(1);
                }
            }
            for (i, x) in its.iter().enumerate() {
                let sum = sing(&all[ORDER + i - order..ORDER + i], filter);
                let is = x.wrapping_add(sum.wrapping_shl(4));
                all[ORDER + i] = is;
                to[begins + i] = short(round(product(is, gain >> 6), 8));
            }
            all.copy_within(quarter..quarter + ORDER, 0);
        }
        self.last.copy_from_slice(&all[..ORDER]);
        self.keep(size, &to);
        self.is_new = false;
        if said.kind == Kind::Quiet {
            self.quiet
                .learn(size, &shape, &gains[..size.quarters], &comes);
        }
        self.quiet.last = [0; ORDER];
        to
    }

    /// Lets the last sound fade away, and goes on with noise.
    fn lost(&mut self, size: Size) -> Vec<i32> {
        let order = size.order();
        let filter = filter(&self.shape[..order]);
        let mut all = self.last.to_vec();
        let mut to = Vec::with_capacity(size.len());
        for _ in 0..size.len() {
            let is = sing(&all, &filter[..order]).wrapping_shl(4);
            all.push(is);
            to.push(short(round(product(is, self.gain >> 6), 8)));
        }
        self.last.copy_from_slice(&all[all.len() - ORDER..]);
        self.keep(size, &to);
        self.level = 10;
        self.quiet.add(size, &mut to);
        to
    }

    /// Keeps the last 20 ms.
    fn keep(&mut self, size: Size, sound: &[i32]) {
        let past = 20 * size.khz;
        self.sound.copy_within(sound.len()..past, 0);
        self.sound[past - sound.len()..past].copy_from_slice(sound);
    }
}

/// One of eight.
const EIGHT: [u8; 8] = [224, 192, 160, 128, 96, 64, 32, 0];

impl Voice {
    pub fn new() -> Self {
        Self {
            channels: [Channel::new(16), Channel::new(16)],
            coded: 0,
            ends: [[0; 2]; 2],
            parts: [0; 2],
            had_no_side: false,
        }
    }

    /// Reads as many frames as there are in so many milliseconds, for `channels` of the output.
    /// All channels of a moment come beside each other.
    pub fn next(
        &mut self,
        from: &mut Range,
        khz: usize,
        ms: usize,
        coded: usize,
        channels: usize,
    ) -> Vec<i32> {
        let size = Size::new(khz, ms);
        let frames = ms.div_ceil(20);
        if coded > self.coded {
            self.channels[1] = Channel::new(khz);
        }
        // The right side goes on for a while when there is only a middle from now on.
        let mut ends_right = coded == 1 && self.coded == 2 && khz == self.channels[0].khz;
        for channel in &mut self.channels[..coded] {
            channel.set(khz);
        }
        if channels == 2 && coded == 2 && self.coded == 1 {
            self.parts = [0; 2];
            self.ends[1] = [0; 2];
            self.channels[1].faster = self.channels[0].faster.clone();
        }
        self.coded = coded;
        let mut speaks = [[false; 3]; 2];
        let mut again = [false; 2];
        for (speaks, again) in speaks.iter_mut().zip(&mut again).take(coded) {
            speaks[..frames].iter_mut().for_each(|is| *is = from.is(1));
            *again = from.is(1);
        }
        self.skip(from, size, frames, &again[..coded]);
        let mut to = Vec::new();
        for i in 0..frames {
            let mut parts = [0; 2];
            let mut no_side = false;
            if coded == 2 {
                parts = sides(from);
                no_side = !speaks[1][i] && from.of(&[64, 0]) == 1;
                if !no_side && self.had_no_side {
                    let side = &mut self.channels[1];
                    side.sound.fill(0);
                    side.last = [0; ORDER];
                    (side.level, side.is_new) = (10, true);
                }
            }
            let sounds: Vec<Vec<i32>> = (0..coded)
                .map(|n| {
                    if n == 1 && no_side {
                        return vec![0; size.len()];
                    }
                    let after = match (i, n) {
                        (0, _) => After::Nothing,
                        (_, 1) if self.had_no_side => After::Skipped,
                        _ => After::Frame,
                    };
                    self.channels[n].next(from, size, speaks[n][i], after)
                })
                .collect();
            self.had_no_side = no_side;
            self.write(size, sounds, parts, ends_right, channels, &mut to);
            ends_right = false;
        }
        to
    }

    /// Leaves out what is there once more for whoever did not get the last packet.
    fn skip(&mut self, from: &mut Range, size: Size, frames: usize, again: &[bool]) {
        let mut which = [[false; 3]; 2];
        for (which, _) in which.iter_mut().zip(again).filter(|(_, again)| **again) {
            let bits = match frames {
                1 => 1,
                2 => from.of(&[203, 150, 0]) + 1,
                _ => from.of(&[215, 195, 166, 125, 110, 82, 0]) + 1,
            };
            *which = [0, 1, 2].map(|i| bits >> i & 1 == 1);
        }
        for i in 0..frames {
            for n in (0..again.len()).filter(|n| which[*n][i]) {
                if again.len() == 2 && n == 0 {
                    sides(from);
                    if !which[1][i] {
                        from.of(&[64, 0]);
                    }
                }
                let after = if i > 0 && which[n][i - 1] {
                    After::Frame
                } else {
                    After::Nothing
                };
                let said = self.channels[n].said(from, size, true, after);
                numbers(from, said.kind, said.is_high, size.len());
            }
        }
    }

    /// Lets the last frame fade away for so many milliseconds.
    pub fn lost(&mut self, ms: usize, channels: usize) -> Vec<i32> {
        let mut to = Vec::new();
        for _ in 0..ms.div_ceil(20) {
            let size = Size::new(self.channels[0].khz, ms);
            let sounds = self.channels[..self.coded]
                .iter_mut()
                .map(|one| one.lost(size));
            let sounds = sounds.collect();
            self.write(size, sounds, self.parts, false, channels, &mut to);
        }
        to
    }

    /// Makes left and right out of the middle and the side, with 48 samples in a millisecond.
    fn write(
        &mut self,
        size: Size,
        mut sounds: Vec<Vec<i32>>,
        parts: [i32; 2],
        ends_right: bool,
        channels: usize,
        to: &mut Vec<i32>,
    ) {
        for (sound, ends) in sounds.iter_mut().zip(&mut self.ends) {
            let last = [sound[sound.len() - 2], sound[sound.len() - 1]];
            sound.splice(..0, std::mem::replace(ends, last));
        }
        if channels == 2
            && let [middle, side] = &mut sounds[..]
        {
            self.turn(size, middle, side, parts);
        }
        // Everything is one sample late, so that the middle knows the one after it.
        let ends = 1..=size.len();
        let mut lines: Vec<Vec<i32>> = sounds
            .iter()
            .zip(&mut self.channels)
            .take(channels)
            .map(|(sound, channel)| channel.faster.next(&sound[ends.clone()]))
            .collect();
        if lines.len() < channels {
            let right = if ends_right {
                self.channels[1].faster.next(&sounds[0][ends])
            } else {
                lines[0].clone()
            };
            lines.push(right);
        }
        for i in 0..lines[0].len() {
            to.extend(lines.iter().map(|line| line[i]));
        }
    }

    fn turn(&mut self, size: Size, middle: &mut [i32], side: &mut [i32], parts: [i32; 2]) {
        let soon = 8 * size.khz;
        let each = 65536 / soon as i32;
        let mut now = self.parts;
        let steps = [0, 1].map(|i| round((parts[i] - now[i]) * each, 16));
        for n in 0..size.len() {
            if n < soon {
                now = [now[0] + steps[0], now[1] + steps[1]];
            } else {
                now = parts;
            }
            let near = (middle[n] + middle[n + 2] + (middle[n + 1] << 1)) << 9;
            let sum = (side[n + 1] << 8) + part(near, now[0]) + part(middle[n + 1] << 11, now[1]);
            side[n + 1] = short(round(sum, 8));
        }
        self.parts = parts;
        for n in 1..=size.len() {
            let (m, s) = (middle[n], side[n]);
            (middle[n], side[n]) = (short(m + s), short(m - s));
        }
    }
}

/// Reads how much of the middle is in the side.
fn sides(from: &mut Range) -> [i32; 2] {
    let both = from.of(&SIDES) as usize;
    let [low, high] = [both / 5, both % 5].map(|high| {
        let at = from.of(&[171, 85, 0]) as usize + 3 * high;
        let step = from.of(&[205, 154, 102, 51, 0]);
        let [a, b] = [at, at + 1].map(|at| i32::from(SIDE_PARTS[at]));
        a + part(b - a, 6554) * (2 * step + 1)
    });
    [low - high, high]
}
