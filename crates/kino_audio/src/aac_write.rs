//! Writes AAC with low complexity (ISO/IEC 14496-3), for films: two channels, as many bits as they
//! need so that nobody hears what is lost, and the same bytes on every system.
//!
//! What can be lost follows from what is heard: something loud covers what is quiet beside it and
//! right after it. How far that goes is known since 3GPP TS 26.403 wrote it down for everybody.

use std::ops::Range;

use kino_math::{log2, pow, sqrt};

use crate::aac::{Info, SILENT};
use crate::codes::{Codes, LOUDER, RATES, SPECTRUM, long_bands, short_bands};
use crate::waves::{EACH, SHORT, Waves, Windows};

/// So many samples of each channel are in a packet.
pub const PACKET: usize = EACH;

/// How much of a packet is heard only with the next one, and how much of what follows it has to be
/// known: it ends in another way before something that begins suddenly.
const WHOLE: usize = 2 * EACH;
const SEEN: usize = WHOLE + BEGINS;
/// Where the first of the short windows is alone. What begins suddenly after this is theirs.
const BEGINS: usize = (EACH + SHORT) / 2;

/// The most bits that a packet can have.
const MOST: usize = 6144 * 2;

/// How much quieter than a sound the noise has to be that it covers, in decibels: where it is like
/// noise itself, where it is a clear tone at the lowest band, for each Bark above that, and the most
/// there is.
const NOISY: f64 = 13.0;
const CLEAR: f64 = 23.0;
const CLEARER: f64 = 1.0;
const CLEAREST: f64 = 36.0;
/// The same in short windows. What is lost there is heard before whatever begins.
const SUDDEN: f64 = 31.0;
/// How flat a spectrum is that is like noise, in decibels, and how much less flat a tone makes it.
const FLAT: f64 = -7.0;
const LESS_FLAT: f64 = 16.0;
/// So many Bark on each side are looked at for that.
const NEAR: f64 = 1.5;
/// How much less something covers what is higher, and what is lower, for each Bark: 15 and 30 dB.
const HIGHER: f64 = 0.031_622_776_6;
const LOWER: f64 = 0.001;

/// How much of a sound or a film stays in a file. The more that is, the larger is the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    /// To send it, or to show it while it is made.
    Small,
    /// Nobody hears or sees what is lost.
    #[default]
    Normal,
    /// For whoever goes on working with the file, so that something else can be lost after that.
    Large,
}

impl Quality {
    /// The one with this name: `small`, `normal` or `large`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "small" => Some(Self::Small),
            "normal" => Some(Self::Normal),
            "large" => Some(Self::Large),
            _ => None,
        }
    }

    /// So many times as much noise as nobody hears.
    fn noise(self) -> f64 {
        match self {
            Self::Small => 4.0,
            Self::Normal => 1.0,
            Self::Large => 0.25,
        }
    }
}

type Two<T> = [T; 2];

/// A code: its bits, and how many these are.
type Code = (u32, u8);

/// Writes the packets of a sound, one after another.
pub struct AacWriter {
    rate: usize,
    quality: Quality,
    waves: Waves,
    louder: Vec<Code>,
    books: Vec<Vec<Code>>,
    /// The first numbers to the power of 4/3.
    powers: Vec<f64>,
    /// What is known of long windows and of short ones.
    ears: Two<Vec<Ear>>,
    /// What was not written yet. It begins with the first half of the next packet.
    sound: Two<Vec<f64>>,
    begins: Two<Begins>,
    /// What [`Begins`] finds in the next packet, once that is known.
    here: Option<Two<bool>>,
    before: Windows,
    /// The noise that nobody would have heard in the packet before.
    allowed: Two<Vec<f64>>,
    given: u64,
    made: u64,
}

/// What somebody hears in a band.
struct Ear {
    /// How much noise nobody hears in it when all is silent.
    quiet: f64,
    /// How much of what the band below and the one above cover is covered here too.
    from: Two<f64>,
    /// The numbers around it, and how much quieter than a clear tone in it the noise has to be.
    near: Range<usize>,
    clear: f64,
}

/// Finds what begins suddenly.
#[derive(Default)]
struct Begins {
    last: Two<f64>,
    usual: f64,
}

/// One channel of a packet.
struct Line {
    spectrum: Vec<f64>,
    energy: Vec<f64>,
    allowed: Vec<f64>,
}

