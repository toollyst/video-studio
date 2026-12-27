//! Sound files with nothing left out: what stands in front of the samples, and the samples.

use std::ops::Range;

/// The kinds of numbers in a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Number {
    /// From 0 to 255, and 128 is silence.
    Byte,
    /// With a sign, and as many bytes as there are.
    Whole,
    Float,
}

/// What stands in front of the samples of a WAV file. The samples stay where they are, and only
/// what is needed of them is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wav {
    /// How many samples there are for one moment.
    pub channels: usize,
    /// How many of these there are in a second.
    pub rate: u32,
    /// How many moments there are.
    pub frames: i64,
    /// How many bits of every number count.
    pub bits: u16,
    /// Whether these have a point.
    pub float: bool,
    /// One bit for each loudspeaker that a channel is for, or 0.
    speakers: u32,
    number: Number,
    /// How many bytes one number has.
    size: usize,
    /// Where the samples are.
    data: Range<usize>,
}

/// More than this is a mistake in the file.
const MOST_CHANNELS: usize = 64;
const MOST_RATE: u32 = 768_000;
/// What follows the first two bytes of the kind in a file that says more about its channels.
const REST_OF_KIND: [u8; 14] = [0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71];
/// Whoever wrote the file did not know how long it would be.
const UNKNOWN: u32 = u32::MAX;

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let two = bytes.get(at..)?.first_chunk()?;
    Some(u16::from_le_bytes(*two))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..)?.first_chunk()?;
    Some(u32::from_le_bytes(*four))
}

/// Whether a file says that it is one of sounds.
#[must_use]
pub fn is_wav(bytes: &[u8]) -> bool {
    let kind = bytes.first_chunk::<12>();
    kind.is_some_and(|kind| {
        [b"RIFF", b"RF64", b"BW64"].contains(&kind.first_chunk().unwrap_or(&[0; 4]))
            && &kind[8..] == b"WAVE"
    })
}

impl Wav {
    /// Finds out what is in a file.
    ///
    /// # Errors
    /// When it is none, or one that cannot be used. The text says why.
    pub fn of(bytes: &[u8]) -> Result<Self, String> {
        if !is_wav(bytes) {
            return Err("it is no WAV file".to_string());
        }
        let is_large = !bytes.starts_with(b"RIFF");
        let (mut format, mut data, mut length) = (None, None, None);
        let mut at = 12;
        while let (Some(name), Some(size)) = (bytes.get(at..at + 4), u32_at(bytes, at + 4)) {
            let begins = at + 8;
            let left = bytes.len() - begins;
            let mut len = usize::try_from(size).unwrap_or(left);
            match name {
                // How long the samples are in a file that is too large to say it at its place.
                b"ds64" if is_large => {
                    let eight = bytes.get(begins + 8..).and_then(|rest| rest.first_chunk());
                    length = eight.and_then(|all| usize::try_from(u64::from_le_bytes(*all)).ok());
                }
                b"fmt " => format = bytes.get(begins..begins + len.min(left)),
                b"data" if data.is_none() => {
                    len = match length {
                        Some(length) if size == UNKNOWN => length,
                        // Whoever wrote it did not come to the end, or never went back.
                        _ if size == 0 && !is_name(bytes.get(begins..)) => left,
                        _ => len,
                    };
                    data = Some(begins..begins + len.min(left));
                }
                _ => {}
            }
            let Some(next) = begins
                .checked_add(len)
                .and_then(|end| end.checked_add(len % 2))
            else {
                break;
            };
            at = next;
        }
        let format = format.ok_or("nothing in it says what its samples are")?;
        let data = data.ok_or("there are no samples in it")?;
        Self::read_format(format, data)
    }

