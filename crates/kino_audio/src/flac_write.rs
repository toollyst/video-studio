//! Writes FLAC, as RFC 9639 says it: every sample stays as it is, and yet the file is smaller.

use md5::{Digest, Md5};

use crate::bits::ToBits;
use crate::flac::{check, short_check};
use crate::wav::{Depth, write_samples};

/// How many moments a frame has. The last one can have fewer.
const EACH: usize = 4096;
/// So many samples before one can say what it will be.
const MOST_BEFORE: usize = 12;
/// How many bits each of their weights has.
const PRECISION: u32 = 14;
/// A frame is parted into halves up to so many times, and each part has its own length of numbers.
const MOST_HALVES: u32 = 8;
/// How many lengths there are.
const LENGTHS: usize = 31;
/// More than any part takes, and yet a sum of them is still a number.
const NOT_TRIED: u64 = 1 << 40;
/// How many bytes stand at the beginning of a file and say what is in it.
const INFO: usize = 34;

/// Makes a sound smaller without leaving out anything.
pub struct FlacWriter {
    rate: u32,
    depth: Depth,
    bits: u32,
    /// How many moments there will be.
    total: u64,
    /// What is not in a frame yet, one line for each side.
    waiting: [Vec<i64>; 2],
    number: u64,
    /// How large the smallest frame is, and the largest.
    sizes: Option<[u32; 2]>,
    sum: Option<Md5>,
    summed: [u8; 16],
    /// How many samples were too loud.
    pub loud: usize,
}

/// One side of a frame, made as small as it gets.
struct Line {
    kind: Kind,
    /// How many bits at the end are 0 in all samples.
    less: u32,
    /// How many bits each sample has without these.
    bits: u32,
    samples: Vec<i64>,
    /// How many bits all of it takes.
    size: u64,
}

enum Kind {
    /// All samples are the same.
    Same,
    Plain,
    /// The samples before one say what it will be, and `rest` is by how much that is wrong.
    Expected {
        before: usize,
        /// The weights of them and how far their sum is moved, unless they are the usual ones.
        own: Option<(Vec<i64>, u32)>,
        rest: Vec<u32>,
        rice: Rice,
    },
}

/// How numbers are written of which most are small.
struct Rice {
    size: u64,
    halves: u32,
    /// How many bits the length of a part has.
    wide: u32,
    lengths: Vec<u32>,
}

impl FlacWriter {
    /// Begins a sound that has `total` moments with two sides. `None` when its numbers have a
    /// point, which FLAC does not know.
    #[must_use]
    pub fn new(rate: u32, depth: Depth, total: u64) -> Option<Self> {
        let bits = match depth {
            Depth::Sixteen => 16,
            Depth::TwentyFour => 24,
            Depth::Float => return None,
        };
        Some(Self {
            rate,
            depth,
            bits,
            total,
            waiting: Default::default(),
            number: 0,
            sizes: None,
            sum: Some(Md5::new()),
            summed: [0; 16],
            loud: 0,
        })
    }

    /// How many moments are in each frame but the last one.
    pub const PACKET: u32 = EACH as u32;

    /// Takes these samples, from -1 to 1, and gives the frames that are ready.
    pub fn add(&mut self, samples: &[[f32; 2]]) -> Vec<Vec<u8>> {
        // The very numbers that a WAV file has.
        let mut bytes = Vec::new();
        self.loud += write_samples(samples.as_flattened(), self.depth, &mut bytes);
        if let Some(sum) = &mut self.sum {
            sum.update(&bytes);
        }
        let size = self.bits as usize / 8;
        for (n, is) in bytes.chunks_exact(size).enumerate() {
            let mut long = [0; 4];
            long[4 - size..].copy_from_slice(is);
            let is = i32::from_le_bytes(long) >> (32 - self.bits);
            self.waiting[n % 2].push(is.into());
        }
        let mut all = Vec::new();
        let waiting = std::mem::take(&mut self.waiting);
        let [left, right] = [0, 1].map(|side| waiting[side].as_chunks::<EACH>());
        for (left, right) in left.0.iter().zip(right.0) {
            all.push(self.frame(left, right));
        }
        self.waiting = [left.1.to_vec(), right.1.to_vec()];
        all
    }

    /// Gives what is left, if anything is.
    pub fn finish(&mut self) -> Vec<Vec<u8>> {
        if let Some(sum) = self.sum.take() {
            self.summed = sum.finalize().into();
        }
        let [left, right] = std::mem::take(&mut self.waiting);
        let is_left = !left.is_empty();
        let last = is_left.then(|| self.frame(&left, &right));
        last.into_iter().collect()
    }