/// The same in whole numbers.
struct Numbers {
    levels: Vec<i32>,
    kinds: Vec<u8>,
    all: Vec<i32>,
    /// The band after the last one that is not silent.
    many: usize,
}

/// Puts bits together, the highest one of each byte first.
#[derive(Default)]
struct ToBits {
    bytes: Vec<u8>,
    held: u64,
    count: u32,
}

impl ToBits {
    fn put(&mut self, is: u32, bits: u32) {
        self.held = self.held << bits | u64::from(is);
        self.count += bits;
        while self.count >= 8 {
            self.count -= 8;
            self.bytes.push((self.held >> self.count) as u8);
        }
    }

    fn code(&mut self, (is, bits): Code) {
        self.put(is, u32::from(bits));
    }

    fn finish(mut self) -> Vec<u8> {
        self.put(0, (8 - self.count % 8) % 8);
        self.bytes
    }
}

/// What a player has to know before the first packet (AudioSpecificConfig). `None` when nobody
/// has so many samples in a second.
#[must_use]
pub fn aac_description(rate: u32) -> Option<[u8; 2]> {
    let rate = RATES.iter().position(|is| *is == rate)?;
    // It has low complexity, this rate and two channels.
    Some(((2 << 11 | rate << 7 | 2 << 3) as u16).to_be_bytes())
}

fn codes_of(codes: &Codes) -> Vec<Code> {
    let mut all = vec![(0, 0); codes.order.len()];
    let mut order = codes.order.iter();
    let mut first = 0;
    for (bits, many) in (1..).zip(codes.many) {
        for (after, is) in (0..).zip(order.by_ref().take(usize::from(*many))) {
            all[usize::from(*is)] = (first + after, bits);
        }
        first = (first + u32::from(*many)) << 1;
    }
    all
}

/// How much is heard at so many hertz at least, in decibels. Above 15 kHz it would say that nobody
/// hears anything, and some do.
fn quietest(hertz: f64) -> f64 {
    let k = (hertz / 1000.0).max(0.02);
    let near = (k - 3.3) * (k - 3.3);
    let is = 3.64 * pow(k, -0.8) - 6.5 * pow(2.0, -0.6 * near * std::f64::consts::LOG2_E)
        + 0.001 * k * k * k * k;
    is.min(35.0)
}

/// So many hertz as the ear counts them, as Traunmüller wrote it down.
fn bark(hertz: f64) -> f64 {
    26.81 * hertz / (1960.0 + hertz) - 0.53
}

/// What somebody hears in windows with `half` numbers.
fn ears(bands: &[u16], half: usize, rate: u32) -> Vec<Ear> {
    let each = f64::from(rate) / 2.0 / half as f64;
    let middle = |i: usize| f64::midpoint(f64::from(bands[i]), f64::from(bands[i + 1])) * each;
    let last = bands.len() - 2;
    let less = |by: f64, a: usize, b: usize| pow(by, bark(middle(b)) - bark(middle(a)));
    let line = |bark: f64| {
        let hertz = 1960.0 * (bark + 0.53) / (26.28 - bark).max(1.0);
        ((hertz / each) as usize).min(half)
    };
    let ears = (0..=last).map(|i| {
        // The loudest there is counts as 100 dB. What a sine has in a window is spread over it.
        let power = 0.5 * 32768.0 * 32768.0 * pow(10.0, (quietest(middle(i)) - 100.0) / 10.0);
        Ear {
            quiet: 2.0 * (half * half) as f64 * power,
            from: [
                if i == 0 { 0.0 } else { less(HIGHER, i - 1, i) },
                if i == last {
                    0.0
                } else {
                    less(LOWER, i, i + 1)
                },
            ],
            near: line(bark(middle(i)) - NEAR)..line(bark(middle(i)) + NEAR).max(1),
            clear: (CLEAR + CLEARER * bark(middle(i))).min(CLEAREST),
        }
    });
    ears.collect()
}

impl Ear {
    /// How much quieter than what is in this band the noise has to be.
    fn less(&self, sums: &[Two<f64>]) -> f64 {
        let Range { start, end } = self.near;
        let many = (end - start) as f64;
        let [energy, logs] = [0, 1].map(|i: usize| (sums[end][i] - sums[start][i]) / many);
        let flat = (logs - log2(energy.max(1.0))) * 3.0103;
        let clear = ((FLAT - flat) / LESS_FLAT).clamp(0.0, 1.0);
        NOISY + (self.clear - NOISY) * clear
    }
}

