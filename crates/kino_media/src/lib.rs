//! Finished pictures as files, and back.
//!
//! Nothing here knows projects or graphics cards: a picture is rows of bytes.

mod png;

pub use crate::png::{PngWriter, read_png};