    fn read_format(format: &[u8], data: Range<usize>) -> Result<Self, String> {
        let short = || "what it says about its samples is cut off".to_string();
        let word = |at| u16_at(format, at).ok_or_else(short);
        let (mut kind, channels) = (word(0)?, usize::from(word(2)?));
        let rate = u32_at(format, 4).ok_or_else(short)?;
        let (block, mut bits) = (usize::from(word(12)?), word(14)?);
        let mut speakers = 0;
        if kind == 0xfffe {
            let valid = word(18)?;
            bits = if valid == 0 { bits } else { valid.min(bits) };
            speakers = u32_at(format, 20).ok_or_else(short)?;
            kind = word(24)?;
            if format.get(26..40) != Some(&REST_OF_KIND) {
                kind = 0;
            }
        }
        if channels == 0 || channels > MOST_CHANNELS {
            return Err(format!("it cannot have {channels} channels"));
        }
        if rate == 0 || rate > MOST_RATE {
            return Err(format!("it cannot have {rate} samples in a second"));
        }
        let size = block / channels;
        let number = match (kind, size) {
            (1, 1) => Number::Byte,
            (1, 2..=4) => Number::Whole,
            (3, 4 | 8) => Number::Float,
            (1 | 3, _) => return Err(format!("its numbers cannot have {size} bytes")),
            _ => {
                return Err(format!(
                    "its samples are packed in a way (0x{kind:04x}) that cannot be read yet"
                ));
            }
        };
        if block != size * channels {
            return Err(format!("{channels} channels do not fit into {block} bytes"));
        }
        Ok(Self {
            channels,
            rate,
            frames: ((data.end - data.start) / block) as i64,
            bits,
            float: number == Number::Float,
            speakers,
            number,
            size,
            data,
        })
    }

    /// Reads what is there from the moment `first` on, all channels of a moment beside each other.
    /// Before the beginning and after the end it is silent.
    pub fn read(&self, bytes: &[u8], first: i64, to: &mut [f32]) {
        to.fill(0.0);
        let begins = first.clamp(0, self.frames);
        let before = usize::try_from(begins - first).unwrap_or(usize::MAX);
        let Some(to) = before
            .checked_mul(self.channels)
            .and_then(|n| to.get_mut(n..))
        else {
            return;
        };
        let from = self.data.start + begins as usize * self.channels * self.size;
        let end = self.data.start + self.frames as usize * self.channels * self.size;
        let from = bytes.get(from..end).unwrap_or_default();
        match (self.number, self.size) {
            (Number::Byte, _) => each(from, to, |&[a]: &[u8; 1]| (f32::from(a) - 128.0) / 128.0),
            (Number::Whole, 2) => each(from, to, |all| {
                f32::from(i16::from_le_bytes(*all)) / 32_768.0
            }),
            (Number::Whole, 3) => each(from, to, |&[a, b, c]: &[u8; 3]| {
                (i32::from_le_bytes([0, a, b, c]) >> 8) as f32 / 8_388_608.0
            }),
            (Number::Whole, _) => each(from, to, |all| {
                (f64::from(i32::from_le_bytes(*all)) / 2_147_483_648.0) as f32
            }),
            (Number::Float, 4) => each(from, to, |all| sane(f32::from_le_bytes(*all))),
            (Number::Float, _) => each(from, to, |all| sane(f64::from_le_bytes(*all) as f32)),
        }
    }

    /// How much of each channel is heard on the left and on the right.
    pub fn sides(&self) -> Vec<[f32; 2]> {
        sides_of(self.channels, self.speakers)
    }
}

/// The same for so many channels. `speakers` has one bit for each loudspeaker that they are for,
/// or is 0 when nobody said that.
pub fn sides_of(channels: usize, speakers: u32) -> Vec<[f32; 2]> {
    // As loud as it is on both sides, so that every meter shows what the file has.
    if channels == 1 {
        return vec![[1.0; 2]];
    }
    let usual = [0, 0, 0x3, 0x7, 0x33, 0x37, 0x3f, 0x70f, 0x63f];
    let known = usual.get(channels).copied().unwrap_or(0x3);
    let mut left = if speakers == 0 { known } else { speakers };
    let sides = (0..channels).map(|_| {
        let speaker = left.isolate_lowest_one();
        left &= !speaker;
        side(speaker)
    });
    sides.collect()
}

/// How the channels of more than two loudspeakers go into two, as ITU-R BS.775 says it: what
/// comes from the middle and from behind is 3 dB lower, and the deepest one is left out.
fn side(speaker: u32) -> [f32; 2] {
    const LESS: f32 = std::f32::consts::FRAC_1_SQRT_2;
    match speaker {
        0x1 | 0x40 => [1.0, 0.0],
        0x2 | 0x80 => [0.0, 1.0],
        0x4 => [LESS; 2],
        0x10 | 0x200 => [LESS, 0.0],
        0x20 | 0x400 => [0.0, LESS],
        0x100 => [0.5; 2],
        _ => [0.0; 2],
    }
}

/// Whether something with a name follows, and no samples.
fn is_name(rest: Option<&[u8]>) -> bool {
    let name = rest.and_then(|rest| rest.first_chunk::<4>());
    name.is_some_and(|name| name.iter().all(|byte| (0x20..0x7f).contains(byte)))
}

