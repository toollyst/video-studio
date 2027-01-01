//! Finished pictures as files, and back: a PNG for one, a film for many. And the pictures that
//! somebody brings along.
//!
//! Nothing here knows projects or graphics cards: a picture is rows of bytes.

#[cfg(feature = "av1")]
mod av1;
mod codec;
mod encoder;
mod exr;
mod hdr;
mod jpeg;
#[cfg(test)]
mod light_tests;
mod mp4;
mod orientation;
mod parts;
mod photo;
mod picture_file;
mod png;
mod yuv;

#[cfg(feature = "av1")]
pub use crate::av1::Av1;
pub use crate::codec::Codec;
pub use crate::encoder::{Encoder, Piece, Source};
pub use crate::mp4::{
    Color, Mp4Head, Mp4Sound, Mp4Writer, SoundTrack, Tape, Track, look_again, read_mp4_head,
};
pub use crate::orientation::upright;
pub use crate::parts::Parts;
pub use crate::photo::{PhotoFormat, PhotoWriter};
pub use crate::picture_file::{
    AboutPicture, LONGEST_SIDE, Marks, NoPicture, PictureFormat, Points, about_picture,
    read_picture,
};
pub use crate::png::{PngWriter, read_png};
pub use crate::yuv::{Yuv, from_rgba};