/// For each number of a spectrum the energy of all before it, and how large that is.
fn sums(spectrum: &[f64]) -> Vec<Two<f64>> {
    let mut sum = [0.0; 2];
    let mut all = vec![sum];
    for x in spectrum {
        let energy = x * x + 1.0;
        sum = [sum[0] + energy, sum[1] + log2(energy)];
        all.push(sum);
    }
    all
}

impl Begins {
    /// Whether something begins suddenly in one of these blocks, and whether nearly all that was
    /// there at first is gone in the last one.
    fn find(&mut self, sound: &[f64]) -> Two<bool> {
        let (mut begins, mut first, mut last) = (false, None, 0.0);
        for block in sound.as_chunks::<SHORT>().0 {
            let mut energy = 0.0;
            for x in block {
                // What is deep takes its time.
                let high = 0.7548 * (x - self.last[0]) + 0.5095 * self.last[1];
                self.last = [*x, high];
                energy += high * high;
            }
            begins |= energy > 1e6 && energy > 10.0 * self.usual;
            self.usual = 0.7 * self.usual + 0.3 * energy;
            first.get_or_insert(energy);
            last = energy;
        }
        let first = first.unwrap_or(0.0);
        [begins, first > 1e6 && first > 100.0 * last]
    }
}

impl AacWriter {
    /// Begins a sound with so many samples in a second, or `None` when there is none like that.
    #[must_use]
    pub fn new(rate: u32, quality: Quality) -> Option<Self> {
        let place = RATES.iter().position(|is| *is == rate)?;
        Some(Self {
            rate: place,
            quality,
            waves: Waves::new(),
            louder: codes_of(&LOUDER),
            books: SPECTRUM.iter().map(codes_of).collect(),
            powers: (0..256).map(|x| pow(f64::from(x), 4.0 / 3.0)).collect(),
            ears: [
                ears(long_bands(place), EACH, rate),
                ears(short_bands(place), SHORT, rate),
            ],
            sound: [vec![0.0; EACH], vec![0.0; EACH]],
            begins: Default::default(),
            here: None,
            before: Windows::Long,
            allowed: [Vec::new(), Vec::new()],
            given: 0,
            made: 0,
        })
    }

    /// Takes these samples, from -1 to 1, and gives the packets that are ready.
    pub fn add(&mut self, samples: &[Two<f32>]) -> Vec<Vec<u8>> {
        self.given += samples.len() as u64;
        self.put(samples)
    }

    /// Gives the last packets. The first one of all is only there for the second, so there is one
    /// more than the samples would need.
    pub fn finish(mut self) -> Vec<Vec<u8>> {
        let mut all = Vec::new();
        let many = self.given.div_ceil(EACH as u64) + 1;
        while self.made < many {
            let more = self.put(&[[0.0; 2]; EACH]);
            all.extend(more);
        }
        all.truncate(all.len() - (self.made - many) as usize);
        all
    }

    fn put(&mut self, samples: &[Two<f32>]) -> Vec<Vec<u8>> {
        for (side, sound) in self.sound.iter_mut().enumerate() {
            sound.extend(samples.iter().map(|both| f64::from(both[side]) * 32768.0));
        }
        let mut all = Vec::new();
        loop {
            let there = self.sound[0].len();
            if self.here.is_none() && there >= BEGINS + EACH {
                self.here = Some(self.find(BEGINS));
            }
            if there < SEEN {
                return all;
            }
            let next = self.find(BEGINS + EACH);
            let here = self.here.replace(next).unwrap_or_default();
            // What is still there of something short would be heard after it in a long one.
            let is_here = here[0] || self.before == Windows::Eight && here[1];
            // None ends and begins like a short one, so there are some more of these.
            let windows = match (self.before, is_here, next[0]) {
                (_, true, _) | (Windows::Eight, _, true) => Windows::Eight,
                (_, _, true) => Windows::Start,
                (Windows::Eight, ..) => Windows::Stop,
                _ => Windows::Long,
            };
            all.push(self.packet(windows));
            self.before = windows;
            self.made += 1;
            for sound in &mut self.sound {
                sound.drain(..EACH);
            }
        }
    }

