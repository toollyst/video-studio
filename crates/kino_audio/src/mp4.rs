//! Where the packets of AAC are: in an MP4 or M4A file (ISO/IEC 14496-12), or one after another.

use std::ops::Range;

use crate::aac::{Aac, channels};
use crate::bits::Bits;
use crate::codes::RATES;
use crate::packets::{About, Found, Packet};
use crate::waves::EACH;

/// The first packet has only the half of a sound in it. So every encoder puts at least this much in
/// front, and one that does not say how much it was put this much there.
const LATE: i64 = EACH as i64;
/// So many packets are looked at to see whether they can be read.
const LOOKED_AT: usize = 8;

/// All parts of a file that stand here, with their names.
fn parts(bytes: &[u8], within: Range<usize>) -> impl Iterator<Item = (&[u8], Range<usize>)> {
    let mut at = within.start;
    let end = within.end.min(bytes.len());
    std::iter::from_fn(move || {
        let head = bytes
            .get(at..at.checked_add(8)?)
            .filter(|_| at + 8 <= end)?;
        let (mut begins, mut len) = (at + 8, number(head, 0, 4)?);
        if len == 1 {
            len = number(bytes, begins, 8)?;
            begins += 8;
        }
        let len = match len {
            // To the end.
            0 => end - at,
            len => usize::try_from(len).ok()?,
        };
        let after = at.checked_add(len)?.min(end);
        at = after.max(begins);
        Some((&head[4..], begins..after.max(begins)))
    })
}

/// The part with these names inside of each other.
fn part(bytes: &[u8], within: Range<usize>, names: &str) -> Option<Range<usize>> {
    names.split(' ').try_fold(within, |within, name| {
        let mut all = parts(bytes, within);
        all.find(|(is, _)| *is == name.as_bytes()).map(|(_, at)| at)
    })
}

/// The number that so many bytes are.
fn number(bytes: &[u8], at: usize, len: usize) -> Option<u64> {
    let bytes = bytes.get(at..at.checked_add(len)?)?;
    Some(
        bytes
            .iter()
            .fold(0, |sum, byte| sum << 8 | u64::from(*byte)),
    )
}

/// The rows of a table that begins with how many there are.
struct Rows<'a> {
    bytes: &'a [u8],
    each: usize,
}

impl<'a> Rows<'a> {
    /// Each row has so many bytes, and so many stand between how many there are and the first one.
    fn of(bytes: &'a [u8], at: Range<usize>, each: usize) -> Option<Self> {
        let many = number(bytes, at.start.checked_add(4)?, 4)?;
        let begins = at.start + 8;
        let end = usize::try_from(many).ok()?.checked_mul(each)?;
        let bytes = bytes.get(begins..at.end)?;
        let bytes = &bytes[..end.min(bytes.len())];
        Some(Self { bytes, each })
    }

    fn len(&self) -> usize {
        self.bytes.len() / self.each
    }

    fn get(&self, row: usize, at: usize, len: usize) -> Option<u64> {
        number(
            self.bytes,
            row.checked_mul(self.each)?.checked_add(at)?,
            len,
        )
    }
}

/// What a file says about the numbers of its packets: how many samples there are in a second, and
/// how many channels.
fn config(bytes: &[u8]) -> Result<(u32, usize), String> {
    let cut = "it does not say what its samples are";
    let from = &mut Bits::new(bytes);
    let mut next = |bits| from.take(bits).ok_or(cut);
    let mut kind = next(5)?;
    if kind == 31 {
        kind = 32 + next(6)?;
    }
    let rate = match next(4)? {
        15 => next(24)? as u32,
        which => RATES.get(which as usize).copied().unwrap_or(0),
    };
    let many = next(4)?;
    match kind {
        2 => {}
        5 | 29 => return Err(high()),
        kind => {
            return Err(format!(
                "it holds a kind of AAC that cannot be read: {kind}"
            ));
        }
    }
    if next(1)? == 1 {
        return Err("its packets have 960 samples, and only 1024 can be read".into());
    }
    let many = channels(many).ok_or("its channels are in an order that cannot be read yet")?;
    Ok((rate, many))
}

fn high() -> String {
    "it holds HE-AAC, which cannot be read yet: save it as AAC (LC), MP3 or WAV".into()
}

