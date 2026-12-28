//! Films as MP4 files. `boxes` makes the parts and does not know where they go, `write` puts
//! them into a file, `read` looks at the head of it again.

mod boxes;
mod read;
mod write;

pub use read::{Mp4Head, Mp4Sound, look_again, read_mp4_head};
pub(crate) use write::DESCRIPTION;
pub use write::Mp4Writer;

/// What a film is like.
#[derive(Clone, Debug)]
pub struct Track {
    /// How many points a picture has from left to right.
    pub width: u32,
    /// How many points a picture has from top to bottom.
    pub height: u32,
    /// `(24000, 1001)` is 24000 pictures in 1001 seconds.
    pub rate: (u32, u32),
    /// The names of two boxes: the one that says how the pieces are encoded and the one with the
    /// description from the encoder: see [`crate::Codec::boxes`].
    pub codec: [[u8; 4]; 2],
    /// What the numbers in the pictures mean.
    pub color: Color,
    /// What is heard with them, if anything is.
    pub sound: Option<SoundTrack>,
    /// What they are called, if it says so.
    pub tape: Option<Tape>,
    /// What the film is called. That can be nothing.
    pub title: String,
}

/// The timecode of a film, part after part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tape {
    /// How many names a second has.
    pub names: u8,
    /// Whether some of them are left out, so that they stay with the clock.
    pub drop: bool,
    /// How many pictures each part has, and which one since midnight its first one is.
    pub parts: Vec<(u32, i32)>,
}

impl Tape {
    /// From one list of numbers: how many names a second has, 1 with drop frame, and then the two
    /// of every part.
    #[must_use]
    pub fn read(all: &[i32]) -> Option<Self> {
        let ([names, drop], parts) = all.split_first_chunk()?;
        let parts = parts.as_chunks().0.iter();
        Some(Self {
            names: u8::try_from(*names).ok()?,
            drop: *drop == 1,
            parts: parts
                .map(|[frames, first]| (frames.unsigned_abs(), *first))
                .collect(),
        })
    }
}

/// The sound of a film, as packets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SoundTrack {
    /// How many samples a second has.
    pub rate: u32,
    /// How many of them there are for one moment.
    pub channels: u16,
    /// How many moments are in a packet.
    pub packet: u32,
    /// How many moments a player leaves out at the beginning: with AAC the first packet is only
    /// there for the second one.
    pub before: u32,
    /// How many moments are heard.
    pub samples: u64,
    /// Whether the packets are FLAC and not AAC.
    pub is_flac: bool,
    /// What a player has to know before the first packet: the `AudioSpecificConfig` of AAC, or
    /// the `STREAMINFO` of FLAC.
    pub description: Vec<u8>,
}

impl SoundTrack {
    /// How many packets there are.
    #[must_use]
    pub fn packets(&self) -> u64 {
        self.duration().div_ceil(self.packet.into())
    }

    /// How many moments they are for.
    fn duration(&self) -> u64 {
        u64::from(self.before) + self.samples
    }
}

/// What the numbers in the pictures mean, in the numbers of ITU-T H.273.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    /// Which red, green and blue.
    pub primaries: u16,
    /// How a number becomes light.
    pub transfer: u16,
    /// How brightness and colour difference were made of red, green and blue.
    pub matrix: u16,
    /// Whether black is 0 and not 16.
    pub full_range: bool,
}

impl Color {
    /// The colours of a screen, kept as BT.709 brightness and colour difference.
    pub const SRGB: Self = Self {
        primaries: 1,
        transfer: 13,
        matrix: 1,
        full_range: false,
    };
}

/// What was stored so far.
#[derive(Default)]
struct Stored {
    pictures: Vec<Sample>,
    /// Where each second of pictures begins.
    seconds: Vec<u64>,
    /// How large each packet of sound is.
    packets: Vec<u32>,
    /// Where the sound for each second begins, and how many packets that is.
    sounds: Vec<(u64, u32)>,
    /// Where the numbers of the timecode are.
    tape: u64,
}

/// A piece in the file.
struct Sample {
    size: u32,
    key: bool,
    /// How many pictures later it is seen than it is stored.
    later: i64,
}