    fn find(&mut self, from: usize) -> Two<bool> {
        let both = self.begins.iter_mut().zip(&self.sound);
        both.fold([false; 2], |is, (begins, sound)| {
            let more = begins.find(&sound[from..from + EACH]);
            [is[0] | more[0], is[1] | more[1]]
        })
    }

    fn packet(&mut self, windows: Windows) -> Vec<u8> {
        let spectra =
            [0, 1].map(|side: usize| self.waves.spectrum(windows, &self.sound[side][..WHOLE]));
        let is_eight = windows == Windows::Eight;
        let bands = match is_eight {
            true => short_bands(self.rate),
            false => long_bands(self.rate),
        };
        let mut info = Info {
            windows,
            is_round: false,
            many: bands.len() - 1,
            bands,
            groups: if is_eight {
                groups(&spectra)
            } else {
                std::iter::once(0..1).collect()
            },
        };
        let mut side = 0;
        let mut lines = spectra.map(|spectrum| {
            let line = self.line(&info, spectrum, side);
            side += 1;
            line
        });
        let middle = middle(&info, &mut lines);
        loop {
            let numbers = [0, 1].map(|side: usize| self.numbers(&info, &lines[side]));
            let all = info.many;
            info.many = numbers[0].many.max(numbers[1].many);
            let numbers = numbers.map(|is| is.only(all, info.many));
            let bytes = self.write(&info, &middle, all, &numbers);
            if bytes.len() * 8 <= MOST {
                return bytes;
            }
            info.many = all;
            for line in &mut lines {
                line.allowed.iter_mut().for_each(|is| *is *= 1.5);
            }
        }
    }

    /// Finds out how much noise nobody hears in each band.
    fn line(&mut self, info: &Info, spectrum: Vec<f64>, side: usize) -> Line {
        let is_eight = info.windows == Windows::Eight;
        let ears = &self.ears[usize::from(is_eight)];
        let (mut energy, mut allowed) = (Vec::new(), Vec::new());
        let covers: Vec<f64> = if is_eight {
            vec![pow(10.0, SUDDEN / -10.0); ears.len()]
        } else {
            let sums = sums(&spectrum);
            let less = ears.iter().map(|ear| ear.less(&sums));
            less.map(|less| pow(10.0, less / -10.0)).collect()
        };
        for windows in &info.groups {
            let first = energy.len();
            for (band, ear) in ears.iter().enumerate() {
                let is = sum_of(&spectrum, info, windows, band, |x| x * x);
                let mut covers = is * covers[band];
                if band > 0 {
                    covers = covers.max(allowed[first + band - 1] * ear.from[0]);
                }
                energy.push(is);
                allowed.push(covers);
            }
            for (band, ear) in ears.iter().enumerate().rev() {
                let at = first + band;
                if let Some(above) = allowed[first..].get(band + 1) {
                    allowed[at] = f64::max(allowed[at], above * ear.from[1]);
                }
            }
            for (is, ear) in allowed[first..].iter_mut().zip(ears) {
                *is = is.max(ear.quiet * windows.len() as f64);
            }
        }
        // What was covered a moment ago is not much louder now: otherwise it would be heard before
        // whatever covers it.
        let now = if is_eight {
            Vec::new()
        } else {
            allowed.clone()
        };
        let before = std::mem::replace(&mut self.allowed[side], now);
        let before = if is_eight { Vec::new() } else { before };
        for ((is, before), ear) in allowed.iter_mut().zip(before).zip(ears) {
            *is = is.min(before * 2.0).max(ear.quiet);
        }
        let noise = self.quality.noise();
        allowed.iter_mut().for_each(|is| *is *= noise);
        Line {
            spectrum,
            energy,
            allowed,
        }
    }

