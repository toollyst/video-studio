//! MP3: where its frames are, and how much of them belongs to the sound.

use nanomp3::{Decoder, MAX_SAMPLES_PER_FRAME, VbrTag, frames, strip_tags};

use crate::packets::{About, Found, Packet};

/// So many samples later than they went in they come out of everything that reads such a file.
const LATE: i64 = 529;
/// Where the encoder of Fraunhofer writes how long the file is, in a frame without any sound.
const OTHER_TAG: std::ops::Range<usize> = 36..40;

/// Finds all frames of a file, or `None` when it is something else.
pub fn find(bytes: &[u8]) -> Option<Result<Found, String>> {
    let mut all: Vec<Packet> = Vec::new();
    let (mut about, mut tag, mut size) = (None, None, 0);
    let mut first = 0;
    for frame in frames(bytes) {
        size += frame.data.len();
        let is = About {
            channels: usize::from(frame.channels.num()),
            rate: frame.sample_rate,
            bits: 0,
        };
        if about.is_none() {
            if frame.layer != 3 {
                let say = format!("it is MP{}, and only MP3 can be read", frame.layer);
                return Some(Err(say));
            }
            if frame.bitrate_kbps == 0 {
                return Some(Err("it is an MP3 of a kind that cannot be read yet".into()));
            }
            about = Some(is);
            // The first frame can say something about the others, and has no sound then.
            tag = VbrTag::parse(frame.data);
            if tag.is_some() || frame.data.get(OTHER_TAG) == Some(b"VBRI") {
                continue;
            }
        }
        if frame.layer != 3 || about.is_none_or(|about| about.rate != is.rate) {
            continue;
        }
        all.push(Packet {
            at: frame.offset,
            len: frame.data.len(),
            first,
            count: frame.samples,
        });
        first += frame.samples as i64;
    }
    // Something else can look like some frames, but not for most of it.
    let about = about.filter(|_| size > strip_tags(bytes).len() / 2)?;
    let (before, after) = tag
        .and_then(|tag| tag.encoder_delay_padding)
        .unwrap_or((0, 0));
    let skip = LATE + i64::from(before);
    // Of a file that was cut off nothing at the end is too much.
    let is_whole = tag.is_some_and(|tag| tag.frames == u32::try_from(all.len()).ok());
    let after = if is_whole { i64::from(after) } else { 0 };
    for packet in &mut all {
        packet.first -= skip;
    }
    let frames = first - skip - (after - LATE).max(0);
    Some(Ok(Found {
        about,
        packets: all,
        frames: frames.max(0),
    }))
}

/// What goes on from one frame to the next.
pub struct Mp3 {
    decoder: Decoder,
    samples: Vec<f32>,
}

impl Mp3 {
    pub fn new() -> Self {
        Self {
            decoder: Decoder::new(),
            samples: vec![0.0; MAX_SAMPLES_PER_FRAME],
        }
    }

    /// One frame with so many channels. What cannot be read of it is silent.
    pub fn next(&mut self, frame: &[u8], channels: usize, to: &mut [f32]) {
        let (_, said) = self.decoder.decode(frame, &mut self.samples);
        let Ok(said) = said else {
            return;
        };
        let has = usize::from(said.channels.num());
        for (to, from) in to
            .chunks_exact_mut(channels)
            .zip(self.samples.chunks_exact(has))
            .take(said.samples_produced)
        {
            for (channel, to) in to.iter_mut().enumerate() {
                *to = from[channel.min(has - 1)];
            }
        }
    }
}
