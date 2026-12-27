//! Any file of sounds, read from any place.
//!
//! Most files are made of packets, and to read one of them somebody has to know those before it.
//! So whoever reads always begins at the same places, a little before them, wherever the first
//! sample is that is asked for. That way a sample is the same to the last bit, whatever was read
//! before it.

use crate::flac::{self, Frame};
use crate::mp3::{self, Mp3};
use crate::rate::Rate;
use crate::wav::{Wav, is_wav, sane, sides_of};

/// A part of a file that is only read as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    /// Where its bytes are, and how many.
    pub at: usize,
    pub len: usize,
    /// The moment at which it begins. Before 0 there is nothing that belongs to the sound.
    pub first: i64,
    /// How many moments it has.
    pub count: usize,
}

/// What a file says about all of its packets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct About {
    pub channels: usize,
    pub rate: u32,
    pub bits: u16,
}

/// All that is in a file.
pub struct Found {
    pub about: About,
    pub packets: Vec<Packet>,
    /// How many moments belong to the sound.
    pub frames: i64,
}

/// The kinds of files that can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// The samples as they are.
    Wav,
    /// Smaller, with nothing left out.
    Flac,
    /// Much smaller, without what most people do not hear.
    Mp3,
}

impl Format {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Wav, Self::Flac, Self::Mp3];

    /// How the name of such a file ends.
    #[must_use]
    pub fn ending(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Mp3 => "mp3",
        }
    }

    /// At which packets somebody begins, and how many of those before it count too.
    fn begins(self) -> (usize, usize) {
        match self {
            // Every frame says all about itself.
            Self::Wav | Self::Flac => (1, 0),
            // A frame can use what was left over in up to nine before it, and two more are heard
            // in it.
            Self::Mp3 => (64, 12),
        }
    }
}

/// What is in a file. The samples stay where they are, and only what is needed of them is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sound {
    /// What kind of a file it is.
    pub format: Format,
    /// How many samples there are for one moment.
    pub channels: usize,
    /// How many of these there are in a second.
    pub rate: u32,
    /// How many moments there are.
    pub frames: i64,
    /// How many bits of every number count, or 0 when nobody can say that.
    pub bits: u16,
    /// Whether these have a point.
    pub float: bool,
    is: Is,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Is {
    Plain(Wav),
    Packets(Vec<Packet>),
}

/// Whether a file begins like one of sounds, also when it is one that cannot be read.
#[must_use]
pub fn is_sound(bytes: &[u8]) -> bool {
    let is_frame = matches!(bytes, [0xff, second, ..] if second & 0xe0 == 0xe0);
    let is_mp4 = bytes.get(4..11) == Some(b"ftypM4A");
    let begins = [&b"fLaC"[..], b"OggS", b"ID3"];
    is_wav(bytes) || is_frame || is_mp4 || begins.iter().any(|name| bytes.starts_with(name))
}

impl Sound {
    /// Finds out what is in a file.
    ///
    /// # Errors
    /// When it is none, or one that cannot be used. The text says why.
    pub fn of(bytes: &[u8]) -> Result<Self, String> {
        if is_wav(bytes) {
            let wav = Wav::of(bytes)?;
            return Ok(Self {
                format: Format::Wav,
                channels: wav.channels,
                rate: wav.rate,
                frames: wav.frames,
                bits: wav.bits,
                float: wav.float,
                is: Is::Plain(wav),
            });
        }
        // Names and pictures that somebody put in front of the sound.
        let begins = nanomp3::id3v2_len(bytes);
        let inside = bytes.get(begins..).unwrap_or_default();
        let (format, found) = if inside.starts_with(b"fLaC") {
            let mut found = flac::find(inside)?;
            for packet in &mut found.packets {
                packet.at += begins;
            }
            (Format::Flac, found)
        } else if inside.starts_with(b"OggS") {
            return Err("it is an Ogg file, and these cannot be read yet".into());
        } else if inside.get(4..8) == Some(b"ftyp") {
            return Err("it is an MP4 or M4A file, and these cannot be read yet".into());
        } else {
            let none = "it is no sound that can be read: WAV, FLAC and MP3 can";
            (Format::Mp3, mp3::find(bytes).ok_or(none)??)
        };
        let Found {
            about,
            packets,
            frames,
        } = found;
        if frames <= 0 {
            return Err("there are no samples in it".into());
        }
        Ok(Self {
            format,
            channels: about.channels,
            rate: about.rate,
            frames,
            bits: about.bits,
            float: false,
            is: Is::Packets(packets),
        })
    }

    /// How much of each channel is heard on the left and on the right.
    #[must_use]
    pub fn sides(&self) -> Vec<[f32; 2]> {
        match &self.is {
            Is::Plain(wav) => wav.sides(),
            Is::Packets(_) => sides_of(self.channels, 0),
        }
    }

    /// How many moments at the beginning are no louder than `than`. After a minute nobody looks
    /// any further.
    #[must_use]
    pub fn silence(&self, bytes: &[u8], than: f32) -> i64 {
        const EACH: usize = 4096;
        let mut reading = Reading::new(self, bytes, None);
        let mut some = vec![0.0; EACH * self.channels];
        let most = self.frames.min(i64::from(self.rate) * 60);
        for at in (0..most).step_by(EACH) {
            reading.read(at, &mut some);
            if let Some(i) = some.iter().position(|x| x.abs() > than) {
                return (at + (i / self.channels) as i64).min(most);
            }
        }
        most
    }
}

