//! FLAC, as RFC 9639 says it: what stands at the beginning, where its frames are, and each of them
//! by itself.

use crate::packets::{About, Found, Packet};

/// What stands in front of one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Head {
    /// How the channels depend on each other.
    sides: Sides,
    about: About,
    /// How many moments it has.
    count: usize,
    /// The number of the frame, or of its first sample.
    number: u64,
    /// Whether it is the number of a sample.
    of_sample: bool,
    /// How many bytes that took.
    len: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sides {
    Alone,
    /// The second one is what is missing to the first one.
    LeftLess,
    /// The first one is what is missing to the second one.
    LessRight,
    /// The middle, and by how much they are apart.
    MiddleLess,
}

/// The longest frame that there can be.
const MOST_COUNT: usize = 65_536;
/// How many frames may be missing at a place where the file is damaged.
const MOST_MISSING: u64 = 100_000;

/// Finds all frames of a file. `bytes` begin with `fLaC`.
pub fn find(bytes: &[u8]) -> Result<Found, String> {
    let cut = || "it is cut off at its beginning".to_string();
    let mut at = 4;
    let mut stream = None;
    loop {
        let head = bytes.get(at..at + 4).ok_or_else(cut)?;
        let len = u32::from_be_bytes([0, head[1], head[2], head[3]]) as usize;
        let is = bytes.get(at + 4..at + 4 + len).ok_or_else(cut)?;
        if head[0] & 0x7f == 0 {
            stream = is.first_chunk::<34>();
        }
        at += 4 + len;
        if head[0] & 0x80 != 0 {
            break;
        }
    }
    let stream = stream.ok_or("nothing in it says what its samples are")?;
    let size = |at: usize| u16::from_be_bytes([stream[at], stream[at + 1]]);
    let (least, most) = (size(0), size(2));
    let mut read = Bits::new(&stream[10..18]);
    let mut next = |bits| read.take(bits).unwrap_or_default();
    let (rate, channels, bits, total) = (next(20), next(3) + 1, next(5) + 1, next(36));
    let about = About {
        channels: channels as usize,
        rate: rate as u32,
        bits: bits as u16,
    };
    if rate == 0 || bits < 4 {
        return Err("it does not say what its samples are".into());
    }
    let mut all: Vec<Packet> = Vec::new();
    // The number of the next frame, or of its first sample.
    let mut next = 0;
    // How many moments a frame has when all have as many.
    let mut each = (least == most).then_some(u64::from(least));
    while at + 2 <= bytes.len() {
        let is_one = bytes[at] == 0xff && bytes[at + 1] & 0xfe == 0xf8;
        let head = is_one.then(|| Head::read(&bytes[at..], about)).flatten();
        let Some(head) = head.filter(|head| head.about == about) else {
            at += 1;
            continue;
        };
        // What only looks like one has another number, or is no whole one.
        let missing = head.number.checked_sub(next);
        let is_next = missing == Some(0) || {
            missing.is_some_and(|many| many < MOST_MISSING)
                && Frame::read(&bytes[at..], about).is_some()
        };
        if !is_next {
            at += 1;
            continue;
        }
        let count = head.count as u64;
        let first = match head.of_sample {
            true => head.number,
            false => head.number * *each.get_or_insert(count),
        };
        next = head.number + if head.of_sample { count } else { 1 };
        all.push(Packet {
            at,
            len: 0,
            first: i64::try_from(first).unwrap_or(i64::MAX / 2),
            count: head.count,
        });
        at += head.len;
    }
    let len = bytes.len();
    for i in 0..all.len() {
        let end = all.get(i + 1).map_or(len, |next| next.at);
        all[i].len = end - all[i].at;
    }
    let end = all.last().map_or(0, |last| last.first + last.count as i64);
    let frames = match total {
        0 => end,
        total => end.min(total as i64),
    };
    Ok(Found {
        about,
        packets: all,
        frames,
    })
}

