//! Ogg, as RFC 3533 says it: a file of pages, each with parts of packets.

use std::ops::Range;

use crate::opus::{self, Head, Opus};
use crate::packets::{About, Found, Packet};
use crate::vorbis::{self, Vorbis};

/// A page of a file.
struct Page<'a> {
    /// Whether it goes on with a packet, and whether it is the first or the last one.
    flags: u8,
    /// How many samples there are until the end of its last whole packet, or -1.
    until: i64,
    /// Which one of several sounds and pictures it belongs to.
    whose: u32,
    /// How long its parts are. A packet goes on after each one with 255.
    lens: &'a [u8],
    /// Where they are.
    at: usize,
}

const GOES_ON: u8 = 1;
const FIRST: u8 = 2;
const LAST: u8 = 4;

/// Reads the page that begins there.
fn page(bytes: &[u8], at: usize) -> Option<Page<'_>> {
    let rest = bytes.get(at..)?;
    let head: &[u8; 27] = rest.first_chunk()?;
    if !head.starts_with(b"OggS\0") {
        return None;
    }
    let lens = rest.get(27..27 + usize::from(head[26]))?;
    Some(Page {
        flags: head[5],
        until: i64::from_le_bytes(*head[6..].first_chunk()?),
        whose: u32::from_le_bytes(*head[14..].first_chunk()?),
        lens,
        at: at + 27 + lens.len(),
    })
}

/// All pages of a file. Whatever is between them is left out.
fn pages(bytes: &[u8]) -> impl Iterator<Item = Page<'_>> {
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < bytes.len() {
            if let Some(page) = page(bytes, at) {
                at = page.at + page.lens.iter().map(|len| usize::from(*len)).sum::<usize>();
                return Some(page);
            }
            let next = bytes[at + 1..].windows(4).position(|name| name == b"OggS");
            at = next.map_or(bytes.len(), |next| at + 1 + next);
        }
        None
    })
}

/// The packets of one sound in a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Parts {
    /// Those that go on in another page, one after another. They begin where the file ends.
    joined: Vec<u8>,
    /// What stands at the beginning: what the sound is, and how it is read.
    heads: Vec<Range<usize>>,
}

impl Parts {
    /// The bytes of a packet.
    pub fn get<'a>(&'a self, bytes: &'a [u8], at: Range<usize>) -> &'a [u8] {
        let inside = |at: usize| at.checked_sub(bytes.len());
        let is = match (inside(at.start), inside(at.end)) {
            (Some(from), Some(to)) => self.joined.get(from..to),
            _ => bytes.get(at),
        };
        is.unwrap_or_default()
    }

    fn head<'a>(&'a self, bytes: &'a [u8], which: usize) -> &'a [u8] {
        self.get(bytes, self.heads.get(which).cloned().unwrap_or_default())
    }

    /// Whoever reads the packets of Vorbis.
    pub fn vorbis(&self, bytes: &[u8]) -> Result<Vorbis, String> {
        Vorbis::new(self.head(bytes, 0), self.head(bytes, 2))
    }

    /// Whoever reads the packets of Opus.
    pub fn opus(&self, bytes: &[u8]) -> Result<Opus, String> {
        Head::new(self.head(bytes, 0)).map(Opus::new)
    }
}