/// Somebody who reads a file from one place on, and only seldom from another one.
pub struct Reading<'a> {
    sound: &'a Sound,
    bytes: &'a [u8],
    /// When the samples are wanted with another number of them in a second.
    rate: Option<&'a Rate>,
    /// What was read and may be needed once more, from the moment `from` on.
    held: Vec<f32>,
    from: i64,
    /// The packet that comes after it, as soon as something was read.
    next: Option<usize>,
    mp3: Option<Box<Mp3>>,
    /// All channels of what is changed, and one alone.
    all: Vec<f32>,
    line: Vec<f32>,
}

impl<'a> Reading<'a> {
    /// Reads `bytes`, in which `sound` was found.
    #[must_use]
    pub fn new(sound: &'a Sound, bytes: &'a [u8], rate: Option<&'a Rate>) -> Self {
        Self {
            sound,
            bytes,
            rate,
            held: Vec::new(),
            from: 0,
            next: None,
            mp3: None,
            all: Vec::new(),
            line: Vec::new(),
        }
    }

    /// How many moments there are.
    #[must_use]
    pub fn frames(&self) -> i64 {
        let frames = self.sound.frames;
        self.rate.map_or(frames, |rate| rate.count(frames))
    }

    /// Reads what is there from the moment `first` on, all channels of a moment beside each other.
    /// Before the beginning and after the end it is silent.
    pub fn read(&mut self, first: i64, to: &mut [f32]) {
        let Some(rate) = self.rate else {
            return self.plain(first, to);
        };
        let channels = self.sound.channels;
        let (from, many) = rate.needs(first, to.len() / channels);
        let mut all = std::mem::take(&mut self.all);
        all.resize(many * channels, 0.0);
        self.plain(from, &mut all);
        for channel in 0..channels {
            self.line.clear();
            self.line.extend(all.iter().skip(channel).step_by(channels));
            rate.change(first, &self.line, &mut to[channel..], channels);
        }
        self.all = all;
    }

    /// The same as it is in the file.
    fn plain(&mut self, first: i64, to: &mut [f32]) {
        let packets = match &self.sound.is {
            Is::Plain(wav) => return wav.read(self.bytes, first, to),
            Is::Packets(packets) => packets,
        };
        to.fill(0.0);
        let channels = self.sound.channels;
        let end = first.saturating_add((to.len() / channels) as i64);
        let (begins, end) = (first.max(0), end.min(self.sound.frames));
        if begins >= end {
            return;
        }
        let goes_on = (self.from..=self.held_to()).contains(&begins);
        let mut next = self.next.filter(|_| goes_on).unwrap_or_else(|| {
            // The one with this moment in it, or the first one after that.
            packets.partition_point(|one| one.first + one.count as i64 <= begins)
        });
        if goes_on && self.next.is_some() {
            self.held.drain(..(begins - self.from) as usize * channels);
            self.from = begins;
        } else {
            self.held.clear();
            self.mp3 = None;
            let there = packets.get(next);
            self.from = there.map_or(begins, |one| one.first.min(begins));
        }
        while self.held_to() < end {
            let Some(packet) = packets.get(next) else {
                break;
            };
            // Whatever is missing between two of them is silent.
            let hole = packet.first.min(end) - self.held_to();
            if hole > 0 {
                let len = self.held.len() + hole as usize * channels;
                self.held.resize(len, 0.0);
            } else {
                self.packet(packets, next);
                next += 1;
            }
        }
        self.next = Some(next);
        let there = &self.held[(begins - self.from) as usize * channels..];
        let [skip, end] = [begins, end].map(|at| (at - first) as usize * channels);
        for (to, x) in to[skip..end].iter_mut().zip(there) {
            *to = *x;
        }
    }

    /// The moment after the last one that is held.
    fn held_to(&self) -> i64 {
        self.from + (self.held.len() / self.sound.channels) as i64
    }

    /// Reads this packet and holds what is in it.
    fn packet(&mut self, packets: &[Packet], which: usize) {
        let (every, before) = self.sound.format.begins();
        let begins = which / every * every;
        if which == begins || self.mp3.is_none() {
            self.mp3 = None;
            for packet in &packets[begins.saturating_sub(before)..which] {
                self.one(packet);
            }
        }
        let samples = self.one(&packets[which]);
        self.held.extend(samples);
    }

    fn one(&mut self, packet: &Packet) -> Vec<f32> {
        let channels = self.sound.channels;
        let mut to = vec![0.0; packet.count * channels];
        let bytes = self.bytes.get(packet.at..packet.at + packet.len);
        let bytes = bytes.unwrap_or_default();
        if self.sound.format == Format::Mp3 {
            let mp3 = self.mp3.get_or_insert_with(|| Box::new(Mp3::new()));
            mp3.next(bytes, channels, &mut to);
            to.iter_mut().for_each(|x| *x = sane(*x));
        } else {
            let about = About {
                channels,
                rate: self.sound.rate,
                bits: self.sound.bits,
            };
            if let Some(frame) = Frame::read(bytes, about) {
                frame.write(&mut to);
            }
        }
        to
    }
}