impl Head {
    fn read(bytes: &[u8], all: About) -> Option<Self> {
        let &[_, second, third, fourth, ..] = bytes else {
            return None;
        };
        let sides = match fourth >> 4 {
            0..=7 => Sides::Alone,
            8 => Sides::LeftLess,
            9 => Sides::LessRight,
            10 => Sides::MiddleLess,
            _ => return None,
        };
        let channels = match sides {
            Sides::Alone => usize::from(fourth >> 4) + 1,
            _ => 2,
        };
        let bits = match fourth >> 1 & 7 {
            0 => all.bits,
            code => [0, 8, 12, 0, 16, 20, 24, 32][usize::from(code)],
        };
        if bits == 0 || fourth & 1 != 0 {
            return None;
        }
        let mut at = 4;
        let mut take = |many: usize| {
            let from = bytes.get(at..at + many)?;
            at += many;
            Some(from.iter().fold(0, |all, byte| all << 8 | u64::from(*byte)))
        };
        // Written like a letter of UTF-8, but it can be longer.
        let lead = take(1)? as u8;
        let ones = lead.leading_ones();
        let mut number = match ones {
            0 => u64::from(lead),
            1 | 8 => return None,
            _ => u64::from(lead) & (0x7f >> ones),
        };
        for _ in 1..ones {
            let more = take(1)?;
            if more >> 6 != 2 {
                return None;
            }
            number = number << 6 | more & 0x3f;
        }
        let count = match third >> 4 {
            0 => return None,
            1 => 192,
            code @ 2..=5 => 576 << (code - 2),
            6 => take(1)? as usize + 1,
            7 => take(2)? as usize + 1,
            code => 1 << code,
        };
        let rate = match third & 15 {
            0 => all.rate,
            12 => take(1)? as u32 * 1000,
            13 => take(2)? as u32,
            14 => take(2)? as u32 * 10,
            15 => return None,
            code => {
                let usual = [
                    88_200, 176_400, 192_000, 8000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000,
                    96_000,
                ];
                usual[usize::from(code) - 1]
            }
        };
        let sum = bytes[..at].iter().fold(0, |sum, byte| {
            (0..8).fold(sum ^ byte, |sum, _| {
                sum << 1 ^ if sum & 0x80 != 0 { 0x07 } else { 0 }
            })
        });
        if bytes.get(at) != Some(&sum) || count > MOST_COUNT {
            return None;
        }
        Some(Self {
            sides,
            about: About {
                channels,
                rate,
                bits,
            },
            count,
            number,
            of_sample: second & 1 != 0,
            len: at + 1,
        })
    }
}

/// One frame with its samples as they are.
pub struct Frame {
    /// One line for each channel.
    lines: Vec<Vec<i64>>,
    bits: u16,
}

impl Frame {
    /// `None` when it is not whole.
    pub fn read(bytes: &[u8], all: About) -> Option<Self> {
        let head = Head::read(bytes, all)?;
        let mut from = Bits::new(bytes.get(head.len..)?);
        let mut lines = Vec::new();
        for channel in 0..head.about.channels {
            // What is missing to another one can be twice as much.
            let is_less = match head.sides {
                Sides::Alone => false,
                Sides::LeftLess | Sides::MiddleLess => channel == 1,
                Sides::LessRight => channel == 0,
            };
            let bits = u32::from(head.about.bits) + u32::from(is_less);
            lines.push(line(&mut from, head.count, bits)?);
        }
        let end = head.len + from.whole_bytes();
        let sum = bytes.get(end..)?.first_chunk()?;
        if u16::from_be_bytes(*sum) != check(bytes.get(..end)?) {
            return None;
        }
        if let [first, second] = &mut lines[..] {
            for (a, b) in first.iter_mut().zip(second) {
                match head.sides {
                    Sides::Alone => break,
                    Sides::LeftLess => *b = *a - *b,
                    Sides::LessRight => *a += *b,
                    Sides::MiddleLess => {
                        let both = *a << 1 | *b & 1;
                        (*a, *b) = ((both + *b) >> 1, (both - *b) >> 1);
                    }
                }
            }
        }
        Some(Self {
            lines,
            bits: head.about.bits,
        })
    }

    /// Its samples, all channels of a moment beside each other, from -1 to 1.
    pub fn write(&self, to: &mut [f32]) {
        let whole = (1_i64 << (self.bits - 1)) as f64;
        let channels = self.lines.len();
        for (channel, line) in self.lines.iter().enumerate() {
            let to = to.iter_mut().skip(channel).step_by(channels);
            for (to, is) in to.zip(line) {
                *to = (*is as f64 / whole) as f32;
            }
        }
    }
}

