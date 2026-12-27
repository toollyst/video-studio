//! AAC with low complexity, as ISO/IEC 14496-3 says it: the numbers of each packet, and the sound
//! that they are.
//!
//! What is missing on purpose: everything of HE-AAC, which encoders use for very small files.

use std::f64::consts::FRAC_PI_2;
use std::ops::Range;

use kino_math::{pow, sin, sqrt};

use crate::bits::Bits;
use crate::codes::{LOUDER, RATES, SHAPED, SPECTRUM, long_bands, short_bands};
use crate::waves::{EACH, Rest, SHORT, Waves, Windows};

/// The kinds of bands that have no numbers of their own.
pub const SILENT: u8 = 0;
const NOISE: u8 = 13;
/// These sound like the left channel, the first one with everything the other way round.
const AGAINST: u8 = 14;
const ALIKE: u8 = 15;

/// Where each channel goes, for each number of them. The one in the middle comes first in a file.
const PLACES: [&[usize]; 9] = [
    &[],
    &[0],
    &[0, 1],
    &[2, 0, 1],
    &[2, 0, 1, 3],
    &[2, 0, 1, 3, 4],
    &[2, 0, 1, 4, 5, 3],
    &[],
    &[2, 6, 7, 0, 1, 4, 5, 3],
];

/// One bit for each loudspeaker that so many channels are for.
#[must_use]
pub fn speakers(channels: usize) -> u32 {
    match channels {
        4 => 0x107,
        8 => 0xff,
        // The usual ones.
        _ => 0,
    }
}

/// How many channels a file means that has this number for them.
#[must_use]
pub fn channels(number: u64) -> Option<usize> {
    match number {
        1..=6 => Some(number as usize),
        7 => Some(8),
        _ => None,
    }
}

/// Reads packets one after another.
pub struct Aac {
    /// The place of its rate among [`RATES`].
    rate: usize,
    rests: Vec<Rest>,
    waves: Waves,
    /// The first numbers to the power of 4/3.
    powers: Vec<f64>,
    /// Whether something is there that only HE-AAC has.
    pub is_high: bool,
}

/// The windows of a channel in one packet, and their bands.
#[derive(Clone)]
pub struct Info {
    pub windows: Windows,
    pub is_round: bool,
    /// How many bands are there.
    pub many: usize,
    /// Where they begin in each window.
    pub bands: &'static [u16],
    /// The first window of those that have the same bands, and the one after the last one.
    pub groups: Vec<Range<usize>>,
}

/// One channel in one packet.
struct Line {
    info: Info,
    /// What kind each band is of, and how loud it is, group after group.
    kinds: Vec<u8>,
    levels: Vec<i32>,
    /// How some bands of a window are shaped over time.
    shapes: Vec<Shape>,
    spectrum: Vec<f64>,
}

struct Shape {
    places: Range<usize>,
    /// From the highest one down.
    is_down: bool,
    by: Vec<f64>,
}

/// Which bands have the middle and the sides in place of left and right.
struct Middle(Vec<bool>);

impl Aac {
    /// Reads a file with so many samples in a second, or `None` when there is none like that.
    pub fn new(rate: u32, channels: usize) -> Option<Self> {
        PLACES.get(channels).filter(|places| !places.is_empty())?;
        Some(Self {
            rate: RATES.iter().position(|is| *is == rate)?,
            rests: vec![Rest::new(); channels],
            waves: Waves::new(),
            powers: (0..256).map(|x| pow(f64::from(x), 4.0 / 3.0)).collect(),
            is_high: false,
        })
    }

