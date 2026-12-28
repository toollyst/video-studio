//! Vorbis, as the Vorbis I specification of the Xiph.Org Foundation says it: what stands at the
//! beginning of a file, and the sound of every packet.
//!
//! What is missing on purpose: floors of the kind 0, which no encoder has written since 2002.

use std::f64::consts::PI;
use std::ops::Range;

use kino_math::{pow, sin};

use crate::low_bits::{Book, LowBits};
use crate::waves::Turn;

/// Where each channel goes, for each number of them. They have another order in a file, also in
/// one of Opus.
pub const PLACES: [&[usize]; 9] = [
    &[],
    &[0],
    &[0, 1],
    &[0, 2, 1],
    &[0, 1, 2, 3],
    &[0, 2, 1, 3, 4],
    &[0, 2, 1, 4, 5, 3],
    &[0, 2, 1, 5, 6, 4, 3],
    &[0, 2, 1, 6, 7, 4, 5, 3],
];

/// How many different ones the numbers of a floor can be.
const LEVELS: usize = 256;

/// More values than this are in no file, and somebody has to have the memory for them.
const VALUES: usize = 1 << 22;

/// Everything that a file says about its packets.
pub struct Vorbis {
    pub channels: usize,
    pub rate: u32,
    books: Vec<Book>,
    floors: Vec<Floor>,
    residues: Vec<Residue>,
    mappings: Vec<Mapping>,
    modes: Vec<Mode>,
    /// The short windows and the long ones.
    sizes: [Size; 2],
    levels: Vec<f64>,
    /// What is left of each channel, and how long the window was that it is from.
    rests: Vec<Vec<f64>>,
    before: Option<usize>,
}

/// One of the two lengths of windows: how a spectrum with so many numbers turns into sound, and
/// how a window rises.
struct Size {
    half: usize,
    turn: Turn,
    rising: Vec<f64>,
}

#[derive(Clone, Copy)]
struct Mode {
    is_long: bool,
    mapping: usize,
}

struct Mapping {
    /// The channel in the middle and the one at the side, one pair after another.
    pairs: Vec<[usize; 2]>,
    /// Which part each channel belongs to.
    parts: Vec<usize>,
    /// The floor and the residue of each part.
    of: Vec<[usize; 2]>,
}

/// A curve that says how loud everything is, made of straight lines.
struct Floor {
    /// The kind of each group of points.
    groups: Vec<usize>,
    kinds: Vec<Kind>,
    times: i32,
    /// Where the points are, in the order in which they are written.
    places: Vec<i32>,
    /// The same from the first to the last one.
    order: Vec<usize>,
    /// Of each point the nearest ones on both sides that are written before it.
    beside: Vec<[usize; 2]>,
}

struct Kind {
    many: usize,
    /// So many bits choose one of the books.
    bits: u32,
    chooses: usize,
    books: Vec<Option<usize>>,
}

/// What is left of a spectrum without its floor.
struct Residue {
    kind: u64,
    places: Range<usize>,
    /// How many numbers are in one group.
    each: usize,
    kinds: usize,
    chooses: usize,
    /// The books of each kind of a group, for one time after another.
    books: Vec<[Option<usize>; 8]>,
}

/// How many bits are needed to write `x`.
fn bits_of(x: usize) -> u32 {
    usize::BITS - x.leading_zeros()
}

/// What stands after the name in one of the first three packets.
fn after_name(bytes: &[u8], kind: u8) -> Option<&[u8]> {
    bytes.strip_prefix(&[kind])?.strip_prefix(b"vorbis")
}

/// Whether a packet is the first one of Vorbis.
#[must_use]
pub fn is_first(packet: &[u8]) -> bool {
    after_name(packet, 1).is_some()
}