    /// What a player has to know before the first frame (STREAMINFO). How large the frames are and
    /// the sum of all samples are only in it at the end.
    #[must_use]
    pub fn info(&self) -> [u8; INFO] {
        let mut to = ToBits::default();
        to.put(EACH as u32, 16);
        to.put(EACH as u32, 16);
        for size in self.sizes.unwrap_or_default() {
            to.put(size, 24);
        }
        to.put(self.rate, 20);
        to.put(1, 3);
        to.put(self.bits - 1, 5);
        // 0 when there are more than it can say.
        let total = if self.total >> 36 == 0 { self.total } else { 0 };
        to.put((total >> 32) as u32, 4);
        to.put(total as u32, 32);
        let mut info = [0; INFO];
        info[..18].copy_from_slice(&to.finish());
        info[18..].copy_from_slice(&self.summed);
        info
    }

    /// What stands at the beginning of a file. It is as long before the first frame as after the
    /// last one, when it says more, see [`info`](Self::info).
    #[must_use]
    pub fn head(&self) -> Vec<u8> {
        [b"fLaC", &[0x80, 0, 0, INFO as u8][..], &self.info()].concat()
    }

    fn frame(&mut self, left: &[i64], right: &[i64]) -> Vec<u8> {
        let count = left.len();
        let both = || left.iter().zip(right);
        let less = both().map(|(a, b)| a - b).collect();
        let middle = both().map(|(a, b)| (a + b) >> 1).collect();
        let less = Line::new(less, self.bits + 1);
        let [left, right, middle] =
            [left.to_vec(), right.to_vec(), middle].map(|line| Line::new(line, self.bits));
        let pairs = [
            (1, [&left, &right]),
            (8, [&left, &less]),
            (9, [&less, &right]),
            (10, [&middle, &less]),
        ];
        let size = |(_, [a, b]): &(u32, [&Line; 2])| a.size + b.size;
        let least = pairs.iter().min_by_key(|pair| size(pair));
        let (sides, lines) = least.unwrap_or(&pairs[0]);

        let rates = [
            88_200, 176_400, 192_000, 8000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 96_000,
        ];
        // What has no number of its own is only said at the beginning of the file.
        let rate = rates.iter().position(|rate| *rate == self.rate);
        let rate = rate.map_or(0, |at| at as u32 + 1);
        let mut to = ToBits::default();
        to.put(0xfff8, 16);
        let is_whole = count == EACH;
        to.put(if is_whole { 12 } else { 7 }, 4);
        to.put(rate, 4);
        to.put(*sides, 4);
        to.put(if self.bits == 16 { 4 } else { 6 }, 3);
        to.put(0, 1);
        put_number(&mut to, self.number);
        if !is_whole {
            to.put(count as u32 - 1, 16);
        }
        to.put(short_check(&to.bytes).into(), 8);
        for line in lines {
            line.write(&mut to);
        }
        let mut frame = to.finish();
        let sum = check(&frame);
        frame.extend(sum.to_be_bytes());
        self.number += 1;
        let is = frame.len() as u32;
        let [least, most] = self.sizes.unwrap_or([is; 2]);
        self.sizes = Some([least.min(is), most.max(is)]);
        frame
    }
}

/// Written like a letter of UTF-8, but it can be longer.
fn put_number(to: &mut ToBits, number: u64) {
    if number < 0x80 {
        return to.put(number as u32, 8);
    }
    // With one byte more there are five bits more.
    let more = (1..6).find(|more| number >> (5 * more + 6) == 0);
    let more = more.unwrap_or(6);
    let ones = 0xff00_u32 >> (more + 1) & 0xff;
    to.put(ones | (number >> (6 * more)) as u32, 8);
    for at in (0..more).rev() {
        to.put(0x80 | (number >> (6 * at)) as u32 & 0x3f, 8);
    }
}

impl Line {
    fn new(mut samples: Vec<i64>, bits: u32) -> Self {
        let first = samples.first().copied().unwrap_or_default();
        if samples.iter().all(|x| *x == first) {
            let size = u64::from(8 + bits);
            return Self {
                kind: Kind::Same,
                less: 0,
                bits,
                samples,
                size,
            };
        }
        let less = samples.iter().fold(0, |all, x| all | x).trailing_zeros();
        samples.iter_mut().for_each(|x| *x >>= less);
        let bits = bits - less;
        let head = u64::from(8 + less);
        let mut best = (Kind::Plain, u64::from(bits) * samples.len() as u64);
        for expected in [usual(&samples), own(&samples, bits)] {
            let Some((before, own, rest)) = expected else {
                continue;
            };
            let rice = Rice::new(&rest, samples.len(), before);
            let weights = own.as_ref().map_or(0, |_| 9 + before as u64 * 14);
            let size = before as u64 * u64::from(bits) + weights + rice.size;
            if size < best.1 {
                let kind = Kind::Expected {
                    before,
                    own,
                    rest,
                    rice,
                };
                best = (kind, size);
            }
        }
        Self {
            kind: best.0,
            less,
            bits,
            samples,
            size: head + best.1,
        }
    }