/// Finds all packets of the first sound, and says whether they are written as Opus.
pub fn find(bytes: &[u8]) -> Result<(Found, Parts, bool), String> {
    let mut parts = Parts::default();
    let mut whose = None;
    let mut other = "";
    // So many packets stand before the sound.
    let mut heads = 3;
    let mut packets: Vec<Packet> = Vec::new();
    // What was begun on the page before.
    let mut begun: Vec<u8> = Vec::new();
    // The number of packets and the number of samples at the end of each page, and whether that
    // is the last one.
    let mut ends = Vec::new();
    for page in pages(bytes) {
        let mut at = page.at;
        let first = bytes.get(at..).unwrap_or_default();
        if page.flags & FIRST != 0 && whose != Some(page.whose) {
            if whose.is_some() && !packets.is_empty() {
                return Err("it holds several sounds one after another: save it as one".into());
            }
            let is_opus = opus::is_first(first);
            if (is_opus || vorbis::is_first(first)) && whose.is_none() {
                whose = Some(page.whose);
                heads = if is_opus { 2 } else { 3 };
            } else if first.starts_with(b"\x7fFLAC") {
                other = "FLAC";
            } else if first.starts_with(b"Speex") {
                other = "Speex";
            }
        }
        if whose != Some(page.whose) {
            continue;
        }
        if page.flags & GOES_ON == 0 {
            begun.clear();
        }
        // Without its beginning the rest of a packet is nothing.
        let mut is_whole = page.flags & GOES_ON == 0 || !begun.is_empty();
        let mut from = at;
        for len in page.lens {
            at += usize::from(*len);
            if *len == 255 {
                continue;
            }
            let range = if begun.is_empty() {
                from..at.min(bytes.len())
            } else {
                begun.extend(bytes.get(from..at).unwrap_or_default());
                let start = bytes.len() + parts.joined.len();
                parts.joined.append(&mut begun);
                start..bytes.len() + parts.joined.len()
            };
            from = at;
            if !std::mem::replace(&mut is_whole, true) {
                continue;
            }
            if parts.heads.len() < heads {
                parts.heads.push(range);
            } else {
                packets.push(Packet {
                    at: range.start,
                    len: range.len(),
                    first: 0,
                    count: 0,
                });
            }
        }
        begun.extend(bytes.get(from..at).unwrap_or_default());
        if page.until >= 0 {
            ends.push((packets.len(), page.until, page.flags & LAST != 0));
        }
    }
    if whose.is_none() {
        return Err(match other {
            "" => "it is an Ogg file without any sound that can be read".into(),
            other => {
                format!("it holds {other}, and only Vorbis and Opus can be read in an Ogg file")
            }
        });
    }
    let is_opus = heads == 2;
    let (channels, rate, skip, vorbis);
    if is_opus {
        let head = Head::new(parts.head(bytes, 0))?;
        (channels, rate, skip, vorbis) = (head.channels, opus::RATE, head.skip, None);
    } else {
        let is = parts.vorbis(bytes)?;
        (channels, rate, skip, vorbis) = (is.channels, is.rate, 0, Some(is));
    }
    let (mut before, mut end) = (None, 0);
    for packet in &mut packets {
        let its = parts.get(bytes, packet.at..packet.at + packet.len);
        packet.first = end;
        if is_opus {
            packet.count = opus::count(its);
        } else if let Some(half) = vorbis.as_ref().and_then(|is| is.half(its)) {
            // Until the middle of its window from that of the one before.
            packet.count = before.map_or(0, |before: usize| (before + half) / 2);
            before = Some(half);
        }
        end += packet.count as i64;
    }
    let until = |packets_there: usize| {
        let last = packets_there
            .checked_sub(1)
            .and_then(|last| packets.get(last));
        last.map_or(0, |last| last.first + last.count as i64)
    };
    // A page that is not the last one says exactly where it is. What is more than that was cut
    // off in front, and a sound that somebody recorded later begins with more.
    let mut ends = ends.into_iter().filter(|(packets, ..)| *packets > 0);
    let first = ends.next();
    let late = first.map_or(0, |(packets, said, is_last)| {
        if is_last {
            0
        } else {
            said.saturating_sub(until(packets))
        }
    });
    let last = ends
        .next_back()
        .or(first)
        .map_or(end, |(_, said, _)| said.saturating_sub(late));
    let skip = late.saturating_neg().max(0).saturating_add(skip).min(end);
    for packet in &mut packets {
        packet.first -= skip;
    }
    let about = About {
        channels,
        rate,
        bits: 0,
    };
    let frames = last.min(end) - skip;
    Ok((
        Found {
            about,
            packets,
            frames,
        },
        parts,
        is_opus,
    ))
}