    /// Makes whole numbers of a line, with no more noise than is allowed.
    fn numbers(&self, info: &Info, line: &Line) -> Numbers {
        let mut levels = vec![None; line.energy.len()];
        for (which, level) in levels.iter_mut().enumerate() {
            if line.energy[which] > line.allowed[which] {
                *level = Some(self.level(info, line, which));
            }
        }
        // They can only say how much louder one is than the one before it up to a point.
        for is_back in [false, true] {
            let mut last = i32::MAX - 60;
            let mut limit = |level: &mut i32| {
                *level = (*level).min(last + 60);
                last = *level;
            };
            let there = levels.iter_mut().flatten();
            if is_back {
                there.rev().for_each(&mut limit);
            } else {
                there.for_each(&mut limit);
            }
        }
        let (mut all, mut many) = (vec![0; EACH], 0);
        for (which, level) in levels.iter().enumerate() {
            let Some(level) = level else { continue };
            let by = finer(*level);
            for places in info.places(&info.groups[which / info.many], which % info.many) {
                let from = &line.spectrum[places.clone()];
                for (to, x) in all[places].iter_mut().zip(from) {
                    let is = whole(*x, by) as i32;
                    *to = if *x < 0.0 { -is } else { is };
                    if is > 0 {
                        many = many.max(which % info.many + 1);
                    }
                }
            }
        }
        let kinds = self.kinds(info, &all);
        // One that is silent among others does not say anything new.
        let mut last = levels.iter().flatten().next().copied().unwrap_or(0);
        let levels = levels.into_iter().map(|level| {
            last = level.unwrap_or(last);
            last
        });
        Numbers {
            levels: levels.collect(),
            kinds,
            all,
            many,
        }
    }

    /// How coarse the numbers of a band can be.
    fn level(&self, info: &Info, line: &Line, which: usize) -> i32 {
        let (windows, band) = (&info.groups[which / info.many], which % info.many);
        let allowed = line.allowed[which];
        let most = info
            .places(windows, band)
            .flat_map(|places| &line.spectrum[places]);
        let most = most.fold(0.0, |most: f64, x| most.max(x.abs()));
        // The noise is a twelfth of the square of a step, and steps are larger where it is louder.
        let roots = sum_of(&line.spectrum, info, windows, band, |x| sqrt(x.abs()));
        let guess = 100.0 + 8.0 / 3.0 * log2(6.75 * allowed / roots);
        let least = 100.0 + 16.0 / 3.0 * log2(sqrt(most * sqrt(most)) / 8190.0);
        let least = (least.ceil() as i32).clamp(0, 255);
        let noise = |level: i32| {
            let (by, loud) = (finer(level), pow(2.0, f64::from(level - 100) / 4.0));
            sum_of(&line.spectrum, info, windows, band, |x| {
                let far = x.abs() - self.power(whole(x, by)) * loud;
                far * far
            })
        };
        let mut level = (guess as i32).clamp(least, 255);
        if noise(level) <= allowed {
            while level < 255 && noise(level + 1) <= allowed {
                level += 1;
            }
        } else {
            while level > least && noise(level) > allowed {
                level -= 1;
            }
        }
        level
    }

    fn power(&self, x: u32) -> f64 {
        let known = self.powers.get(x as usize).copied();
        known.unwrap_or_else(|| pow(f64::from(x), 4.0 / 3.0))
    }

    /// Chooses the codes for each band. Bands beside each other with the same ones say so once.
    fn kinds(&self, info: &Info, all: &[i32]) -> Vec<u8> {
        const KINDS: usize = 12;
        let new = if info.windows == Windows::Eight { 7 } else { 9 };
        let mut kinds = Vec::new();
        for windows in &info.groups {
            let mut sums = [0_usize; KINDS];
            let mut ways: Vec<[u8; KINDS]> = Vec::new();
            for band in 0..info.many {
                let (best, least) = (0..)
                    .zip(sums)
                    .min_by_key(|(_, sum)| *sum)
                    .unwrap_or((0, 0));
                let bits = self.bits(info, windows, band, all);
                let mut way = [0; KINDS];
                for (kind, sum) in sums.iter_mut().enumerate() {
                    let stays = band > 0 && *sum <= least + new;
                    way[kind] = if stays { kind as u8 } else { best };
                    let before = if stays { *sum } else { least + new };
                    *sum = before.saturating_add(bits[kind]).min(1 << 28);
                }
                ways.push(way);
            }
            let mut kind = (0..)
                .zip(sums)
                .min_by_key(|(_, sum)| *sum)
                .map_or(0, |(kind, _)| kind);
            let back = ways.iter().rev().map(|way| {
                let is = kind;
                kind = way[usize::from(kind)];
                is
            });
            let mut back: Vec<u8> = back.collect();
            back.reverse();
            kinds.extend(back);
        }
        kinds
    }