    fn write(&self, to: &mut ToBits) {
        let kind = match &self.kind {
            Kind::Same => 0,
            Kind::Plain => 1,
            Kind::Expected { before, own, .. } => match own {
                None => 8 + *before as u32,
                Some(_) => 31 + *before as u32,
            },
        };
        to.put(kind, 7);
        to.put(u32::from(self.less > 0), 1);
        if self.less > 0 {
            to.put(1, self.less);
        }
        let plain = match &self.kind {
            Kind::Same => 1,
            Kind::Plain => self.samples.len(),
            Kind::Expected { before, .. } => *before,
        };
        for x in &self.samples[..plain] {
            put_signed(to, *x, self.bits);
        }
        let Kind::Expected {
            before,
            own,
            rest,
            rice,
        } = &self.kind
        else {
            return;
        };
        if let Some((weights, shift)) = own {
            to.put(PRECISION - 1, 4);
            to.put(*shift, 5);
            for weight in weights {
                put_signed(to, *weight, PRECISION);
            }
        }
        rice.write(to, rest, self.samples.len(), *before);
    }
}

fn put_signed(to: &mut ToBits, x: i64, bits: u32) {
    to.put((x & ((1 << bits) - 1)) as u32, bits);
}

/// How many samples before each one say what it will be, their weights and how far the sum of them
/// is moved unless they are the usual ones, and by how much that is wrong.
type Expected = Option<(usize, Option<(Vec<i64>, u32)>, Vec<u32>)>;

/// Small numbers for those near 0. `None` when it is too far from it for a file.
fn folded(x: i64) -> Option<u32> {
    let x = i32::try_from(x).ok().filter(|x| *x != i32::MIN)?;
    Some((x << 1 ^ x >> 31).cast_unsigned())
}

/// With the weights that everybody knows: the difference to the one before, the difference of
/// these, and so on.
fn usual(samples: &[i64]) -> Expected {
    let mut line = samples.to_vec();
    let mut best = (u64::MAX, 0, Vec::new());
    for before in 0..=4.min(samples.len() - 1) {
        if before > 0 {
            for at in (before..line.len()).rev() {
                line[at] -= line[at - 1];
            }
        }
        // The same samples for all of them.
        let sum = line.iter().skip(4).map(|x| x.unsigned_abs()).sum();
        if sum < best.0 {
            best = (sum, before, line[before..].to_vec());
        }
    }
    let (_, before, rest) = best;
    let rest: Option<_> = rest.into_iter().map(folded).collect();
    Some((before, None, rest?))
}

/// With the weights that fit these samples best (Levinson and Durbin).
fn own(samples: &[i64], bits: u32) -> Expected {
    let count = samples.len();
    if count <= 2 * MOST_BEFORE {
        return None;
    }
    // Louder in the middle, or the ends would count for more than they are.
    let half = (count - 1) as f64 / 2.0;
    let line = samples.iter().enumerate().map(|(at, x)| {
        let off = (at as f64 - half) / (half + 1.0);
        *x as f64 * (1.0 - off * off)
    });
    // With silence in front of it, so that each sample has as many before it.
    let line: Vec<f64> = [0.0; MOST_BEFORE].into_iter().chain(line).collect();
    let mut alike = [0.0; MOST_BEFORE + 1];
    for some in line.array_windows::<{ MOST_BEFORE + 1 }>() {
        let last = some[MOST_BEFORE];
        for (sum, x) in alike.iter_mut().zip(some) {
            *sum += last * x;
        }
    }
    alike.reverse();
    let mut wrong = alike[0];
    let mut weights = [0.0; MOST_BEFORE];
    let mut best = (f64::INFINITY, 0, weights);
    for at in 0..MOST_BEFORE {
        if wrong <= 0.0 {
            break;
        }
        let known: f64 = (0..at).map(|i| weights[i] * alike[at - i]).sum();
        let new = (alike[at + 1] - known) / wrong;
        let last = weights;
        for i in 0..at {
            weights[i] = last[i] - new * last[at - 1 - i];
        }
        weights[at] = new;
        wrong *= 1.0 - new * new;
        // About how many bits all of it takes with so many.
        let each = kino_math::log2((wrong / count as f64).max(1e-9)) / 2.0;
        let before = at + 1;
        let size =
            each.max(0.0) * (count - before) as f64 + (before * (bits + PRECISION) as usize) as f64;
        if size < best.0 {
            best = (size, before, weights);
        }
    }
    let (_, before, weights) = best;
    let weights = weights.get(..before).filter(|_| before > 0)?;
    let most = weights.iter().fold(0.0, |most: f64, x| most.max(x.abs()));
    let limit = f64::from((1 << (PRECISION - 1)) - 1);
    let shift = (0..16).rev().find(|by| most * f64::from(1 << by) < limit)?;
    // What is lost of one weight goes on to the next one.
    let mut lost = 0.0;
    let weights = weights.iter().map(|weight| {
        lost += weight * f64::from(1 << shift);
        let is = lost.round().clamp(-limit, limit);
        lost -= is;
        is as i64
    });
    let weights: Vec<i64> = weights.collect();
    let backwards: Vec<i64> = weights.iter().rev().copied().collect();
    let rest = samples.windows(before + 1).map(|some| {
        let sum: i64 = some.iter().zip(&backwards).map(|(x, w)| x * w).sum();
        folded(some[before] - (sum >> shift))
    });
    let rest: Option<_> = rest.collect();
    Some((before, Some((weights, shift)), rest?))
}