/// The numbers of the packets, which stand among other things.
fn setup(bytes: &[u8], esds: Range<usize>) -> Option<(u64, &[u8])> {
    let mut at = esds.start + 4;
    let mut kind = 0;
    // One thing in another: where it is from, how it is read, and its numbers.
    for _ in 0..3 {
        let tag = number(bytes, at, 1)?;
        at += 1;
        let mut len = 0;
        for _ in 0..4 {
            let byte = number(bytes, at, 1)? as usize;
            at += 1;
            len = len << 7 | byte & 0x7f;
            if byte & 0x80 == 0 {
                break;
            }
        }
        match tag {
            3 => {
                let more = number(bytes, at + 2, 1)?;
                at += 3;
                at += if more & 0x80 != 0 { 2 } else { 0 };
                if more & 0x40 != 0 {
                    at += 1 + number(bytes, at, 1)? as usize;
                }
                at += if more & 0x20 != 0 { 2 } else { 0 };
            }
            4 => {
                kind = number(bytes, at, 1)?;
                at += 13;
            }
            5 => return Some((kind, bytes.get(at..at.checked_add(len)?)?)),
            _ => return None,
        }
    }
    None
}

/// Finds all packets of the first track with sound.
pub fn find(bytes: &[u8]) -> Result<Found, String> {
    let moov = part(bytes, 0..bytes.len(), "moov")
        .ok_or("it is an MP4 without an end: the recording stopped too early")?;
    let mut tracks = parts(bytes, moov.clone()).filter(|(name, _)| *name == b"trak");
    let track = tracks.find_map(|(_, track)| {
        let kind = part(bytes, track.clone(), "mdia hdlr")?;
        let is = bytes.get(kind.start + 8..kind.start + 12);
        (is == Some(b"soun")).then_some(track)
    });
    let track = track.ok_or("it is an MP4 without any sound")?;
    let pieces = "it is an MP4 in pieces, which cannot be read yet: save it as M4A or WAV";
    if part(bytes, moov.clone(), "mvex").is_some() {
        return Err(pieces.into());
    }
    let (rate, channels) = kind(bytes, &track)?;
    let mut packets = packets(bytes, &track).ok_or("it is damaged")?;
    // Of a file that was cut off the end is missing.
    let missing = |last: &Packet| last.at.saturating_add(last.len) > bytes.len();
    while packets.pop_if(|last| missing(last)).is_some() {}
    let end = packets.len() as i64 * EACH as i64;
    let (skip, frames) = edges(bytes, &moov, &track, rate, end).ok_or(pieces)?;
    for packet in &mut packets {
        packet.first -= skip;
    }
    checked(bytes, rate, channels, packets, frames)
}

/// How many samples there are in a second, and how many channels.
fn kind(bytes: &[u8], track: &Range<usize>) -> Result<(u32, usize), String> {
    let silent = "it does not say what its samples are";
    let kinds = part(bytes, track.clone(), "mdia minf stbl stsd").ok_or(silent)?;
    let mut kinds = parts(bytes, kinds.start + 8..kinds.end);
    let (name, entry) = kinds.next().ok_or(silent)?;
    match name {
        b"mp4a" => {}
        b"alac" => {
            let say = "it holds Apple Lossless, which cannot be read yet: save it as FLAC or WAV";
            return Err(say.into());
        }
        b"enca" | b"drms" => {
            return Err("it is locked, and only the program of its shop can open it".into());
        }
        name => {
            let name = String::from_utf8_lossy(name);
            return Err(format!("it holds {name:?}, and only AAC can be read"));
        }
    }
    // Older files have more in front of it, and one thing more around it.
    let found = [28, 44, 64].into_iter().find_map(|skip| {
        let inside = entry.start + skip..entry.end;
        let around = part(bytes, inside.clone(), "wave esds");
        part(bytes, inside, "esds").or(around)
    });
    let (kind, numbers) = found.and_then(|at| setup(bytes, at)).ok_or(silent)?;
    if !matches!(kind, 0x40 | 0x67) {
        return Err(format!(
            "it holds a kind of sound that cannot be read: {kind:#x}"
        ));
    }
    config(numbers)
}