impl Vorbis {
    /// Reads the first and the third packet of a file.
    ///
    /// # Errors
    /// When it cannot be used. The text says why.
    pub fn new(first: &[u8], setup: &[u8]) -> Result<Self, String> {
        let cut = "it does not say what its samples are";
        let first = after_name(first, 1).ok_or(cut)?;
        let head: &[u8; 22] = first.first_chunk().ok_or(cut)?;
        let channels = usize::from(head[4]);
        let rate = u32::from_le_bytes([head[5], head[6], head[7], head[8]]);
        let sizes = [head[21] & 15, head[21] >> 4].map(u32::from);
        let is_known = head[..4] == [0; 4] && rate > 0;
        if !is_known || sizes[0] > sizes[1] || sizes[0] < 6 || sizes[1] > 13 {
            return Err(cut.into());
        }
        if PLACES.get(channels).is_none_or(|places| places.is_empty()) {
            return Err(format!(
                "it has {channels} channels, and only 1 to 8 can be read"
            ));
        }
        let mut is = Self {
            channels,
            rate,
            books: Vec::new(),
            floors: Vec::new(),
            residues: Vec::new(),
            mappings: Vec::new(),
            modes: Vec::new(),
            sizes: sizes.map(|bits| Size::new(1 << (bits - 1))),
            // They are 35/64 dB apart.
            levels: (0..LEVELS)
                .map(|n| pow(10.0, (n as f64 - 255.0) * 35.0 / 64.0 / 20.0))
                .collect(),
            rests: vec![Vec::new(); channels],
            before: None,
        };
        let setup = after_name(setup, 5).ok_or(cut)?;
        is.read_setup(&mut LowBits::new(setup))?;
        Ok(is)
    }

    fn read_setup(&mut self, from: &mut LowBits) -> Result<(), String> {
        let cut = "what it says about its packets is damaged";
        self.books_of(from).ok_or(cut)?;
        for _ in 0..=from.take(6).ok_or(cut)? {
            let kind = from.take(16).ok_or(cut)?;
            if kind == 0 {
                return Err("it is Vorbis of a very old kind, which cannot be read".into());
            }
            let floor = Floor::read(from, self.books.len()).filter(|_| kind == 1);
            self.floors.push(floor.ok_or(cut)?);
        }
        self.rest_of(from).ok_or_else(|| cut.into())
    }

    fn books_of(&mut self, from: &mut LowBits) -> Option<()> {
        let mut left = VALUES;
        for _ in 0..=from.take(8)? {
            self.books.push(Book::read(from, &mut left)?);
        }
        // Something that nobody has ever used.
        for _ in 0..=from.take(6)? {
            from.take(16).filter(|is| *is == 0)?;
        }
        Some(())
    }

    fn rest_of(&mut self, from: &mut LowBits) -> Option<()> {
        for _ in 0..=from.take(6)? {
            self.residues.push(Residue::read(from, &self.books)?);
        }
        for _ in 0..=from.take(6)? {
            let is = self.mapping(from)?;
            self.mappings.push(is);
        }
        for _ in 0..=from.take(6)? {
            let is_long = from.take(1)? == 1;
            from.take(32).filter(|is| *is == 0)?;
            let mapping = from.take(8)? as usize;
            self.mappings.get(mapping)?;
            self.modes.push(Mode { is_long, mapping });
        }
        from.take(1).filter(|is| *is == 1).map(drop)
    }

    fn mapping(&self, from: &mut LowBits) -> Option<Mapping> {
        from.take(16).filter(|is| *is == 0)?;
        let parts = match from.take(1)? {
            1 => from.take(4)? as usize + 1,
            _ => 1,
        };
        let mut pairs = Vec::new();
        if from.take(1)? == 1 {
            let bits = bits_of(self.channels - 1);
            for _ in 0..=from.take(8)? {
                let pair = [from.take(bits)?, from.take(bits)?].map(|is| is as usize);
                let is_pair = pair[0] != pair[1] && pair.iter().all(|is| *is < self.channels);
                pairs.push(is_pair.then_some(pair)?);
            }
        }
        from.take(2).filter(|is| *is == 0)?;
        let mut of_channel = vec![0; self.channels];
        if parts > 1 {
            for part in &mut of_channel {
                *part = from
                    .take(4)
                    .map(|is| is as usize)
                    .filter(|is| *is < parts)?;
            }
        }
        let mut of = Vec::new();
        for _ in 0..parts {
            from.take(8)?;
            let [floor, residue] = [from.take(8)? as usize, from.take(8)? as usize];
            self.floors.get(floor)?;
            self.residues.get(residue)?;
            of.push([floor, residue]);
        }
        Some(Mapping {
            pairs,
            parts: of_channel,
            of,
        })
    }

    /// The mode of a packet, or `None` when it is none with sound.
    fn mode(&self, from: &mut LowBits) -> Option<Mode> {
        from.take(1).filter(|is| *is == 0)?;
        let mode = from.take(bits_of(self.modes.len() - 1))?;
        self.modes.get(mode as usize).copied()
    }

    /// Half as many samples as the window of this packet has, or `None` when it has no sound.
    #[must_use]
    pub fn half(&self, packet: &[u8]) -> Option<usize> {
        let mode = self.mode(&mut LowBits::new(packet))?;
        Some(self.sizes[usize::from(mode.is_long)].half)
    }

