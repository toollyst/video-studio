use std::io::{self, Read, Seek, SeekFrom, Write};

/// A file that is given away while it is written, so that it never has to be in the memory as a
/// whole. Only its head stays, because that is filled in at the end.
#[derive(Default)]
pub struct Parts {
    head: Vec<u8>,
    /// Whether the head has all of its bytes.
    begun: bool,
    /// What comes behind the head and was not given away yet.
    rest: Vec<u8>,
    given: u64,
    at: u64,
}

impl Parts {
    /// What was written so far is the head. Everything behind it can be given away.
    pub fn begin(&mut self) {
        self.begun = true;
    }

    /// How many bytes can be given away now.
    #[must_use]
    pub fn ready(&self) -> usize {
        self.rest.len()
    }

    /// Gives them away. They follow those of the last time.
    pub fn take(&mut self) -> Vec<u8> {
        self.given += self.rest.len() as u64;
        std::mem::take(&mut self.rest)
    }

    /// The head, and what is left behind it.
    #[must_use]
    pub fn finish(self) -> (Vec<u8>, Vec<u8>) {
        (self.head, self.rest)
    }

    fn end(&self) -> u64 {
        (self.head.len() + self.rest.len()) as u64 + self.given
    }

    /// The part of the head that begins here.
    fn here(&mut self, length: usize) -> io::Result<&mut [u8]> {
        let from = usize::try_from(self.at).ok();
        let here = from.and_then(|from| self.head.get_mut(from..from.checked_add(length)?));
        here.ok_or_else(|| io::Error::other("this part of the file was given away"))
    }
}

impl Write for Parts {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.at < self.end() {
            self.here(bytes.len())?.copy_from_slice(bytes);
        } else if self.begun {
            self.rest.extend_from_slice(bytes);
        } else {
            self.head.extend_from_slice(bytes);
        }
        self.at += bytes.len() as u64;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for Parts {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        let left = self.end().saturating_sub(self.at);
        let length = usize::try_from(left).unwrap_or(usize::MAX).min(to.len());
        to[..length].copy_from_slice(self.here(length)?);
        self.at += length as u64;
        Ok(length)
    }
}

impl Seek for Parts {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let to = match to {
            SeekFrom::Start(at) => Some(at),
            SeekFrom::End(more) => self.end().checked_add_signed(more),
            SeekFrom::Current(more) => self.at.checked_add_signed(more),
        };
        let to = to.filter(|to| *to <= self.end());
        self.at = to.ok_or_else(|| io::Error::other("this is not in the file"))?;
        Ok(self.at)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::{Codec, Color, Mp4Writer, Piece, Track, look_again};

    #[test]
    fn a_film_that_is_given_away_is_the_same_file() {
        let track = Track {
            width: 64,
            height: 36,
            rate: (24, 1),
            codec: Codec::H264.boxes(),
            color: Color::SRGB,
            sound: None,
            tape: None,
            title: String::new(),
        };
        let mut whole = Mp4Writer::new(Cursor::new(Vec::new()), track.clone(), 200).unwrap();
        let mut parts = Mp4Writer::new(Parts::default(), track.clone(), 200).unwrap();
        parts.to().begin();
        let mut given = Vec::new();
        for number in 0..200 {
            let piece = Piece {
                number,
                key: number % 48 == 0,
                data: vec![number as u8; 1000 + number as usize],
            };
            whole.piece(&piece).unwrap();
            parts.piece(&piece).unwrap();
            if parts.to().ready() > 10_000 {
                given.extend(parts.to().take());
                assert_eq!(parts.to().ready(), 0);
            }
        }
        assert!(given.len() > 200_000);
        let whole = whole.finish(&[1; 40]).unwrap().into_inner();
        let mut parts = parts.finish(&[1; 40]).unwrap();
        let head = look_again(&mut parts, &track, 200).unwrap();
        assert_eq!((head.frames, head.duration), (200, 200));
        assert!(look_again(&mut parts, &track, 199).is_err());

        // What is gone cannot be read or changed any more.
        let start = parts.head.len() as u64;
        parts.seek(SeekFrom::Start(start)).unwrap();
        assert!(parts.write(&[0]).is_err() && parts.read(&mut [0]).is_err());
        assert!(parts.seek(SeekFrom::End(1)).is_err());
        let (head, rest) = parts.finish();
        assert!([head, given, rest].concat() == whole);
    }
}
