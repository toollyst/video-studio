//! Sounds: mixes those of a film, and reads and writes them as files.
//!
//! Nothing here knows projects, disks or loudspeakers. The same sounds always become the same
//! numbers, to the last bit and on every system.

mod flac;
mod mix;
mod mp3;
#[cfg(test)]
mod packet_tests;
mod packets;
mod rate;
#[cfg(test)]
mod rate_tests;
#[cfg(test)]
mod tests;
mod wav;

pub use mix::{Mixer, Opened};
pub use packets::{Format, Reading, Sound, is_sound};
pub use rate::Rate;
pub use wav::{Depth, wav_head, write_samples};
