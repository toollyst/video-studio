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
    /// What is heard with it, if anything is.
    pub sound: Option<Mp4Sound>,
}

/// What the head of a film says about its sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mp4Sound {
    /// How many samples a second has.
    pub rate: u32,
    /// How many samples there are in all packets.
    pub duration: u64,
    /// How many of them are left out at the beginning.
    pub skipped: u64,
    /// How long it is heard, in the steps of the film.
    pub length: u64,
    /// Where each packet is in the file and how large it is.
    pub packets: Vec<(u64, u32)>,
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
    let sounds = head.sound.iter().flat_map(|sound| sound.packets.last());
    let ends = head.samples.last().into_iter().chain(sounds);
    let end = ends.map(|(at, size)| at + u64::from(*size));
    let end = end.max().unwrap_or(length);
    let is = [head.frames, head.duration, head.timescale.into(), end];
    let expected = [frames, frames * u64::from(step), scale.into(), length];
    let is = (is, [head.width, head.height], head.color);
    let expected = (expected, [track.width, track.height], Some(track.color));
    let heard = head.sound.as_ref().map(|is| {
        let (many, all) = (
            is.packets.len() as u64,
            [is.duration, is.skipped, is.length],
        );
        (is.rate, many, all)
    });
    let to_hear = track.sound.as_ref().map(|is| {
        let before = u64::from(is.before);
        let all = [is.duration(), before, frames * u64::from(step)];
        (is.rate, is.packets(), all)
    });
    if is == expected && heard == to_hear {
        return Ok(head);
    }
    if is == expected {
        return Err(format!(
            "samples in a second, packets, samples in them, before it and steps of its sound: it says {heard:?} instead of {to_hear:?}"
        ));
    }
    let what = "how many pictures, steps, steps in a second and bytes, which size and colours";
    Err(format!("{what}: it says {is:?} instead of {expected:?}"))
}

fn head_in(moov: Bytes) -> Result<Mp4Head, String> {
    let mut head = pictures_in(moov.find(b"trak")?)?;
    let is_heard = |trak: &Bytes| {
        let hdlr = trak.find(b"mdia").and_then(|mdia| mdia.find(b"hdlr"));
        hdlr.is_ok_and(|hdlr| hdlr.0.get(8..12) == Some(b"soun"))
    };
    let mut traks = moov.all(b"trak").into_iter();
    head.sound = traks.find(is_heard).map(sound_in).transpose()?;
    Ok(head)
}

/// Everything that one of several things in a film says about its pieces.
fn stbl_in(trak: Bytes) -> Result<Bytes, String> {
    trak.find(b"mdia")?.find(b"minf")?.find(b"stbl")
}

/// How many steps are in a second, and how many there are.
fn times_in(trak: Bytes) -> Result<(u32, u64), String> {
    let mut mdhd = trak.find(b"mdia")?.find(b"mdhd")?;
    if mdhd.u32()? != 0x0100_0000 {
        return Err("its times are not in 64 bits".into());
    }
    mdhd.take(16)?;
    Ok((mdhd.u32()?, mdhd.u64()?))
}

fn sound_in(trak: Bytes) -> Result<Mp4Sound, String> {
    let (rate, duration) = times_in(trak)?;
    let mut elst = trak.find(b"edts")?.find(b"elst")?;
    elst.take(8)?;
    let (length, skipped) = (elst.u64()?, elst.u64()?);
    Ok(Mp4Sound {
        rate,
        duration,
        skipped,
        length,
        packets: places_in(stbl_in(trak)?)?,
    })
}

fn pictures_in(trak: Bytes) -> Result<Mp4Head, String> {
    let stbl = stbl_in(trak)?;
    let (timescale, duration) = times_in(trak)?;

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

    let samples = places_in(stbl)?;
    let keys = stbl.find(b"stss")?.rows(4)?;
    let keys = keys.map(|row| Bytes(row).u32());
    Ok(Mp4Head {
        width,
        height,
        timescale,
        duration,
        frames: samples.len() as u64,
        keys: keys.collect::<Result<_, _>>()?,
        color,
        samples,
        sound: None,
    })
}

/// Where all pieces are, and how large they are.
fn places_in(stbl: Bytes) -> Result<Vec<(u64, u32)>, String> {
    let mut stsz = stbl.find(b"stsz")?;
    stsz.take(4)?;
    let sizes = stsz.rows(4)?.map(|row| Bytes(row).u32());
    let sizes: Vec<_> = sizes.collect::<Result<_, _>>()?;
    let mut count = 0;
    for mut row in stbl.find(b"stts")?.rows(8)?.map(Bytes) {
        count += u64::from(row.u32()?);
    }
    if count != sizes.len() as u64 {
        let sizes = sizes.len();
        return Err(format!("{count} pieces have a time, but {sizes} are there"));
    }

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
            at = next.ok_or("a piece is where no file reaches")?;
        }
    }
    if samples.len() != sizes.len() {
        return Err("it does not say where every piece is".into());
    }
    Ok(samples)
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

    /// What is in all boxes with this name, as far as they are whole.
    fn all(mut self, name: &[u8; 4]) -> Vec<Self> {
        let mut all = Vec::new();
        while let (Ok(length), Ok(is)) = (self.u32(), self.take(4)) {
            let Ok(inside) = self.take((length as usize).saturating_sub(8)) else {
                break;
            };
            if is == name {
                all.push(Self(inside));
            }
        }
        all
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