/// The samples of one channel.
fn line(from: &mut Bits, count: usize, bits: u32) -> Option<Vec<i64>> {
    if from.take(1)? != 0 {
        return None;
    }
    let kind = from.take(6)? as usize;
    // Bits at the end that are 0 in all of them.
    let less = if from.take(1)? == 1 {
        from.zeros()? + 1
    } else {
        0
    };
    let bits = bits.checked_sub(less).filter(|bits| *bits > 0)?;
    let mut line = Vec::with_capacity(count);
    match kind {
        0 => line.resize(count, from.signed(bits)?),
        1 => {
            for _ in 0..count {
                line.push(from.signed(bits)?);
            }
        }
        8..=12 | 32.. => {
            let order = if kind < 32 { kind - 8 } else { kind - 31 };
            if order > count {
                return None;
            }
            for _ in 0..order {
                line.push(from.signed(bits)?);
            }
            let usual: [&[i64]; 5] = [&[], &[1], &[2, -1], &[3, -3, 1], &[4, -6, 4, -1]];
            let mut own = [0; 32];
            let (weights, shift) = if kind < 32 {
                (usual[order], 0)
            } else {
                let precision = from.take(4)? as u32 + 1;
                let shift = from.signed(5)?;
                if precision == 16 || shift < 0 {
                    return None;
                }
                for weight in &mut own[..order] {
                    *weight = from.signed(precision)?;
                }
                (&own[..order], shift)
            };
            rest(from, count, order, &mut line)?;
            for at in order..count {
                let (before, now) = line.split_at_mut(at);
                let sum = before
                    .iter()
                    .rev()
                    .zip(weights)
                    .fold(0_i64, |sum, (x, w)| sum.wrapping_add(x.wrapping_mul(*w)));
                now[0] = now[0].wrapping_add(sum >> shift);
            }
            // What has no more than these bits is right. A damaged one can have any number.
            let most = 1_i64 << (bits - 1);
            if line.iter().any(|x| !(-most..most).contains(x)) {
                return None;
            }
        }
        _ => return None,
    }
    if less > 0 {
        line.iter_mut().for_each(|x| *x <<= less);
    }
    Some(line)
}

/// By how much each sample is not what one would expect after those before it.
fn rest(from: &mut Bits, count: usize, order: usize, line: &mut Vec<i64>) -> Option<()> {
    let long = match from.take(2)? {
        0 => 4,
        1 => 5,
        _ => return None,
    };
    let parts = 1 << from.take(4)?;
    let each = count / parts;
    if each * parts != count || each < order {
        return None;
    }
    for part in 0..parts {
        let many = if part == 0 { each - order } else { each };
        let short = from.take(long)? as u32;
        if short == (1 << long) - 1 {
            let bits = from.take(5)? as u32;
            for _ in 0..many {
                line.push(if bits == 0 { 0 } else { from.signed(bits)? });
            }
            continue;
        }
        for _ in 0..many {
            let high = u64::from(from.zeros()?);
            let is = high << short | from.take(short)?;
            line.push((is >> 1) as i64 ^ -((is & 1) as i64));
        }
    }
    Some(())
}

fn check(bytes: &[u8]) -> u16 {
    const TABLE: [u16; 256] = {
        let mut all = [0; 256];
        let mut i = 0;
        while i < 256 {
            let mut sum = (i as u16) << 8;
            let mut bit = 0;
            while bit < 8 {
                sum = sum << 1 ^ if sum & 0x8000 != 0 { 0x8005 } else { 0 };
                bit += 1;
            }
            all[i] = sum;
            i += 1;
        }
        all
    };
    bytes.iter().fold(0, |sum, byte| {
        sum << 8 ^ TABLE[usize::from((sum >> 8) as u8 ^ byte)]
    })
}

/// Reads bits, the highest one of each byte first.
struct Bits<'a> {
    bytes: &'a [u8],
    /// The next byte that is not in `held` yet.
    at: usize,
    /// The next bits, from the highest one on.
    held: u64,
    count: u32,
}

impl<'a> Bits<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            held: 0,
            count: 0,
        }
    }

    fn fill(&mut self) {
        while self.count <= 56 {
            let Some(byte) = self.bytes.get(self.at) else {
                return;
            };
            self.held |= u64::from(*byte) << (56 - self.count);
            self.count += 8;
            self.at += 1;
        }
    }

    /// Up to 56 of them.
    fn take(&mut self, bits: u32) -> Option<u64> {
        if bits == 0 {
            return Some(0);
        }
        if self.count < bits {
            self.fill();
        }
        if self.count < bits {
            return None;
        }
        let is = self.held >> (64 - bits);
        self.held = self.held.checked_shl(bits).unwrap_or(0);
        self.count -= bits;
        Some(is)
    }

    fn signed(&mut self, bits: u32) -> Option<i64> {
        let away = 64 - bits;
        Some((self.take(bits)? << away) as i64 >> away)
    }

    /// How many are 0 before the next one that is not, which is taken too.
    fn zeros(&mut self) -> Option<u32> {
        let mut all = 0;
        loop {
            if self.count == 0 {
                self.fill();
            }
            if self.count == 0 {
                return None;
            }
            let many = self.held.leading_zeros().min(self.count);
            all += many;
            let is_there = many < self.count;
            self.take(if is_there { many + 1 } else { many })?;
            if is_there {
                return Some(all);
            }
        }
    }

    /// How many bytes were begun.
    fn whole_bytes(&self) -> usize {
        self.at - (self.count / 8) as usize
    }
}