/// The same after reading the first packets, to see whether that is so.
fn checked(
    bytes: &[u8],
    rate: u32,
    channels: usize,
    packets: Vec<Packet>,
    frames: i64,
) -> Result<Found, String> {
    let cannot = "it holds a kind of AAC that cannot be read";
    let mut aac = Aac::new(rate, channels).ok_or(cannot)?;
    let mut to = vec![0.0; EACH * channels];
    let mut any = packets.is_empty();
    for (i, packet) in packets.iter().take(LOOKED_AT).enumerate() {
        let bytes = bytes.get(packet.at..packet.at + packet.len);
        any |= aac.next(bytes.unwrap_or_default(), i, &mut to);
    }
    if aac.is_high {
        return Err(high());
    }
    if !any {
        return Err(cannot.into());
    }
    let about = About {
        channels,
        rate,
        bits: 0,
    };
    Ok(Found {
        about,
        packets,
        frames,
    })
}

/// Where all packets are, out of three tables: how long each is, how many are in a row, and where
/// each row begins.
fn packets(bytes: &[u8], track: &Range<usize>) -> Option<Vec<Packet>> {
    let table = part(bytes, track.clone(), "mdia minf stbl")?;
    let of = |name| part(bytes, table.clone(), name);
    let sizes = of("stsz")?;
    let same = number(bytes, sizes.start + 4, 4)? as usize;
    let lens = Rows::of(bytes, sizes.start + 4..sizes.end, 4)?;
    let many = match bytes.len().checked_div(same) {
        None => lens.len(),
        // There is no table then. More of them than that are not in it.
        Some(most) => (number(bytes, sizes.start + 8, 4)? as usize).min(most),
    };
    let rows = Rows::of(bytes, of("stsc")?, 12)?;
    let (begins, wide) = match of("stco") {
        Some(at) => (Rows::of(bytes, at, 4)?, 4),
        None => (Rows::of(bytes, of("co64")?, 8)?, 8),
    };
    let mut all = Vec::with_capacity(many);
    let mut which = 0;
    for row in 0..begins.len() {
        // Rows are numbered from 1 on, and only the first one of those that are alike is there.
        let is_next = |first| first <= row as u64 + 1;
        while rows.get(which + 1, 0, 4).is_some_and(is_next) {
            which += 1;
        }
        let mut at = usize::try_from(begins.get(row, 0, wide)?).ok()?;
        for _ in 0..rows.get(which, 4, 4)? {
            if all.len() == many {
                return Some(all);
            }
            let len = match same {
                0 => lens.get(all.len(), 0, 4)? as usize,
                same => same,
            };
            all.push(Packet {
                at,
                len,
                first: (all.len() * EACH) as i64,
                count: EACH,
            });
            at = at.checked_add(len)?;
        }
    }
    Some(all)
}

/// How many samples at the beginning do not belong to the sound, and how many after them do.
/// `None` when it was cut into several pieces.
fn edges(
    bytes: &[u8],
    moov: &Range<usize>,
    track: &Range<usize>,
    rate: u32,
    end: i64,
) -> Option<(i64, i64)> {
    // So many units of time are in a second of this, which begins with two dates.
    let units = |at: Option<Range<usize>>| {
        let at = at?.start;
        let is_wide = number(bytes, at, 1)? == 1;
        let units = number(bytes, at + if is_wide { 20 } else { 12 }, 4)?;
        (units > 0).then_some(units as f64)
    };
    let rate = f64::from(rate);
    let of_sound = rate / units(part(bytes, track.clone(), "mdia mdhd")).unwrap_or(rate);
    let of_file = units(part(bytes, moov.clone(), "mvhd")).map_or(0.0, |units| rate / units);

    // How long all packets are said to be. The last one can be shorter.
    let times = part(bytes, track.clone(), "mdia minf stbl stts");
    let times = times.and_then(|at| Rows::of(bytes, at, 8));
    let long: f64 = times.map_or(0.0, |rows| {
        let each = |row| Some(rows.get(row, 0, 4)? as f64 * rows.get(row, 4, 4)? as f64);
        (0..rows.len()).filter_map(each).sum()
    });
    let long = (long * of_sound).round() as i64;
    let end = if long > 0 { long.min(end) } else { end };

    let said = said(bytes, moov);
    let mut begins = said.map(|(begins, _)| begins);
    let mut many = i64::MAX;
    if let Some(at) = part(bytes, track.clone(), "edts elst") {
        let wide = if number(bytes, at.start, 1)? == 1 {
            8
        } else {
            4
        };
        let rows = Rows::of(bytes, at, 2 * wide + 4)?;
        // One without a place in the sound only says that it comes later than a picture.
        let nowhere = u64::MAX >> (64 - 8 * wide);
        let place = |row| rows.get(row, wide, wide).filter(|at| *at != nowhere);
        let mut pieces = (0..rows.len()).filter_map(|row| Some((row, place(row)?)));
        if let Some((row, at)) = pieces.next() {
            let at = (at as f64 * of_sound).round() as i64;
            // Nothing can really begin there, so nobody thought about it.
            if at > 0 {
                begins = Some(at);
            }
            let long = rows.get(row, 0, wide).unwrap_or(0) as f64 * of_file;
            // It often only counts milliseconds. Where that means the end, the end is exact.
            let is_end = |long: f64| {
                let whole = (end - begins.unwrap_or(LATE)) as f64;
                (whole - long).abs() <= of_file
            };
            if long > 0.0 && !is_end(long) {
                many = long.round() as i64;
            }
            if pieces.next().is_some() {
                return None;
            }
        }
    }
    let begins = begins.unwrap_or(LATE);
    // This one is exact.
    if let Some((_, exact)) = said.filter(|(at, _)| *at == begins) {
        many = many.min(exact);
    }
    Some((begins, many.min(end - begins)))
}