    /// How many bits a band needs with each kind of codes.
    fn bits(&self, info: &Info, windows: &Range<usize>, band: usize, all: &[i32]) -> [usize; 12] {
        let mut bits = [1 << 24; 12];
        let some = info.places(windows, band).flat_map(|places| &all[places]);
        let most = some.fold(0, |most, x| most.max(x.unsigned_abs()));
        let first = match most {
            0 => 0,
            1 => 1,
            2 => 3,
            3..=4 => 5,
            5..=7 => 7,
            8..=12 => 9,
            _ => 11,
        };
        for (kind, bits) in bits.iter_mut().enumerate().skip(first) {
            *bits = 0;
            if kind == 0 {
                continue;
            }
            // It is one bit that says that a silent one is as loud as the one before it.
            *bits = usize::from(most == 0);
            let (each, _) = sort(kind);
            for places in info.places(windows, band) {
                for some in all[places].chunks_exact(each) {
                    *bits += usize::from(self.books[kind - 1][place(kind, some)].1);
                    if !is_both(kind) {
                        *bits += some.iter().filter(|x| **x != 0).count();
                    }
                    if kind == 11 {
                        let large = some.iter().filter(|x| x.unsigned_abs() > 15);
                        let long = large.map(|x| 2 * x.unsigned_abs().ilog2() as usize - 3);
                        *bits += long.sum::<usize>();
                    }
                }
            }
        }
        bits
    }

    /// `all` is how many bands the lines have. Only the first ones are written.
    fn write(&self, info: &Info, middle: &[bool], all: usize, numbers: &Two<Numbers>) -> Vec<u8> {
        let to = &mut ToBits::default();
        // Two channels that have the same windows.
        to.put(1 << 5 | 1, 8);
        to.put(info.windows as u32, 3);
        to.put(0, 1);
        if info.windows == Windows::Eight {
            to.put(info.many as u32, 4);
            for window in 1..8 {
                let is_first = info.groups.iter().any(|group| group.start == window);
                to.put(u32::from(!is_first), 1);
            }
        } else {
            to.put(info.many as u32, 6);
            to.put(0, 1);
        }
        let rows = middle.chunks(all).flat_map(|row| &row[..info.many]);
        let some = rows.clone().filter(|is| **is).count();
        let kind = match some {
            0 => 0,
            _ if some == rows.clone().count() => 2,
            _ => 1,
        };
        to.put(kind, 2);
        if kind == 1 {
            rows.for_each(|is| to.put(u32::from(*is), 1));
        }
        for numbers in numbers {
            self.write_line(to, info, numbers);
        }
        to.put(7, 3);
        std::mem::take(to).finish()
    }

    fn write_line(&self, to: &mut ToBits, info: &Info, numbers: &Numbers) {
        let Numbers {
            levels, kinds, all, ..
        } = numbers;
        let there = || {
            levels
                .iter()
                .zip(kinds)
                .filter(|(_, kind)| **kind != SILENT)
        };
        let mut last = there().next().map_or(100, |(level, _)| *level);
        to.put(last as u32, 8);
        let bits = if info.windows == Windows::Eight { 3 } else { 5 };
        let more = (1 << bits) - 1;
        for row in kinds.chunks(info.many.max(1)) {
            for same in row.chunk_by(|a, b| a == b) {
                to.put(u32::from(same[0]), 4);
                let mut left = same.len() as u32;
                while left >= more {
                    to.put(more, bits);
                    left -= more;
                }
                to.put(left, bits);
            }
        }
        for (level, _) in there() {
            to.code(self.louder[(level - last + 60) as usize]);
            last = *level;
        }
        // No pulses, no shapes over time, and nothing louder for a while.
        to.put(0, 3);
        for (which, kind) in kinds.iter().enumerate() {
            if *kind == SILENT {
                continue;
            }
            let windows = &info.groups[which / info.many];
            for places in info.places(windows, which % info.many) {
                self.write_some(to, usize::from(*kind), &all[places]);
            }
        }
    }

    fn write_some(&self, to: &mut ToBits, kind: usize, all: &[i32]) {
        for some in all.chunks_exact(sort(kind).0) {
            to.code(self.books[kind - 1][place(kind, some)]);
            if is_both(kind) {
                continue;
            }
            for x in some.iter().filter(|x| **x != 0) {
                to.put(u32::from(*x < 0), 1);
            }
            for x in some
                .iter()
                .map(|x| x.unsigned_abs())
                .filter(|x| kind == 11 && *x > 15)
            {
                let bits = x.ilog2();
                // One bit more for each that it has more than 4, and then the bits.
                to.put((1 << (bits - 3)) - 2, bits - 3);
                to.put(x - (1 << bits), bits);
            }
        }
    }
}

