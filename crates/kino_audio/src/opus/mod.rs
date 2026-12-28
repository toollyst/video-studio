//! Reads Opus (RFC 6716, with what RFC 8251 made better), which messengers and pages use, as it
//! stands in an Ogg file (RFC 7845).

mod bands;
mod music;
mod music_tables;
mod range;
mod voice;
mod voice_tables;

use kino_math::pow;

use crate::vorbis::PLACES;

use self::music::{EDGE, Music, Shapes};
use self::range::Range;
use self::voice::Voice;

/// There are always so many samples in a second.
pub const RATE: u32 = 48_000;
/// The most samples that a packet can have for each channel.
const MOST: usize = 5760;

/// What the first packet says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub channels: usize,
    /// So many samples at the beginning do not belong to the sound.
    pub skip: i64,
    /// How much louder it is, in 256th parts of a decibel.
    louder: i16,
    /// How many sounds are in each packet, and how many of these have two channels.
    sounds: usize,
    pairs: usize,
    /// Which channel of these each one is. Those that have none are silent.
    places: Vec<usize>,
}

/// How a frame is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Voice,
    /// The low tones as a voice, and the high ones as music.
    Both,
    Music,
}

/// What the first byte of a packet says about all of its frames.
#[derive(Clone, Copy)]
struct Says {
    kind: Kind,
    /// Samples for each channel.
    len: usize,
    /// How many samples of a voice there are in a millisecond.
    khz: usize,
    /// The first band of music that nobody hears.
    end: usize,
    channels: usize,
}

/// One of the sounds in the packets.
struct Sound {
    channels: usize,
    music: Music,
    voice: Voice,
    last: Option<Kind>,
    /// Whether the last frame had the beginning of the next kind with it.
    had_more: bool,
}

/// Reads packets one after another.
pub struct Opus {
    shapes: Shapes,
    sounds: Vec<Sound>,
    head: Head,
    by: f64,
}

/// Whether a packet is the first one of Opus.
#[must_use]
pub fn is_first(packet: &[u8]) -> bool {
    packet.starts_with(b"OpusHead")
}

impl Head {
    /// Reads the first packet.
    ///
    /// # Errors
    /// When the sound cannot be used. The text says why.
    pub fn new(packet: &[u8]) -> Result<Self, String> {
        let cut = "it does not say what its samples are";
        let head: &[u8; 11] = packet
            .strip_prefix(b"OpusHead")
            .and_then(|rest| rest.first_chunk())
            .ok_or(cut)?;
        let channels = usize::from(head[1]);
        let more = packet.get(19..).unwrap_or_default();
        let (sounds, pairs, places) = match head[10] {
            _ if head[0] > 15 => return Err("it is newer than anybody knows".into()),
            0 if matches!(channels, 1 | 2) => (1, channels - 1, vec![0, 1]),
            1 if matches!(channels, 1..=8) => {
                let [sounds, pairs, places @ ..] = more else {
                    return Err(cut.into());
                };
                let places = places.get(..channels).ok_or(cut)?;
                let places = places.iter().map(|place| usize::from(*place));
                (usize::from(*sounds), usize::from(*pairs), places.collect())
            }
            0 | 1 => {
                return Err(format!(
                    "it has {channels} channels, and only 1 to 8 can be used"
                ));
            }
            _ => return Err("nobody can say from where its channels are heard".into()),
        };
        let is_known = |place: &usize| *place < sounds + pairs || *place == 255;
        if sounds == 0
            || pairs > sounds
            || sounds + pairs > 255
            || !places[..channels].iter().all(is_known)
        {
            return Err(cut.into());
        }
        Ok(Self {
            channels,
            skip: i64::from(u16::from_le_bytes([head[2], head[3]])),
            louder: i16::from_le_bytes([head[8], head[9]]),
            sounds,
            pairs,
            places,
        })
    }
}

impl Says {
    fn new(byte: u8) -> Self {
        let size = usize::from(byte >> 3 & 3);
        let width = usize::from(byte >> 5 & 3);
        let is_wide = byte & 0x10 != 0;
        let (kind, len, end) = if byte & 0x80 != 0 {
            (Kind::Music, EDGE << size, [13, 17, 19, 21][width])
        } else if width == 3 {
            (Kind::Both, 480 << (size & 1), if is_wide { 21 } else { 19 })
        } else {
            let len = if size == 3 { 2880 } else { 480 << size };
            (Kind::Voice, len, [13, 17, 17][width])
        };
        Self {
            kind,
            len,
            khz: if kind == Kind::Voice {
                8 + 4 * width
            } else {
                16
            },
            end,
            channels: 1 + usize::from(byte >> 2 & 1),
        }
    }
}

