use std::io::{Read, Seek, SeekFrom};

use super::{Color, Track};

/// What the head of a film says about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mp4Head {
    /// How many points a picture has from left to right.
    pub width: u32,
    /// How many points a picture has from top to bottom.
    pub height: u32,
    /// How many steps of time are in a second.
    pub timescale: u32,
    /// How many steps the film is long.
    pub duration: u64,
    /// How many pictures it has.
    pub frames: u64,
    /// Which pictures can be decoded without the ones before them. The first one is 1.
    pub keys: Vec<u32>,
    /// What the numbers in the pictures mean, if it says so.
    pub color: Option<Color>,
    /// Where each piece is in the file and how large it is.
    pub samples: Vec<(u64, u32)>,
}

/// Reads the head of a film as [`super::Mp4Writer`] writes it, and leaves the pictures alone.
///
/// # Errors
/// When it is damaged, not whole, or another sort of MP4.
pub fn read_mp4_head(mut from: impl Read + Seek) -> Result<Mp4Head, String> {
    let length = from.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
    let mut at = 0;
    while at < length {
        let mut head = [0; 16];
        let there = (length - at).min(16) as usize;
        from.seek(SeekFrom::Start(at)).map_err(|e| e.to_string())?;
        let read = from.read_exact(&mut head[..there]);
        read.map_err(|e| e.to_string())?;
        let mut rest = Bytes(&head[..there]);
        let (short, name) = (rest.u32()?, rest.take(4)?);
        let (size, begins) = match short {
            1 => (rest.u64()?, 16),
            short => (u64::from(short), 8),
        };
        if size < begins || size > length - at {
            return Err(format!("the part at {at} does not end in the file"));
        }
        if name == b"moov" {
            // Not more than the file has.
            let mut moov = vec![0; (size - begins) as usize];
            from.seek(SeekFrom::Start(at + begins))
                .and_then(|_| from.read_exact(&mut moov))
                .map_err(|e| e.to_string())?;
            return head_in(Bytes(&moov));
        }
        at += size;
    }
    Err("there is no head in it".into())
}

/// Whether a film says of itself what was put into it. Gives what it says.
///
/// # Errors
/// When it does not, with both.
pub fn look_again(
    mut film: impl Read + Seek,
    track: &Track,
    frames: u64,
) -> Result<Mp4Head, String> {
    let length = film.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
    let head = read_mp4_head(film)?;
    let (scale, step) = track.rate;
    let end = head.samples.last();
    let end = end.map_or(length, |(at, size)| at + u64::from(*size));
    let is = [head.frames, head.duration, head.timescale.into(), end];
    let expected = [frames, frames * u64::from(step), scale.into(), length];
    let is = (is, [head.width, head.height], head.color);
    let expected = (expected, [track.width, track.height], Some(track.color));
    if is == expected {
        return Ok(head);
    }
    let what = "how many pictures, steps, steps in a second and bytes, which size and colours";
    Err(format!("{what}: it says {is:?} instead of {expected:?}"))
}

fn head_in(moov: Bytes) -> Result<Mp4Head, String> {
    let mdia = moov.find(b"trak")?.find(b"mdia")?;
    let stbl = mdia.find(b"minf")?.find(b"stbl")?;

    let mut mdhd = mdia.find(b"mdhd")?;
    if mdhd.u32()? != 0x0100_0000 {
        return Err("its times are not in 64 bits".into());
    }
    mdhd.take(16)?;
    let (timescale, duration) = (mdhd.u32()?, mdhd.u64()?);

    let mut entry = stbl.find(b"stsd")?;
    entry.take(8 + 8 + 24)?;
    let (width, height) = (entry.u16()?.into(), entry.u16()?.into());
    entry.take(50)?;
    let colr = entry.find(b"colr").ok();
    let color = match colr
        .and_then(|colr| colr.0.strip_prefix(b"nclx"))
        .map(Bytes)
    {
        Some(mut colr) => Some(Color {
            primaries: colr.u16()?,
            transfer: colr.u16()?,
            matrix: colr.u16()?,
            full_range: colr.take(1)?[0] >> 7 == 1,
        }),
        None => None,
    };

    let number = |row: &[u8]| Bytes(row).u32();
    let mut stsz = stbl.find(b"stsz")?;
    stsz.take(4)?;
    let sizes: Vec<_> = stsz.rows(4)?.map(number).collect::<Result<_, _>>()?;
    let mut frames = 0;
    for mut row in stbl.find(b"stts")?.rows(8)?.map(Bytes) {
        frames += u64::from(row.u32()?);
    }
    if frames != sizes.len() as u64 {
        let sizes = sizes.len();
        return Err(format!("{frames} pictures are seen, but {sizes} are there"));
    }
    let keys = stbl.find(b"stss")?.rows(4)?.map(number);

    // The pieces lie one after another in chunks. A row says from which chunk on there are how
    // many in each.
    let (stsc, co64) = (stbl.find(b"stsc")?, stbl.find(b"co64")?);
    let runs = stsc.rows(12)?.map(|row| {
        let mut row = Bytes(row);
        Ok((row.u32()?, row.u32()?))
    });
    let runs: Vec<_> = runs.collect::<Result<_, String>>()?;
    let (mut runs, mut per) = (runs.iter().peekable(), 0);
    let mut left = sizes.iter();
    let mut samples = Vec::with_capacity(sizes.len());
    for (chunk, row) in (1..).zip(co64.rows(8)?) {
        while let Some(run) = runs.next_if(|run| run.0 <= chunk) {
            per = run.1;
        }
        let mut at = Bytes(row).u64()?;
        for size in left.by_ref().take(per as usize) {
            samples.push((at, *size));
            let next = at.checked_add(u64::from(*size));
            at = next.ok_or("a picture is where no file reaches")?;
        }
    }
    if samples.len() != sizes.len() {
        return Err("it does not say where every picture is".into());
    }
    Ok(Mp4Head {
        width,
        height,
        timescale,
        duration,
        frames,
        keys: keys.collect::<Result<_, _>>()?,
        color,
        samples,
    })
}

/// Bytes that are read from the front.
#[derive(Clone, Copy)]
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (taken, rest) = self.0.split_at_checked(n).ok_or("it ends too early")?;
        self.0 = rest;
        Ok(taken)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let (taken, rest) = self.0.split_first_chunk().ok_or("it ends too early")?;
        self.0 = rest;
        Ok(*taken)
    }
    fn u16(&mut self) -> Result<u16, String> {
        self.array().map(u16::from_be_bytes)
    }
    fn u32(&mut self) -> Result<u32, String> {
        self.array().map(u32::from_be_bytes)
    }
    fn u64(&mut self) -> Result<u64, String> {
        self.array().map(u64::from_be_bytes)
    }

    /// What is in the first box with this name.
    fn find(mut self, name: &[u8; 4]) -> Result<Self, String> {
        while !self.0.is_empty() {
            let length = self.u32()? as usize;
            let is = self.take(4)?;
            let inside = self.take(length.checked_sub(8).ok_or("a part has no length")?)?;
            if is == name {
                return Ok(Self(inside));
            }
        }
        Err(format!("there is no {}", name.escape_ascii()))
    }

    /// The rows of a table with a version and a count before them.
    fn rows(mut self, size: usize) -> Result<std::slice::ChunksExact<'a, u8>, String> {
        self.take(4)?;
        let count = self.u32()? as usize;
        let all = count.checked_mul(size).ok_or("a table is too long")?;
        Ok(self.take(all)?.chunks_exact(size))
    }
}
