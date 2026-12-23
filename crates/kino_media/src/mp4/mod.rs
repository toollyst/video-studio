//! Films as MP4 files. `boxes` makes the parts and does not know where they go, `write` puts
//! them into a file, `read` looks at the head of it again.

mod boxes;
mod read;
mod write;

pub use read::{Mp4Head, look_again, read_mp4_head};
pub(crate) use write::DESCRIPTION;
pub use write::Mp4Writer;

/// What a film is like.
#[derive(Clone, Copy, Debug)]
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

/// A piece in the file.
struct Sample {
    size: u32,
    key: bool,
    /// How many pictures later it is seen than it is stored.
    later: i64,
}