fn each<const N: usize>(from: &[u8], to: &mut [f32], read: impl Fn(&[u8; N]) -> f32) {
    for (from, to) in from.as_chunks::<N>().0.iter().zip(to) {
        *to = read(from);
    }
}

/// What nobody can hear is silence. Without that, very small numbers would make everything slow,
/// and in a browser nothing can turn them off.
pub fn sane(x: f32) -> f32 {
    let is_heard = x.is_finite() && x.abs() > 1e-10;
    if is_heard { x } else { 0.0 }
}

/// The kinds of numbers that a file can get.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Depth {
    /// As on a compact disc.
    Sixteen,
    /// What studios give each other.
    #[default]
    TwentyFour,
    /// Numbers with a point. Nothing is too loud for these.
    Float,
}

impl Depth {
    fn bytes(self) -> u16 {
        match self {
            Self::Sixteen => 2,
            Self::TwentyFour => 3,
            Self::Float => 4,
        }
    }
}

/// What stands in front of `frames` moments with a left and a right side each. The samples follow
/// right after it, see [`write_samples`], and nothing comes after them.
#[must_use]
pub fn wav_head(frames: u64, rate: u32, depth: Depth) -> Vec<u8> {
    let size = depth.bytes();
    let block = size * 2;
    let data = frames * u64::from(block);
    let mut format = Vec::new();
    let kind: u16 = if depth == Depth::Float { 3 } else { 1 };
    // Plain ones may only have 16 bits.
    let is_plain = depth == Depth::Sixteen;
    let first = if is_plain { kind } else { 0xfffe };
    format.extend(first.to_le_bytes());
    format.extend(2_u16.to_le_bytes());
    format.extend(rate.to_le_bytes());
    format.extend((rate * u32::from(block)).to_le_bytes());
    format.extend(block.to_le_bytes());
    format.extend((size * 8).to_le_bytes());
    if !is_plain {
        format.extend(22_u16.to_le_bytes());
        format.extend((size * 8).to_le_bytes());
        // Left and right.
        format.extend(3_u32.to_le_bytes());
        format.extend(kind.to_le_bytes());
        format.extend(REST_OF_KIND);
    }
    let mut parts = part(b"fmt ", &format);
    if kind == 3 {
        let many = u32::try_from(frames).unwrap_or(UNKNOWN);
        parts.extend(part(b"fact", &many.to_le_bytes()));
    }
    // Room for the sizes of a file with more than 4 GB, which is what it is called then.
    let all = 4 + 36 + parts.len() as u64 + 8 + data;
    let is_large = all > u64::from(UNKNOWN) - 1;
    let mut large = Vec::new();
    for size in [all, data, frames] {
        large.extend(if is_large { size } else { 0 }.to_le_bytes());
    }
    large.extend([0; 4]);
    let short = |size: u64| u32::try_from(size).ok().filter(|_| !is_large);
    let short = |size: u64| short(size).unwrap_or(UNKNOWN).to_le_bytes();
    let (name, room) = match is_large {
        true => (b"RF64", b"ds64"),
        false => (b"RIFF", b"JUNK"),
    };
    let mut head = name.to_vec();
    head.extend(short(all));
    head.extend(b"WAVE");
    head.extend(part(room, &large));
    head.extend(parts);
    head.extend(b"data");
    head.extend(short(data));
    head
}

fn part(name: &[u8; 4], is: &[u8]) -> Vec<u8> {
    let size = u32::try_from(is.len()).unwrap_or_default();
    [name, &size.to_le_bytes()[..], is].concat()
}

/// Adds these samples to a file. Gives back how many were too loud for it.
pub fn write_samples(samples: &[f32], depth: Depth, to: &mut Vec<u8>) -> usize {
    to.reserve(samples.len() * usize::from(depth.bytes()));
    let mut loud = 0;
    for x in samples {
        let mut whole = |most: f64| {
            let is = (f64::from(*x) * most).round();
            let fits = is.clamp(-most, most - 1.0);
            // The loudest there is only just does not fit, and nobody hears that.
            loud += usize::from((is - fits).abs() > 1.0);
            fits as i32
        };
        match depth {
            Depth::Sixteen => to.extend(&whole(32_768.0).to_le_bytes()[..2]),
            Depth::TwentyFour => to.extend(&whole(8_388_608.0).to_le_bytes()[..3]),
            Depth::Float => to.extend(x.to_le_bytes()),
        }
    }
    loud
}