impl Rice {
    /// Finds the lengths with which these numbers take the fewest bits.
    fn new(rest: &[u32], count: usize, before: usize) -> Self {
        let fits = |halves: &u32| {
            let each = count >> halves;
            each << halves == count && each >= before.max(1)
        };
        let most = (0..=MOST_HALVES).rev().find(fits).unwrap_or(0);
        // The best length is near to that of the usual number in a part, or shorter when only few
        // are large. The others are not tried.
        let lines = (0..1 << most).map(|part| &rest[place(part, most, count, before)]);
        let lines: Vec<&[u32]> = lines.collect();
        let usual = |line: &&[u32]| {
            let sum: u64 = line.iter().map(|x| u64::from(*x)).sum();
            (sum / line.len().max(1) as u64 + 1).ilog2() as usize
        };
        let least = lines.iter().map(usual).min().unwrap_or(0).saturating_sub(3);
        let longest = lines.iter().map(usual).max().unwrap_or(0) + 1;
        // How many bits each part takes with every length.
        let parts = lines.iter().map(|line| {
            let mut sizes = [NOT_TRIED; LENGTHS];
            let tried = sizes.iter_mut().enumerate().take(longest + 1);
            for (length, size) in tried.skip(least) {
                let high: u64 = line.iter().map(|x| u64::from(x >> length)).sum();
                *size = high + (line.len() * (length + 1)) as u64;
            }
            sizes
        });
        let mut parts: Vec<[u64; LENGTHS]> = parts.collect();
        let mut best: Option<Self> = None;
        for halves in (0..=most).rev() {
            for (wide, lengths) in [(4, 15), (5, LENGTHS)] {
                let each = parts.iter().map(|sizes| {
                    let sizes = sizes[..lengths].iter().zip(0..);
                    let (size, length) = sizes.min().unwrap_or((&0, 0));
                    (*size + u64::from(wide), length)
                });
                let (sizes, lengths): (Vec<u64>, _) = each.unzip();
                let size = 6 + sizes.iter().sum::<u64>();
                if best.as_ref().is_none_or(|best| size < best.size) {
                    best = Some(Self {
                        size,
                        halves,
                        wide,
                        lengths,
                    });
                }
            }
            // Two parts become one.
            let pairs = parts.as_chunks::<2>().0.iter();
            let pairs = pairs.map(|[a, b]| std::array::from_fn(|i| a[i] + b[i]));
            parts = pairs.collect();
        }
        best.unwrap_or(Self {
            size: 0,
            halves: 0,
            wide: 4,
            lengths: vec![0],
        })
    }

    fn write(&self, to: &mut ToBits, rest: &[u32], count: usize, before: usize) {
        to.put(self.wide - 4, 2);
        to.put(self.halves, 4);
        for (part, length) in self.lengths.iter().enumerate() {
            to.put(*length, self.wide);
            for x in &rest[place(part, self.halves, count, before)] {
                let mut zeros = x >> length;
                while zeros >= 32 {
                    to.put(0, 32);
                    zeros -= 32;
                }
                to.put(1, zeros + 1);
                to.put(x & ((1 << length) - 1), *length);
            }
        }
    }
}

/// Which numbers are in a part. The first samples have none, so there are fewer in the first one.
fn place(part: usize, halves: u32, count: usize, before: usize) -> std::ops::Range<usize> {
    let each = count >> halves;
    (part * each).saturating_sub(before)..(part + 1) * each - before
}