/// How many samples iTunes and others say that are too much in front, and how many come after them.
fn said(bytes: &[u8], moov: &Range<usize>) -> Option<(i64, i64)> {
    let notes = &bytes[part(bytes, moov.clone(), "udta")?];
    let name = notes.windows(8).position(|name| name == b"iTunSMPB")?;
    let notes = notes.get(name + 8..)?;
    let text = notes.windows(4).position(|name| name == b"data")? + 12;
    let text = notes.get(text..notes.len().min(text + 120))?;
    let text = str::from_utf8(text).ok().or_else(|| {
        let whole = text.iter().position(|byte| !byte.is_ascii())?;
        str::from_utf8(&text[..whole]).ok()
    })?;
    let mut all = text.split_ascii_whitespace().skip(1);
    let mut next = || i64::from_str_radix(all.next()?, 16).ok();
    let (begins, _, many) = (next()?, next()?, next()?);
    (begins > 0 && many > 0).then_some((begins, many))
}

/// What stands in front of a packet that says itself what it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Head {
    kind: u64,
    rate: u64,
    channels: u64,
}

/// Reads that one here, and says how long it is and how long the packet is with it.
fn head(bytes: &[u8]) -> Option<(Head, usize, usize)> {
    let from = &mut Bits::new(bytes.get(..7)?);
    if from.take(12)? != 0xfff {
        return None;
    }
    let kind = from.take(4)?;
    if kind & 0x6 != 0 {
        return None;
    }
    let len = if kind & 1 == 1 { 7 } else { 9 };
    let kind = from.take(2)?;
    let rate = from.take(4)?;
    from.take(1)?;
    let channels = from.take(3)?;
    from.take(4)?;
    let whole = from.take(13)? as usize;
    from.take(11)?;
    // More than one packet after one of these has nobody ever seen.
    let is_one = from.take(2)? == 0 && whole > len && rate < RATES.len() as u64;
    is_one.then_some((
        Head {
            kind,
            rate,
            channels,
        },
        len,
        whole,
    ))
}

/// Finds all packets of a file that has nothing else in it, or `None` when it is something else.
pub fn find_plain(bytes: &[u8]) -> Option<Result<Found, String>> {
    let (first, _, len) = head(bytes)?;
    let after = bytes.get(len..)?;
    if !after.is_empty() && head(after)?.0 != first {
        return None;
    }
    if first.kind != 1 {
        let say = "it holds a kind of AAC that cannot be read";
        return Some(Err(say.into()));
    }
    let Some(many) = channels(first.channels) else {
        let say = "its channels are in an order that cannot be read yet";
        return Some(Err(say.into()));
    };
    let mut packets = Vec::new();
    let mut at = 0;
    while let Some(rest) = bytes.get(at..).filter(|rest| !rest.is_empty()) {
        let Some((is, begins, len)) = head(rest).filter(|(is, ..)| *is == first) else {
            at += 1;
            continue;
        };
        if len <= rest.len() {
            packets.push(Packet {
                at: at + begins,
                len: len - begins,
                first: (packets.len() * EACH) as i64 - LATE,
                count: EACH,
            });
        }
        debug_assert_eq!(is, first);
        at += len;
    }
    let frames = packets.len() as i64 * EACH as i64 - LATE;
    let rate = RATES[first.rate as usize];
    Some(checked(bytes, rate, many, packets, frames))
}