    /// Reads the packet with this number and writes all channels of a moment beside each other. One
    /// that is damaged is silent. Returns whether it is not.
    pub fn next(&mut self, bytes: &[u8], number: usize, to: &mut [f32]) -> bool {
        let lines = self.read(bytes, number);
        let is_whole = lines.is_some();
        let mut lines = lines.unwrap_or_default().into_iter();
        let places = PLACES[self.rests.len()];
        let mut rests = std::mem::take(&mut self.rests);
        for (rest, place) in rests.iter_mut().zip(places) {
            let sound = match lines.next() {
                Some(line) => {
                    let Info {
                        windows, is_round, ..
                    } = line.info;
                    self.waves.sound(windows, is_round, &line.spectrum, rest)
                }
                None => {
                    let nothing = [0.0; EACH];
                    self.waves.sound(Windows::Long, false, &nothing, rest)
                }
            };
            let to = to.iter_mut().skip(*place).step_by(places.len());
            for (to, x) in to.zip(sound) {
                *to = (x / 32768.0) as f32;
            }
        }
        self.rests = rests;
        is_whole
    }

    fn read(&mut self, bytes: &[u8], number: usize) -> Option<Vec<Line>> {
        let from = &mut Bits::new(bytes);
        let mut lines = Vec::new();
        loop {
            let mut noise = Noise::new(number, lines.len());
            match from.take(3)? {
                // One channel, or the deepest one.
                0 | 3 => {
                    from.take(4)?;
                    let mut line = self.line(from, None, &mut noise)?;
                    line.shape();
                    lines.push(line);
                }
                // Two that belong together.
                1 => {
                    from.take(4)?;
                    let info = match from.take(1)? {
                        1 => Some(self.info(from)?),
                        _ => None,
                    };
                    let middle = match &info {
                        Some(info) => Middle::read(from, info)?,
                        None => Middle(Vec::new()),
                    };
                    let mut left = self.line(from, info.clone(), &mut noise)?;
                    let mut right = self.line(from, info, &mut noise)?;
                    middle.sides(&mut left, &mut right);
                    left.shape();
                    right.shape();
                    lines.extend([left, right]);
                }
                // Something that is no sound.
                4 => {
                    from.take(4)?;
                    let is_whole = from.take(1)? == 1;
                    let mut many = from.take(8)?;
                    if many == 255 {
                        many += from.take(8)?;
                    }
                    if is_whole {
                        from.align();
                    }
                    from.skip(many * 8)?;
                }
                5 => skip_layout(from)?,
                // What fills it up, or what only newer readers know.
                6 => {
                    let mut many = from.take(4)?;
                    if many == 15 {
                        many = (many + from.take(8)?).checked_sub(1)?;
                    }
                    if many > 0 {
                        self.is_high |= matches!(from.take(4)?, 13 | 14);
                        from.skip(many * 8 - 4)?;
                    }
                }
                7 => return Some(lines),
                _ => return None,
            }
        }
    }

    fn info(&self, from: &mut Bits) -> Option<Info> {
        from.take(1)?;
        let windows = match from.take(2)? {
            0 => Windows::Long,
            1 => Windows::Start,
            2 => Windows::Eight,
            _ => Windows::Stop,
        };
        let is_round = from.take(1)? == 1;
        let is_eight = windows == Windows::Eight;
        let many = from.take(if is_eight { 4 } else { 6 })? as usize;
        let bands = match is_eight {
            true => short_bands(self.rate),
            false => long_bands(self.rate),
        };
        // Which windows after the first one have the same bands as the one before it. With a long
        // one this would mean that it is said by what came before, which only other kinds do.
        let same = from.take(if is_eight { 7 } else { 1 })?;
        if !is_eight && same == 1 {
            return None;
        }
        let mut groups: Vec<Range<usize>> = Vec::new();
        for window in 0..if is_eight { 8 } else { 1 } {
            match groups.last_mut() {
                Some(last) if same >> (7 - window) & 1 == 1 => last.end += 1,
                _ => groups.push(window..window + 1),
            }
        }
        (many < bands.len()).then_some(Info {
            windows,
            is_round,
            many,
            bands,
            groups,
        })
    }

