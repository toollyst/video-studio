//! Sounds: mixes those of a film, and reads and writes them as files.
//!
//! Nothing here knows projects, disks or loudspeakers. The same sounds always become the same
//! numbers, to the last bit and on every system.

mod aac;
mod aac_write;
#[cfg(test)]
mod aac_write_tests;
mod bits;
mod codes;
mod flac;
mod flac_write;
#[cfg(test)]
mod flac_write_tests;
mod low_bits;
mod mix;
mod mp3;
mod mp4;
mod ogg;
mod opus;
#[cfg(test)]
mod packet_tests;
mod packets;
mod rate;
#[cfg(test)]
mod rate_tests;
#[cfg(test)]
mod tests;
mod vorbis;
mod wav;
mod waves;

pub use aac_write::{AacWriter, PACKET, Quality, aac_description};
pub use flac_write::FlacWriter;
pub use mix::{Mixer, Opened};
pub use packets::{Format, Reading, Sound, is_sound};
pub use rate::Rate;
pub use wav::{Depth, wav_head, write_samples};
