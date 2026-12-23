use std::io::{self, Read, Seek, SeekFrom, Write};

use super::boxes::{ftyp, moov, per_chunk};
use super::{Sample, Track};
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
    samples: Vec<Sample>,
    /// Where each second of pictures begins.
    chunks: Vec<u64>,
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
        let empty = moov(&track, &[], &[], &[0; DESCRIPTION])?.len() as u64;
        let chunks = frames.div_ceil(u64::from(per_chunk(&track)));
        let once = u128::from(empty) + 8 + 24 + 16 + 8;
        let room = u32::try_from(once + u128::from(frames) * 16 + u128::from(chunks) * 8);
        let room = u64::from(room.map_err(|_| "the film has too many pictures")?);
        let filled = to.write_all(&head).and_then(|()| {
            io::copy(&mut io::repeat(0).take(room), &mut to)?;
            to.write_all(&mdat(0))
        });
        filled.map_err(|e| e.to_string())?;
        Ok(Self {
            to,
            track,
            frames,
            room: [start, start + room],
            at: start + room + mdat(0).len() as u64,
            samples: Vec::new(),
            chunks: Vec::new(),
        })
    }

    /// What it is written to.
    pub fn to(&mut self) -> &mut W {
        &mut self.to
    }

    /// The next piece.
    ///
    /// # Errors
    /// When there are enough already, or it cannot be written.
    pub fn piece(&mut self, piece: &Piece) -> Result<(), String> {
        let n = self.samples.len() as u64;
        if n == self.frames {
            return Err(format!("the film was said to have {n} pictures, not more"));
        }
        let size = u32::try_from(piece.data.len()).map_err(|_| "a picture is too large")?;
        self.to.write_all(&piece.data).map_err(|e| e.to_string())?;
        if n.is_multiple_of(u64::from(per_chunk(&self.track))) {
            self.chunks.push(self.at);
        }
        self.at += u64::from(size);
        self.samples.push(Sample {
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
        let (is, said) = (self.samples.len() as u64, self.frames);
        if is != said {
            return Err(format!(
                "the film was said to have {said} pictures, not {is}"
            ));
        }
        if description.len() > DESCRIPTION {
            let is = description.len();
            return Err(format!("{is} bytes of description are too many"));
        }
        let mut front = moov(&self.track, &self.samples, &self.chunks, description)?;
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