    /// Reads one channel. `info` is there when it has the same windows as another one.
    fn line(&self, from: &mut Bits, info: Option<Info>, noise: &mut Noise) -> Option<Line> {
        let loud = from.take(8)? as i32;
        let info = match info {
            Some(info) => info,
            None => self.info(from)?,
        };
        let kinds = kinds(from, &info)?;
        let levels = levels(from, &kinds, loud)?;
        let is_eight = info.windows == Windows::Eight;
        let mut pulses = [(0, 0); 4];
        if from.take(1)? == 1 {
            let last = from.take(2)? as usize;
            let mut at = usize::from(*info.bands.get(from.take(6)? as usize)?);
            for pulse in &mut pulses[..=last] {
                at += from.take(5)? as usize;
                *pulse = (at, from.take(4)? as i32);
            }
            if is_eight || at >= EACH {
                return None;
            }
        }
        let shapes = match from.take(1)? {
            1 => self.shapes(from, &info)?,
            _ => Vec::new(),
        };
        // Louder for a while, which this kind of AAC does not have.
        if from.take(1)? == 1 {
            return None;
        }
        let mut line = Line {
            spectrum: vec![0.0; EACH],
            info,
            kinds,
            levels,
            shapes,
        };
        self.numbers(from, &mut line, pulses, noise)?;
        Some(line)
    }

    fn shapes(&self, from: &mut Bits, info: &Info) -> Option<Vec<Shape>> {
        let is_eight = info.windows == Windows::Eight;
        // For how many filters, how many bands, and how many numbers there are bits.
        let [filters, bands, orders] = if is_eight { [1, 4, 3] } else { [2, 6, 5] };
        let most = usize::from(SHAPED[self.rate][usize::from(is_eight)]).min(info.many);
        let mut all = Vec::new();
        for window in 0..info.groups.last()?.end {
            let many = from.take(filters)?;
            if many == 0 {
                continue;
            }
            let fine = 3 + from.take(1)? as u32;
            let mut end = info.bands.len() - 1;
            for _ in 0..many {
                let begin = end.saturating_sub(from.take(bands)? as usize);
                let order = from.take(orders)?;
                let mut by = Vec::new();
                let mut is_down = false;
                if order > 0 {
                    is_down = from.take(1)? == 1;
                    let bits = fine - from.take(1)? as u32;
                    for _ in 0..order {
                        let is = from.signed(bits)? as f64;
                        let whole = f64::from(1_u32 << (fine - 1));
                        let whole = if is < 0.0 { whole + 0.5 } else { whole - 0.5 };
                        by.push(sin(is / whole * FRAC_PI_2));
                    }
                }
                let at = |band: usize| window * SHORT + usize::from(info.bands[band.min(most)]);
                all.push(Shape {
                    places: at(begin)..at(end),
                    is_down,
                    by: straight(&by),
                });
                end = begin;
            }
        }
        Some(all)
    }

    /// Reads the numbers of the spectrum and makes them as loud as they are.
    fn numbers(
        &self,
        from: &mut Bits,
        line: &mut Line,
        pulses: [(usize, i32); 4],
        noise: &mut Noise,
    ) -> Option<()> {
        let mut numbers = [0_i32; EACH];
        for (group, windows) in line.info.groups.iter().enumerate() {
            for band in 0..line.info.many {
                let kind = line.kinds[group * line.info.many + band];
                if matches!(kind, SILENT | NOISE | AGAINST | ALIKE) {
                    continue;
                }
                for places in line.info.places(windows, band) {
                    some(from, kind, &mut numbers[places])?;
                }
            }
        }
        for (at, more) in pulses {
            let is = &mut numbers[at];
            *is += if *is > 0 { more } else { -more };
        }
        for (group, windows) in line.info.groups.iter().enumerate() {
            for band in 0..line.info.many {
                let which = group * line.info.many + band;
                let level = f64::from(line.levels[which]);
                let kind = line.kinds[which];
                if matches!(kind, SILENT | AGAINST | ALIKE) {
                    continue;
                }
                let loud = pow(2.0, (level - 100.0) / 4.0);
                for places in line.info.places(windows, band) {
                    if kind == NOISE {
                        noise.fill(&mut line.spectrum[places], pow(2.0, level / 4.0));
                        continue;
                    }
                    for (to, is) in line.spectrum[places.clone()]
                        .iter_mut()
                        .zip(&numbers[places])
                    {
                        *to = self.power(*is) * loud;
                    }
                }
            }
        }
        Some(())
    }