/// How long a frame is that says so itself, and what comes after that.
fn length(bytes: &[u8]) -> Option<(usize, &[u8])> {
    match bytes {
        [len, rest @ ..] if *len < 252 => Some((usize::from(*len), rest)),
        [len, more, rest @ ..] => Some((usize::from(*len) + 4 * usize::from(*more), rest)),
        _ => None,
    }
}

/// The frames of a packet without its first byte, and what comes after it when there is another
/// packet in the same one.
fn frames(first: u8, bytes: &[u8], is_last: bool) -> Option<(Vec<&[u8]>, &[u8])> {
    let mut rest = bytes;
    let mut padding = 0;
    let (count, are_same) = match first & 3 {
        0 => (1, true),
        1 => (2, true),
        2 => (2, false),
        _ => {
            let (how, after) = rest.split_first()?;
            rest = after;
            if how & 0x40 != 0 {
                loop {
                    let (more, after) = rest.split_first()?;
                    rest = after;
                    padding += usize::from(*more).min(254);
                    if *more < 255 {
                        break;
                    }
                }
            }
            (usize::from(how & 0x3f), how & 0x80 == 0)
        }
    };
    if count == 0 || count * Says::new(first).len > MOST {
        return None;
    }
    let mut lens = Vec::with_capacity(count);
    if !are_same {
        for _ in 1..count {
            let (len, after) = length(rest)?;
            lens.push(len);
            rest = after;
        }
    }
    if is_last {
        let used: usize = lens.iter().sum();
        let left = rest.len().checked_sub(padding + used)?;
        rest = &rest[..used + left];
        if are_same && left % count != 0 {
            return None;
        }
        lens.resize(count, if are_same { left / count } else { left });
    } else {
        let (len, after) = length(rest)?;
        rest = after;
        lens.resize(count, len);
    }
    let mut all = Vec::with_capacity(count);
    for len in lens {
        let (frame, after) = rest.split_at_checked(len).filter(|_| len <= 1275)?;
        all.push(frame);
        rest = after;
    }
    Some((all, rest.get(padding..).unwrap_or_default()))
}

/// How many samples a packet has for each channel. One that is damaged has none.
#[must_use]
pub fn count(packet: &[u8]) -> usize {
    let Some((first, rest)) = packet.split_first() else {
        return 0;
    };
    let count = match first & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => usize::from(rest.first().copied().unwrap_or(0) & 0x3f),
    };
    let all = count * Says::new(*first).len;
    if all > MOST { 0 } else { all }
}

impl Opus {
    pub fn new(head: Head) -> Self {
        let sound = |i: usize| {
            let channels = if i < head.pairs { 2 } else { 1 };
            Sound {
                channels,
                music: Music::new(channels),
                voice: Voice::new(),
                last: None,
                had_more: false,
            }
        };
        Self {
            shapes: Shapes::new(),
            sounds: (0..head.sounds).map(sound).collect(),
            by: pow(10.0, f64::from(head.louder) / 5120.0),
            head,
        }
    }

    /// Reads the next packet and writes all channels of a moment beside each other. What is
    /// damaged fades away.
    pub fn next(&mut self, packet: &[u8], to: &mut [f32]) {
        let channels = self.head.channels;
        let len = to.len() / channels;
        if len == 0 {
            return;
        }
        let mut rest = packet;
        for i in 0..self.sounds.len() {
            let is_last = i + 1 == self.sounds.len();
            let found = rest.split_first().and_then(|(first, bytes)| {
                let (frames, after) = frames(*first, bytes, is_last)?;
                Some((Says::new(*first), frames, after))
            });
            let sound = &mut self.sounds[i];
            let mut all = Vec::with_capacity(len * sound.channels);
            if let Some((says, frames, after)) = found {
                for frame in frames {
                    all.extend(sound.next(&self.shapes, says, frame));
                }
                rest = after;
            } else {
                all = sound.lost(&self.shapes, len);
                rest = &[];
            }
            for (channel, place) in PLACES[channels].iter().zip(&self.head.places) {
                let pairs = 2 * self.head.pairs;
                let (whose, side) = if *place < pairs {
                    (place / 2, place % 2)
                } else {
                    (place.wrapping_sub(self.head.pairs), 0)
                };
                if whose != i {
                    continue;
                }
                let line = all.iter().skip(side).step_by(sound.channels);
                for (to, x) in to[*channel..].iter_mut().step_by(channels).zip(line) {
                    *to = (x * self.by) as f32;
                }
            }
        }
    }
}

