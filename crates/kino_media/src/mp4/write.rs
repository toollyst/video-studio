use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom, Write};

use super::boxes::{ftyp, moov, per_chunk};
use super::{Sample, SoundTrack, Stored, Track};
use crate::Piece;

/// The description from the encoder is only known at the end. This much fits.
pub const DESCRIPTION: usize = 256;

/// Writes a film as MP4, piece by piece. The part that a player needs first is at the front:
/// there is room left for it, and it is filled in at the end.
pub struct Mp4Writer<W> {
    to: W,
    track: Track,
    /// How many pictures were promised.
    frames: u64,
    /// Where the room at the front begins and where it ends.
    room: [u64; 2],
    /// Where the next piece goes.
    at: u64,
    stored: Stored,
    /// The packets of sound that are not stored yet.
    waiting: VecDeque<Vec<u8>>,
}

impl<W: Write + Seek> Mp4Writer<W> {
    /// A film with this many pictures, from the beginning of `to`.
    ///
    /// # Errors
    /// When there are too many or they are too large for a film, or `to` cannot be written to.
    pub fn new(mut to: W, track: Track, frames: u64) -> Result<Self, String> {
        if track.rate.0 == 0 || track.rate.1 == 0 {
            return Err("a film needs a frame rate".into());
        }
        let head = ftyp(&track)?;
        let start = head.len() as u64;
        // The most that can be needed. Every picture: a row of 8 bytes in `ctts`, 4 in `stss`
        // and 4 in `stsz`. Once: a row in `stts`, two in `stsc`, the beginning of `ctts`, and
        // the beginning of the empty box that fills what is left.
        let empty = moov(&track, &Stored::default(), &[0; DESCRIPTION])?.len() as u64;
        let chunks = frames.div_ceil(u64::from(per_chunk(&track)));
        let mut all = u128::from(empty) + 8 + 24 + 16 + 8;
        all += u128::from(frames) * 16 + u128::from(chunks) * 8;
        if let Some(sound) = &track.sound {
            // Every packet: 4 in `stsz`. Every second, and what is left at the end: a row of 12
            // in `stsc` and 8 in `co64`. Once: two rows in `stts`.
            all += u128::from(sound.packets()) * 4 + u128::from(chunks + 1) * 20 + 16;
        }
        let room = u32::try_from(all);
        let room = u64::from(room.map_err(|_| "the film has too many pictures")?);
        let tape = track.tape.iter().flat_map(|tape| &tape.parts);
        let tape: Vec<u8> = tape.flat_map(|(_, first)| first.to_be_bytes()).collect();
        let filled = to.write_all(&head).and_then(|()| {
            io::copy(&mut io::repeat(0).take(room), &mut to)?;
            to.write_all(&mdat(0))?;
            to.write_all(&tape)
        });
        filled.map_err(|e| e.to_string())?;
        let at = start + room + mdat(0).len() as u64;
        Ok(Self {
            to,
            track,
            frames,
            room: [start, start + room],
            at: at + tape.len() as u64,
            stored: Stored {
                tape: at,
                ..Stored::default()
            },
            waiting: VecDeque::new(),
        })
    }

    /// What it is written to.
    pub fn to(&mut self) -> &mut W {
        &mut self.to
    }

    /// Whether more packets of [`sound`](Self::sound) have to come before the picture that is
    /// stored as this one, from 0 on. What is heard in a second lies in front of its pictures.
    #[must_use]
    pub fn needs_sound(&self, picture: u64) -> bool {
        let is = self.stored.packets.len() + self.waiting.len();
        (is as u64) < self.until(picture / u64::from(per_chunk(&self.track)))
    }

    /// How many packets there are until the end of this second.
    fn until(&self, second: u64) -> u64 {
        let Some(sound) = &self.track.sound else {
            return 0;
        };
        let (scale, step) = self.track.rate;
        let end = u128::from(second + 1) * u128::from(per_chunk(&self.track));
        let samples = end * u128::from(step) * u128::from(sound.rate) / u128::from(scale);
        let packets = samples / u128::from(sound.packet) + 2;
        packets.min(u128::from(sound.packets())) as u64
    }