    /// Reads the next packet and writes all channels of a moment beside each other. The first one
    /// has no samples yet. What is damaged is silent.
    pub fn next(&mut self, packet: &[u8], to: &mut [f32]) {
        let from = &mut LowBits::new(packet);
        let Some(mode) = self.mode(from) else {
            return;
        };
        let size = &self.sizes[usize::from(mode.is_long)];
        // Whether the windows beside a long one are long too.
        let beside = [(); 2].map(|()| !mode.is_long || from.take(1) == Some(1));
        let spectra = self.spectra(from, &self.mappings[mode.mapping], size.half);
        let mut spectra = spectra.unwrap_or_default().into_iter();
        let places = PLACES[self.channels];
        let count = self.before.map_or(0, |before| (before + size.half) / 2);
        for (rest, place) in self.rests.iter_mut().zip(places) {
            let mut both = vec![0.0; 2 * size.half];
            if let Some(spectrum) = spectra.next() {
                size.turn.back(&spectrum, &mut both, 1.0);
                size.window(
                    &mut both,
                    beside.map(|is_long| &self.sizes[usize::from(is_long)]),
                    mode.is_long,
                );
            }
            let (first, second) = both.split_at(size.half);
            // The middle of the last window is where this one is in the middle of its first half.
            let line = to.iter_mut().skip(*place).step_by(places.len()).take(count);
            let late = rest.len() as i64 / 2 - size.half as i64 / 2;
            for (i, to) in (0_i64..).zip(line) {
                let old = rest.get(i as usize).copied().unwrap_or(0.0);
                let new = usize::try_from(i - late).ok().and_then(|i| first.get(i));
                *to = (old + new.copied().unwrap_or(0.0)) as f32;
            }
            *rest = second.to_vec();
        }
        self.before = Some(size.half);
    }

    /// The spectra of all channels, or `None` when the packet is damaged.
    fn spectra(&self, from: &mut LowBits, mapping: &Mapping, half: usize) -> Option<Vec<Vec<f64>>> {
        let mut curves = Vec::new();
        for part in &mapping.parts {
            let floor = &self.floors[mapping.of[*part][0]];
            curves.push(floor.curve(from, &self.books)?);
        }
        let mut is_there: Vec<bool> = curves.iter().map(Option::is_some).collect();
        for [middle, side] in &mapping.pairs {
            if is_there[*middle] || is_there[*side] {
                (is_there[*middle], is_there[*side]) = (true, true);
            }
        }
        let mut all = vec![vec![0.0; half]; self.channels];
        for (part, [_, residue]) in mapping.of.iter().enumerate() {
            let its = |channel: &usize| mapping.parts[*channel] == part;
            let its: Vec<usize> = (0..self.channels).filter(its).collect();
            self.residues[*residue].read_all(from, &self.books, &its, &is_there, &mut all);
        }
        for [middle, side] in mapping.pairs.iter().rev() {
            let Ok([middle, side]) = all.get_disjoint_mut([*middle, *side]) else {
                continue;
            };
            for (m, a) in middle.iter_mut().zip(side) {
                (*m, *a) = match (*m > 0.0, *a > 0.0) {
                    (true, true) => (*m, *m - *a),
                    (true, false) => (*m + *a, *m),
                    (false, true) => (*m, *m + *a),
                    (false, false) => (*m - *a, *m),
                };
            }
        }
        for ((line, curve), part) in all.iter_mut().zip(&curves).zip(&mapping.parts) {
            match curve {
                Some(curve) => self.floors[mapping.of[*part][0]].shape(curve, &self.levels, line),
                None => line.fill(0.0),
            }
        }
        Some(all)
    }
}

impl Size {
    fn new(half: usize) -> Self {
        let rising = (0..half).map(|n| {
            let up = sin((n as f64 + 0.5) / half as f64 * PI / 2.0);
            sin(PI / 2.0 * up * up)
        });
        Self {
            half,
            turn: Turn::new(half),
            rising: rising.collect(),
        }
    }

    /// Lets it rise as the window before it falls, and fall as the one after it rises.
    fn window(&self, both: &mut [f64], beside: [&Self; 2], is_long: bool) {
        let shapes = beside.map(|other| if is_long { &other.rising } else { &self.rising });
        crate::waves::window(both, shapes[0], shapes[1]);
    }
}