impl Sound {
    /// Reads a frame.
    fn next(&mut self, shapes: &Shapes, says: Says, bytes: &[u8]) -> Vec<f64> {
        /// The length of a frame of 5 ms, which is what helps from one kind to another.
        const SHORT: usize = 2 * EDGE;
        if bytes.len() <= 1 {
            return self.lost(shapes, says.len);
        }
        let Says { kind, len, end, .. } = says;
        let channels = self.channels;
        let mut from = Range::new(bytes);
        let last = self.last;
        let is_music = kind == Kind::Music;
        let was_music = last == Some(Kind::Music);
        let changes = last.is_some() && is_music != was_music && !(is_music && self.had_more);
        // What the last kind sounds like for a moment more.
        let mut fades = Vec::new();
        if changes && is_music {
            fades = self.lost(shapes, SHORT);
        }
        let mut voice = Vec::new();
        if !is_music {
            if was_music {
                self.voice = Voice::new();
            }
            let ms = len / 48;
            voice = (self.voice).next(&mut from, says.khz, ms, says.channels, channels);
        }
        // Whether there is a frame of music more, before this one or after it.
        let (mut comes_before, mut more) = (false, None);
        let is_both = kind == Kind::Both;
        if !is_music && from.used() + 17 + 20 * i32::from(is_both) <= from.bits() {
            let is_there = !is_both || from.is(12);
            if is_there {
                comes_before = from.is(1);
                let whole = from.bits() / 8;
                let many = if is_both {
                    from.even(256) as i32 + 2
                } else {
                    whole - (from.used() + 7) / 8
                };
                if (whole - many) * 8 < from.used() {
                    from.cut(whole as usize);
                } else {
                    more = Some(from.cut(many as usize));
                }
            }
        }
        if changes && !is_music && more.is_none() {
            fades = self.lost(shapes, SHORT);
        }
        let extra = |music: &mut Music, bytes| {
            music.next(shapes, &mut Range::new(bytes), says.channels, 0..end, 1)
        };
        let mut before = Vec::new();
        if let Some(more) = more.filter(|_| comes_before) {
            before = extra(&mut self.music, more);
        }
        let mut all;
        if kind == Kind::Voice {
            all = vec![0.0; len * channels];
            if last == Some(Kind::Both) && (before.is_empty() || !self.had_more) {
                // The end of the high tones that were there.
                let silent = &mut Range::new(&[0xff; 2]);
                let ends = (self.music).next(shapes, silent, says.channels, 0..end, 0);
                all[..ends.len()].copy_from_slice(&ends);
            }
        } else {
            if last.is_some() && last != Some(kind) && !self.had_more {
                self.music = Music::new(channels);
            }
            let bands = if is_both { 17..end } else { 0..end };
            let longer = (len / EDGE).ilog2() as usize;
            all = (self.music).next(shapes, &mut from, says.channels, bands, longer);
        }
        for (x, voice) in all.iter_mut().zip(voice) {
            *x += f64::from(voice) / 32768.0;
        }
        let edge = EDGE * channels;
        if let Some(more) = more.filter(|_| !comes_before) {
            self.music = Music::new(channels);
            let mut after = extra(&mut self.music, more).split_off(edge);
            let end = all.len() - edge;
            shapes.fade(&all[end..], &mut after, channels);
            all[end..].copy_from_slice(&after);
        }
        for first in [before, fades] {
            if first.is_empty() {
                continue;
            }
            if len < SHORT {
                shapes.fade(&first, &mut all, channels);
            } else {
                all[..edge].copy_from_slice(&first[..edge]);
                shapes.fade(&first[edge..], &mut all[edge..], channels);
            }
        }
        self.last = Some(kind);
        self.had_more = more.is_some() && !comes_before;
        all
    }

    /// Lets the last frame fade away for so many samples.
    fn lost(&mut self, shapes: &Shapes, len: usize) -> Vec<f64> {
        self.had_more = false;
        let len = len.next_multiple_of(EDGE);
        let mut all = Vec::with_capacity(len * self.channels);
        let kind = self.last;
        if matches!(kind, Some(Kind::Both | Kind::Music)) {
            all = self
                .music
                .lost(shapes, (len / EDGE).min(8).ilog2() as usize);
        }
        all.resize(len * self.channels, 0.0);
        if matches!(kind, Some(Kind::Both | Kind::Voice)) {
            let ms = if len <= 480 { 10 } else { len / 48 };
            let voice = self.voice.lost(ms, self.channels);
            for (x, voice) in all.iter_mut().zip(voice) {
                *x += f64::from(voice) / 32768.0;
            }
        }
        all
    }
}

#[cfg(test)]
mod tests;