    /// The next packets of its sound. They are kept until their second is stored.
    ///
    /// # Errors
    /// When there are enough already.
    pub fn sound(&mut self, packets: impl IntoIterator<Item = Vec<u8>>) -> Result<(), String> {
        self.waiting.extend(packets);
        let is = (self.stored.packets.len() + self.waiting.len()) as u64;
        let said = self.track.sound.as_ref().map_or(0, SoundTrack::packets);
        if is > said {
            return Err(format!(
                "the film was said to have {said} packets of sound, not {is}"
            ));
        }
        Ok(())
    }

    /// Stores the sound until there are so many packets.
    fn store_sound(&mut self, until: u64) -> Result<(), String> {
        let is = self.stored.packets.len();
        let many = (until as usize).saturating_sub(is);
        if many > self.waiting.len() {
            return Err("some of the sound is missing".into());
        }
        if many == 0 {
            return Ok(());
        }
        self.stored.sounds.push((self.at, many as u32));
        for _ in 0..many {
            let packet = self.waiting.pop_front().unwrap_or_default();
            self.to.write_all(&packet).map_err(|e| e.to_string())?;
            self.at += packet.len() as u64;
            self.stored.packets.push(packet.len() as u32);
        }
        Ok(())
    }

    /// The next piece.
    ///
    /// # Errors
    /// When there are enough already, the sound for it is not there yet, or it cannot be written.
    pub fn piece(&mut self, piece: &Piece) -> Result<(), String> {
        let n = self.stored.pictures.len() as u64;
        if n == self.frames {
            return Err(format!("the film was said to have {n} pictures, not more"));
        }
        let size = u32::try_from(piece.data.len()).map_err(|_| "a picture is too large")?;
        let per = u64::from(per_chunk(&self.track));
        if n.is_multiple_of(per) {
            self.store_sound(self.until(n / per))?;
            self.stored.seconds.push(self.at);
        }
        self.to.write_all(&piece.data).map_err(|e| e.to_string())?;
        self.at += u64::from(size);
        self.stored.pictures.push(Sample {
            size,
            key: piece.key,
            later: piece.number.cast_signed() - n.cast_signed(),
        });
        Ok(())
    }

    /// Writes the front and gives back what it was written to. The `description` is the one of
    /// the encoder, after its last piece.
    ///
    /// # Errors
    /// When pieces are missing, or it cannot be written.
    pub fn finish(mut self, description: &[u8]) -> Result<W, String> {
        let (is, said) = (self.stored.pictures.len() as u64, self.frames);
        if is != said {
            return Err(format!(
                "the film was said to have {said} pictures, not {is}"
            ));
        }
        if description.len() > DESCRIPTION {
            let is = description.len();
            return Err(format!("{is} bytes of description are too many"));
        }
        self.store_sound(self.track.sound.as_ref().map_or(0, SoundTrack::packets))?;
        let mut front = moov(&self.track, &self.stored, description)?;
        let [start, end] = self.room;
        // The rest of the room is an empty box. What is in it is zero already.
        let left = (end - start) as u32 - front.len() as u32;
        front.extend(left.to_be_bytes());
        front.extend(b"free");
        let mut put = |at, bytes: &[u8]| {
            self.to.seek(SeekFrom::Start(at))?;
            self.to.write_all(bytes)
        };
        put(start, &front)
            .and_then(|()| put(end, &mdat(self.at - end)))
            .and_then(|()| self.to.flush())
            .map_err(|e| e.to_string())?;
        Ok(self.to)
    }
}

/// The beginning of the box with the pieces, which is this long. It always says so in 64 bits.
fn mdat(length: u64) -> [u8; 16] {
    let mut head = *b"\0\0\0\x01mdat\0\0\0\0\0\0\0\0";
    head[8..].copy_from_slice(&length.to_be_bytes());
    head
}