impl Floor {
    fn read(from: &mut LowBits, books: usize) -> Option<Self> {
        let many = from.take(5)?;
        let mut groups = Vec::new();
        for _ in 0..many {
            groups.push(from.take(4)? as usize);
        }
        let mut kinds = Vec::new();
        for _ in 0..groups.iter().max().map_or(0, |last| last + 1) {
            let many = from.take(3)? as usize + 1;
            let bits = from.take(2)? as u32;
            let chooses = if bits > 0 { from.take(8)? as usize } else { 0 };
            let mut all = Vec::new();
            for _ in 0..1 << bits {
                all.push((from.take(8)? as usize).checked_sub(1));
            }
            let is_there = |book: &usize| *book < books;
            if !is_there(&chooses) || !all.iter().flatten().all(is_there) {
                return None;
            }
            kinds.push(Kind {
                many,
                bits,
                chooses,
                books: all,
            });
        }
        let times = from.take(2)? as i32 + 1;
        let bits = from.take(4)? as u32;
        let mut places = vec![0, 1 << bits];
        for group in &groups {
            for _ in 0..kinds[*group].many {
                places.push(from.take(bits)? as i32);
            }
        }
        let mut order: Vec<usize> = (0..places.len()).collect();
        kino_math::sort_by(&mut order, |a, b| places[*a].cmp(&places[*b]));
        let are_apart = order.windows(2).all(|two| places[two[0]] < places[two[1]]);
        if places.len() > 65 || !are_apart {
            return None;
        }
        let beside = (0..places.len()).map(|i| {
            let before = &places[..i];
            let nearest = |is: &dyn Fn(i32) -> bool, sign: i32| {
                let all = before.iter().enumerate().filter(|(_, at)| is(**at));
                all.max_by_key(|(_, at)| **at * sign).map_or(0, |(i, _)| i)
            };
            [
                nearest(&|at| at < places[i], 1),
                nearest(&|at| at > places[i], -1),
            ]
        });
        let beside = beside.collect();
        Some(Self {
            groups,
            kinds,
            times,
            order,
            beside,
            places,
        })
    }

    /// How high it can be.
    fn range(&self) -> i32 {
        [256, 128, 86, 64][self.times as usize - 1]
    }

    /// How high it is at each point, and which ones count. `Some(None)` when all is silent.
    fn curve(&self, from: &mut LowBits, books: &[Book]) -> Option<Option<Vec<Option<i32>>>> {
        if from.take(1)? == 0 {
            return Some(None);
        }
        let range = self.range();
        let bits = bits_of(range as usize - 1);
        let mut said = vec![from.take(bits)? as i32, from.take(bits)? as i32];
        for group in &self.groups {
            let kind = &self.kinds[*group];
            let mut which = match kind.bits {
                0 => 0,
                _ => books[kind.chooses].next(from)?,
            };
            for _ in 0..kind.many {
                let book = kind.books[which & ((1 << kind.bits) - 1)];
                which >>= kind.bits;
                said.push(match book {
                    Some(book) => books[book].next(from)? as i32,
                    None => 0,
                });
            }
        }
        // Each one says how far it is from the line between its neighbors.
        let mut is = said[..2].to_vec();
        let mut counts = vec![true; 2];
        for (i, said) in said.iter().enumerate().skip(2) {
            let [low, high] = self.beside[i];
            let [x0, x1, x] = [low, high, i].map(|i| self.places[i]);
            let far = (is[high] - is[low]).abs() * (x - x0) / (x1 - x0);
            let guess = is[low] + if is[high] < is[low] { -far } else { far };
            let [above, below] = [range - guess, guess];
            is.push(if *said == 0 {
                guess
            } else if *said >= 2 * above.min(below) {
                if above > below {
                    said - below + guess
                } else {
                    guess - said + above - 1
                }
            } else if said % 2 == 1 {
                guess - (said + 1) / 2
            } else {
                guess + said / 2
            });
            counts.push(*said != 0);
            if *said != 0 {
                (counts[low], counts[high]) = (true, true);
            }
        }
        let all = is.into_iter().zip(counts);
        Some(Some(all.map(|(is, counts)| counts.then_some(is)).collect()))
    }

    /// Makes a spectrum as loud as the curve through these points says.
    fn shape(&self, curve: &[Option<i32>], levels: &[f64], line: &mut [f64]) {
        let mut points = self.order.iter().filter_map(|i| {
            let y = curve[*i]? * self.times;
            Some((self.places[*i] as usize, y))
        });
        let level = |y: i32| levels[y.clamp(0, LEVELS as i32 - 1) as usize];
        let Some((mut x0, mut y0)) = points.next() else {
            return;
        };
        for (x1, y1) in points {
            // A straight line in whole numbers.
            let (wide, high) = ((x1 - x0) as i32, y1 - y0);
            let (step, over) = (high / wide, high.abs() % wide);
            let (mut y, mut rest) = (y0, 0);
            for x in line.iter_mut().take(x1).skip(x0) {
                *x *= level(y);
                rest += over;
                y += step;
                if rest >= wide {
                    rest -= wide;
                    y += high.signum();
                }
            }
            (x0, y0) = (x1, y1);
        }
        for x in line.iter_mut().skip(x0) {
            *x *= level(y0);
        }
    }
}