impl Numbers {
    /// Keeps only the first bands of each group.
    fn only(mut self, all: usize, many: usize) -> Self {
        let mut at = 0;
        self.kinds.retain(|_| {
            at += 1;
            (at - 1) % all < many
        });
        at = 0;
        self.levels.retain(|_| {
            at += 1;
            (at - 1) % all < many
        });
        self
    }
}

/// How many numbers a code has, and how many different ones each can be.
fn sort(kind: usize) -> (usize, i32) {
    match kind {
        1..=4 => (4, 3),
        5 | 6 => (2, 9),
        7 | 8 => (2, 8),
        9 | 10 => (2, 13),
        _ => (2, 17),
    }
}

/// Whether its numbers are on both sides of 0. The others say that with a bit more.
fn is_both(kind: usize) -> bool {
    matches!(kind, 1 | 2 | 5 | 6)
}

/// Which code of its kind says these numbers.
fn place(kind: usize, some: &[i32]) -> usize {
    let (_, base) = sort(kind);
    let one = |x: &i32| match is_both(kind) {
        true => x + base / 2,
        false => x.abs().min(16),
    };
    some.iter().fold(0, |is, x| is * base + one(x)) as usize
}

/// What a number to the power of 3/4 is multiplied by at this level.
fn finer(level: i32) -> f64 {
    pow(2.0, f64::from(100 - level) * 3.0 / 16.0)
}

/// The whole number that stands for this one.
fn whole(x: f64, by: f64) -> u32 {
    let x = x.abs();
    (sqrt(x * sqrt(x)) * by + 0.4054) as u32
}

fn sum_of(
    spectrum: &[f64],
    info: &Info,
    windows: &Range<usize>,
    band: usize,
    of: impl Fn(f64) -> f64,
) -> f64 {
    let some = info
        .places(windows, band)
        .flat_map(|places| &spectrum[places]);
    some.map(|x| of(*x)).sum()
}

/// Which of the short windows sound alike and can be written together.
fn groups(spectra: &Two<Vec<f64>>) -> Vec<Range<usize>> {
    let mut all: Vec<(Range<usize>, f64)> = Vec::new();
    for window in 0..8 {
        let both = spectra
            .iter()
            .flat_map(|side| &side[window * SHORT..][..SHORT]);
        let energy = 1.0 + both.map(|x| x * x).sum::<f64>();
        match all.last_mut() {
            Some((group, sum)) if energy * 4.0 > *sum && energy < *sum * 4.0 => {
                let many = group.len() as f64;
                group.end += 1;
                *sum = (*sum * many + energy) / (many + 1.0);
            }
            _ => all.push((window..window + 1, energy)),
        }
    }
    all.into_iter().map(|(group, _)| group).collect()
}

/// Writes the middle and the sides of a band in place of left and right where that takes less.
fn middle(info: &Info, lines: &mut Two<Line>) -> Vec<bool> {
    let [left, right] = lines;
    let mut all = Vec::new();
    for which in 0..left.energy.len() {
        let (windows, band) = (&info.groups[which / info.many], which % info.many);
        let mut energy = [0.0; 2];
        for places in info.places(windows, band) {
            for (a, b) in left.spectrum[places.clone()]
                .iter()
                .zip(&right.spectrum[places])
            {
                let both = [f64::midpoint(*a, *b), (a - b) / 2.0];
                energy = [0, 1].map(|i: usize| energy[i] + both[i] * both[i]);
            }
        }
        // Left and right get the noise of both.
        let allowed = left.allowed[which].min(right.allowed[which]) / 2.0;
        let bits = |energy: f64, allowed: f64| log2((energy / allowed).max(1.0));
        let now = bits(left.energy[which], left.allowed[which])
            + bits(right.energy[which], right.allowed[which]);
        let is_less = bits(energy[0], allowed) + bits(energy[1], allowed) < now;
        all.push(is_less);
        if !is_less {
            continue;
        }
        for places in info.places(windows, band) {
            let both = left.spectrum[places.clone()].iter_mut();
            for (a, b) in both.zip(&mut right.spectrum[places]) {
                (*a, *b) = (f64::midpoint(*a, *b), (*a - *b) / 2.0);
            }
        }
        [left.energy[which], right.energy[which]] = energy;
        [left.allowed[which], right.allowed[which]] = [allowed; 2];
    }
    all
}