    /// `x` to the power of 4/3, on both sides of 0.
    fn power(&self, x: i32) -> f64 {
        let far = x.unsigned_abs();
        let known = self.powers.get(far as usize).copied();
        let is = known.unwrap_or_else(|| pow(f64::from(far), 4.0 / 3.0));
        if x < 0 { -is } else { is }
    }
}

impl Info {
    /// Where the numbers of a band are in each of these windows.
    pub fn places(
        &self,
        windows: &Range<usize>,
        band: usize,
    ) -> impl Iterator<Item = Range<usize>> + use<> {
        let [from, to] = [band, band + 1].map(|band| usize::from(self.bands[band]));
        windows
            .clone()
            .map(move |window| window * SHORT + from..window * SHORT + to)
    }
}

/// Reads the kinds of all bands.
fn kinds(from: &mut Bits, info: &Info) -> Option<Vec<u8>> {
    let bits = match info.windows {
        Windows::Eight => 3,
        _ => 5,
    };
    let more = (1 << bits) - 1;
    let mut all = Vec::new();
    for group in 1..=info.groups.len() {
        while all.len() < group * info.many {
            let kind = from.take(4)? as u8;
            let mut many = 0;
            loop {
                let some = from.take(bits)?;
                many += some as usize;
                if some < more {
                    break;
                }
            }
            if kind == 12 || all.len() + many > group * info.many {
                return None;
            }
            all.resize(all.len() + many, kind);
        }
    }
    Some(all)
}

/// Reads how loud all bands are.
fn levels(from: &mut Bits, kinds: &[u8], loud: i32) -> Option<Vec<i32>> {
    let (mut level, mut noise, mut side) = (loud, loud - 90, 0);
    let mut is_first = true;
    let mut all = Vec::with_capacity(kinds.len());
    for kind in kinds {
        let mut more = || from.code(&LOUDER).map(|more| more as i32 - 60);
        all.push(match *kind {
            SILENT => 0,
            AGAINST | ALIKE => {
                side += more()?;
                side
            }
            NOISE => {
                noise += match std::mem::take(&mut is_first) {
                    true => from.take(9)? as i32 - 256,
                    false => more()?,
                };
                noise
            }
            _ => {
                level += more()?;
                level
            }
        });
        let last = all.last()?;
        if !(-255..=255).contains(last) {
            return None;
        }
    }
    Some(all)
}

/// Reads some numbers with the codes for this kind of band.
fn some(from: &mut Bits, kind: u8, to: &mut [i32]) -> Option<()> {
    // How many numbers a code has, how many different ones each can be, and whether these are
    // on both sides of 0.
    let (each, base, is_both) = match kind {
        1 | 2 => (4, 3, true),
        3 | 4 => (4, 3, false),
        5 | 6 => (2, 9, true),
        7 | 8 => (2, 8, false),
        9 | 10 => (2, 13, false),
        _ => (2, 17, false),
    };
    let codes = SPECTRUM.get(usize::from(kind) - 1)?;
    for to in to.chunks_exact_mut(each) {
        let mut is = from.code(codes)?;
        for to in to.iter_mut().rev() {
            *to = (is % base) as i32;
            is /= base;
        }
        if is_both {
            to.iter_mut().for_each(|x| *x -= base as i32 / 2);
            continue;
        }
        let mut below = [false; 4];
        for (x, below) in to.iter().zip(&mut below) {
            *below = *x != 0 && from.take(1)? == 1;
        }
        for (x, below) in to.iter_mut().zip(below) {
            if *x == 16 {
                let mut bits = 4;
                while from.take(1)? == 1 {
                    bits += 1;
                    if bits > 12 {
                        return None;
                    }
                }
                *x = (1 << bits) + from.take(bits)? as i32;
            }
            if below {
                *x = -*x;
            }
        }
    }
    Some(())
}

