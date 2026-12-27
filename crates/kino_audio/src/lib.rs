//! Sounds: mixes those of a film, and reads and writes them as files.
//!
//! Nothing here knows projects, disks or loudspeakers. The same sounds always become the same
//! numbers, to the last bit and on every system.

mod mix;
#[cfg(test)]
mod tests;
mod wav;

pub use mix::{Mixer, Opened};
pub use wav::{Depth, Wav, is_wav, wav_head, write_samples};