impl Residue {
    fn read(from: &mut LowBits, books: &[Book]) -> Option<Self> {
        let kind = from.take(16).filter(|kind| *kind < 3)?;
        let places = from.take(24)? as usize..from.take(24)? as usize;
        let each = from.take(24)? as usize + 1;
        let kinds = from.take(6)? as usize + 1;
        let chooses = from.take(8)? as usize;
        books.get(chooses).filter(|book| book.many > 0)?;
        let mut times = Vec::new();
        for _ in 0..kinds {
            let low = from.take(3)?;
            let high = if from.take(1)? == 1 { from.take(5)? } else { 0 };
            times.push(high << 3 | low);
        }
        let mut all = Vec::new();
        for times in times {
            let mut its = [None; 8];
            for (i, book) in its.iter_mut().enumerate() {
                if times >> i & 1 == 1 {
                    let is = from.take(8)? as usize;
                    books.get(is).filter(|is| is.has_values())?;
                    *book = Some(is);
                }
            }
            all.push(its);
        }
        Some(Self {
            kind,
            places,
            each,
            kinds,
            chooses,
            books: all,
        })
    }

    /// Reads the spectra of these channels, as far as they are there and the packet goes.
    fn read_all(
        &self,
        from: &mut LowBits,
        books: &[Book],
        channels: &[usize],
        is_there: &[bool],
        all: &mut [Vec<f64>],
    ) {
        if self.kind < 2 {
            let its: Vec<usize> = channels
                .iter()
                .copied()
                .filter(|is| is_there[*is])
                .collect();
            let mut lines: Vec<Vec<f64>> =
                its.iter().map(|is| std::mem::take(&mut all[*is])).collect();
            self.read_lines(from, books, &mut lines);
            for (is, line) in its.into_iter().zip(lines) {
                all[is] = line;
            }
            return;
        }
        // All channels are one long line, with the numbers of a place beside each other.
        if channels.iter().all(|is| !is_there[*is]) {
            return;
        }
        let half = all.first().map_or(0, Vec::len);
        let mut line = [vec![0.0; half * channels.len()]];
        self.read_lines(from, books, &mut line);
        for (i, is) in channels.iter().enumerate() {
            let its = line[0].iter().skip(i).step_by(channels.len());
            for (to, x) in all[*is].iter_mut().zip(its) {
                *to = *x;
            }
        }
    }

    /// Stops without a word where the packet ends, which is allowed.
    fn read_lines(&self, from: &mut LowBits, books: &[Book], lines: &mut [Vec<f64>]) -> Option<()> {
        let len = lines.first()?.len();
        let end = self.places.end.min(len);
        let groups = end.saturating_sub(self.places.start) / self.each;
        let chooses = &books[self.chooses];
        let mut kinds = vec![vec![0; groups + chooses.many]; lines.len()];
        for time in 0..8 {
            for first in (0..groups).step_by(chooses.many) {
                if time == 0 {
                    for kinds in &mut kinds {
                        let mut is = chooses.next(from)?;
                        for kind in kinds[first..first + chooses.many].iter_mut().rev() {
                            *kind = is % self.kinds;
                            is /= self.kinds;
                        }
                    }
                }
                for group in first..groups.min(first + chooses.many) {
                    for (line, kinds) in lines.iter_mut().zip(&kinds) {
                        let Some(book) = self.books[kinds[group]][time] else {
                            continue;
                        };
                        let begin = self.places.start + group * self.each;
                        self.add(from, &books[book], &mut line[begin..begin + self.each])?;
                    }
                }
            }
        }
        Some(())
    }

    fn add(&self, from: &mut LowBits, book: &Book, to: &mut [f64]) -> Option<()> {
        let many = book.many;
        let far = to.len() / many;
        for i in 0..to.len().div_ceil(many) {
            let is = book.values(from)?;
            for (j, x) in is.iter().enumerate() {
                let at = if self.kind == 0 {
                    i + j * far
                } else {
                    i * many + j
                };
                if let Some(to) = to.get_mut(at) {
                    *to += f64::from(*x);
                }
            }
        }
        Some(())
    }
}