impl Line {
    /// Shapes it over time, which is a filter over its spectrum.
    fn shape(&mut self) {
        for Shape {
            places,
            is_down,
            by,
        } in &self.shapes
        {
            let some = &mut self.spectrum[places.clone()];
            if *is_down {
                some.reverse();
            }
            for at in 0..some.len() {
                let before = some[..at].iter().rev().zip(by);
                let less: f64 = before.map(|(x, by)| x * by).sum();
                some[at] -= less;
            }
            if *is_down {
                some.reverse();
            }
        }
    }
}

/// The numbers of a filter without feedback in its steps.
fn straight(steps: &[f64]) -> Vec<f64> {
    let mut all: Vec<f64> = Vec::with_capacity(steps.len());
    for step in steps {
        let mut next: Vec<f64> = all.clone();
        for (to, x) in next.iter_mut().zip(all.iter().rev()) {
            *to += step * x;
        }
        next.push(*step);
        all = next;
    }
    all
}

impl Middle {
    fn read(from: &mut Bits, info: &Info) -> Option<Self> {
        let kind = from.take(2)?;
        let are = (0..info.many * info.groups.len()).map(|_| match kind {
            1 => from.take(1).map(|is| is == 1),
            _ => Some(kind == 2),
        });
        are.collect::<Option<_>>().map(Self)
    }

    /// Makes left and right out of what is there for both.
    fn sides(&self, left: &mut Line, right: &mut Line) {
        let info = &right.info;
        for (which, kind) in right.kinds.iter().enumerate() {
            let is = self.0.get(which).copied().unwrap_or_default();
            let kinds = [left.kinds.get(which).copied().unwrap_or(SILENT), *kind];
            let level = f64::from(right.levels[which]);
            // How much of the left one is heard on the right.
            let copied = match kinds {
                [_, AGAINST | ALIKE] => {
                    // The standard says this only for a file that says it for each band. Those who
                    // play it do it always, so that is how everybody knows it.
                    let is_against = (kinds[1] == AGAINST) != is;
                    let loud = pow(2.0, -level / 4.0);
                    Some(if is_against { -loud } else { loud })
                }
                [NOISE, NOISE] if is => {
                    let more = level - f64::from(left.levels[which]);
                    Some(pow(2.0, more / 4.0))
                }
                [NOISE, _] | [_, NOISE] => continue,
                _ => None,
            };
            if copied.is_none() && !is {
                continue;
            }
            let windows = &info.groups[which / info.many];
            for places in info.places(windows, which % info.many) {
                let both = left.spectrum[places.clone()].iter_mut();
                for (a, b) in both.zip(&mut right.spectrum[places]) {
                    (*a, *b) = match copied {
                        Some(by) => (*a, *a * by),
                        None => (*a + *b, *a - *b),
                    };
                }
            }
        }
    }
}

/// Numbers that look like chance. They only depend on the packet, so it is the same whoever reads
/// it, and whatever was read before.
struct Noise(u32);

impl Noise {
    fn new(packet: usize, channel: usize) -> Self {
        let mut is = (packet as u32)
            .wrapping_mul(16)
            .wrapping_add(channel as u32);
        for _ in 0..2 {
            is = (is ^ is >> 16).wrapping_mul(0x045d_9f3b);
        }
        Self(is ^ is >> 16)
    }

    /// Fills this with noise that has so much power in all.
    fn fill(&mut self, to: &mut [f64], loud: f64) {
        let mut sum = 0.0;
        for to in to.iter_mut() {
            self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *to = f64::from(self.0 as i32) + 0.5;
            sum += *to * *to;
        }
        let by = loud / sqrt(sum);
        to.iter_mut().for_each(|x| *x *= by);
    }
}

/// Leaves out what a file says about its loudspeakers.
fn skip_layout(from: &mut Bits) -> Option<()> {
    from.take(10)?;
    let mut bits = 0;
    for (count, each) in [(4, 5), (4, 5), (4, 5), (2, 4), (3, 4), (4, 5)] {
        bits += from.take(count)? * each;
    }
    for more in [4, 4, 3] {
        if from.take(1)? == 1 {
            from.take(more)?;
        }
    }
    from.skip(bits)?;
    from.align();
    let words = from.take(8)?;
    from.skip(words * 8)
}
