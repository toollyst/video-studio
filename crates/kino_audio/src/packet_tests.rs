//! Files of others. All in `tests/sounds` were made out of [`knock`] with ffmpeg: `make_the_files`
//! writes what goes in, and says how.

use proptest::prelude::*;

use crate::{Depth, Format, Rate, Reading, Sound, is_sound, wav_head, write_samples};

const PLAIN: &[u8] = include_bytes!("../../../tests/sounds/plain.mp3");
const STEADY: &[u8] = include_bytes!("../../../tests/sounds/steady.mp3");
const SLOW: &[u8] = include_bytes!("../../../tests/sounds/slow.mp3");
const TWO: &[u8] = include_bytes!("../../../tests/sounds/two.flac");
const SIX: &[u8] = include_bytes!("../../../tests/sounds/six.flac");
const FINE: &[u8] = include_bytes!("../../../tests/sounds/fine.flac");
const PHONE: &[u8] = include_bytes!("../../../tests/sounds/phone.m4a");
const AROUND: &[u8] = include_bytes!("../../../tests/sounds/six.m4a");
const BARE: &[u8] = include_bytes!("../../../tests/sounds/plain.aac");
const FREE: &[u8] = include_bytes!("../../../tests/sounds/two.ogg");
const FREE_SIX: &[u8] = include_bytes!("../../../tests/sounds/six.ogg");
const FREE_SLOW: &[u8] = include_bytes!("../../../tests/sounds/slow.ogg");
const SONG: &[u8] = include_bytes!("../../../tests/sounds/song.opus");
const TALK: &[u8] = include_bytes!("../../../tests/sounds/talk.opus");
const BOTH: &[u8] = include_bytes!("../../../tests/sounds/both.opus");
const SMALL_SIX: &[u8] = include_bytes!("../../../tests/sounds/six.opus");
const ALL: [&[u8]; 16] = [
    PLAIN, STEADY, SLOW, TWO, SIX, FINE, PHONE, AROUND, BARE, FREE, FREE_SIX, FREE_SLOW, SONG,
    TALK, BOTH, SMALL_SIX,
];

/// It is silent for so many moments.
const SILENT: i64 = 3000;

/// Something falls and rings, as whole numbers with so many bits.
fn knock(rate: u32, channel: usize, bits: u32, at: i64) -> i32 {
    let far = at - SILENT;
    if far < 0 {
        return 0;
    }
    let t = far as f64 / f64::from(rate);
    let hertz = 440.0 + 110.0 * channel as f64;
    let turns = std::f64::consts::TAU * hertz * t;
    let is =
        (kino_math::sin(turns + 1.0) * 0.4 + kino_math::sin(turns * 7.1) * 0.2) / (1.0 + 9.0 * t);
    (is * f64::from(1 << (bits - 1))) as i32
}

/// Every sample of a file, one after the other.
fn whole(file: &[u8]) -> (Sound, Vec<f32>) {
    let sound = Sound::of(file).unwrap();
    let mut all = vec![0.0; sound.frames as usize * sound.channels];
    Reading::new(&sound, file, None).read(0, &mut all);
    (sound, all)
}

/// `KINO_OUT=<folder> cargo test -p kino_audio make_the_files -- --ignored`, and then there, with
/// the ffmpeg of any system:
///
/// ```sh
/// ffmpeg -i two.wav -c:a libmp3lame -b:a 128k -bitexact steady.mp3
/// ffmpeg -i two.wav -c:a libmp3lame -b:a 96k -write_xing 0 -id3v2_version 0 -bitexact plain.mp3
/// ffmpeg -i slow.wav -c:a libmp3lame -q:a 5 -bitexact slow.mp3
/// ffmpeg -i two.wav -bitexact two.flac
/// ffmpeg -i six.wav -compression_level 12 -bitexact six.flac
/// ffmpeg -i fine.wav -frame_size 1000 -bitexact fine.flac
/// ffmpeg -i two.wav -c:a aac -b:a 128k -bitexact phone.m4a
/// ffmpeg -i six.wav -c:a aac -b:a 256k -bitexact six.m4a
/// ffmpeg -i slow.wav -c:a aac -b:a 40k -bitexact plain.aac
/// ffmpeg -i two.wav -c:a libvorbis -q:a 4 -bitexact two.ogg
/// ffmpeg -i six.wav -c:a libvorbis -q:a 5 -bitexact six.ogg
/// ffmpeg -i slow.wav -c:a libvorbis -q:a 1 -bitexact slow.ogg
/// ffmpeg -i song.wav -c:a libopus -b:a 96k -bitexact song.opus
/// ffmpeg -i talk.wav -c:a libopus -b:a 20k -application voip -bitexact talk.opus
/// ffmpeg -i song.wav -c:a libopus -b:a 40k -application voip -bitexact both.opus
/// ffmpeg -i six.wav -c:a libopus -b:a 256k -bitexact six.opus
/// ```
#[test]
#[ignore = "only makes the files that the others read"]
fn make_the_files() {
    let folder = std::env::var("KINO_OUT").unwrap();
    for (name, rate, channels, bits) in [
        ("two", 44_100, 2, 16),
        ("slow", 22_050, 1, 16),
        ("six", 48_000, 6, 16),
        ("fine", 96_000, 2, 24),
        ("song", 48_000, 2, 16),
        ("talk", 48_000, 1, 16),
    ] {
        let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0".to_vec();
        let block = channels as u16 * bits as u16 / 8;
        file.extend((channels as u16).to_le_bytes());
        file.extend(u32::to_le_bytes(rate));
        file.extend((rate * u32::from(block)).to_le_bytes());
        file.extend(block.to_le_bytes());
        file.extend((bits as u16).to_le_bytes());
        file.extend(b"data\0\0\0\0");
        for at in 0..i64::from(rate / 3) {
            for channel in 0..channels {
                let is = knock(rate, channel, bits, at).to_le_bytes();
                file.extend(&is[..bits as usize / 8]);
            }
        }
        std::fs::write(format!("{folder}/{name}.wav"), file).unwrap();
    }
}

#[test]
fn a_flac_is_the_same_to_the_last_bit() {
    for (file, rate, channels, bits) in [
        (TWO, 44_100, 2, 16),
        (SIX, 48_000, 6, 16),
        (FINE, 96_000, 2, 24),
    ] {
        let (sound, all) = whole(file);
        assert_eq!((sound.format, sound.rate), (Format::Flac, rate));
        assert_eq!((sound.channels, sound.bits), (channels, bits));
        assert_eq!(sound.frames, i64::from(rate / 3));
        for (i, is) in all.iter().enumerate() {
            let (at, channel) = ((i / channels) as i64, i % channels);
            let was = f64::from(knock(rate, channel, u32::from(bits), at));
            assert_eq!(
                *is,
                (was / f64::from(1 << (bits - 1))) as f32,
                "{rate}: {i}"
            );
        }
        assert_eq!(sound.silence(file, 0.001), SILENT);
    }
}

/// How far a file is from what went into it when it comes so many samples later, from 0 to 1.
fn away(all: &[f32], rate: u32, channels: usize, late: i64) -> f64 {
    away_in(all, rate, channels, 0, late)
}

/// The same in one of its channels.
fn away_in(all: &[f32], rate: u32, channels: usize, channel: usize, late: i64) -> f64 {
    let mut sums = [0.0; 2];
    for (i, is) in all.iter().skip(channel).step_by(channels).enumerate() {
        let was = f64::from(knock(rate, channel, 16, i as i64 - late)) / 32_768.0;
        sums[0] += (f64::from(*is) - was).powi(2);
        sums[1] += was * was;
    }
    sums[0] / sums[1]
}

#[test]
fn an_mp3_begins_when_it_did_before() {
    for (file, rate, channels) in [(STEADY, 44_100, 2), (SLOW, 22_050, 1)] {
        let (sound, all) = whole(file);
        assert_eq!((sound.format, sound.rate), (Format::Mp3, rate));
        assert_eq!(
            (sound.channels, sound.frames),
            (channels, i64::from(rate / 3))
        );
        let far: Vec<f64> = (-3..=3)
            .map(|late| away(&all, rate, channels, late))
            .collect();
        assert!(far[3] < 0.01, "{far:?}");
        assert!(far.iter().all(|is| *is >= far[3]), "{far:?}");
    }
    // One that does not say what was put in front of it keeps that. It is what LAME always does.
    let (sound, all) = whole(PLAIN);
    assert!(away(&all, 44_100, 2, 576) < 0.02);
    assert_eq!(sound.frames % 1152, 1152 - 529);
}

/// The same file with something else in one of its parts, which has all these names around it.
fn changed(file: &[u8], names: &str, to: &dyn Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
    let (name, more) = names.split_once(' ').unwrap_or((names, ""));
    let (mut all, mut at) = (Vec::new(), 0);
    while at < file.len() {
        let len = u32::from_be_bytes(*file[at..].first_chunk().unwrap()) as usize;
        let (is, inside) = file[at + 4..at + len].split_at(4);
        let inside = match (is == name.as_bytes(), more) {
            (true, "") => to(inside),
            (true, more) => changed(inside, more, to),
            _ => inside.to_vec(),
        };
        all.extend((inside.len() as u32 + 8).to_be_bytes());
        all.extend(is);
        all.extend(inside);
        at += len;
    }
    all
}

/// A list of edits: how long each piece is, in thousandths of a second, and where it begins.
fn pieces(all: &[(u32, i32)]) -> Vec<u8> {
    let mut list = vec![0; 4];
    list.extend((all.len() as u32).to_be_bytes());
    for (long, at) in all {
        list.extend(long.to_be_bytes());
        list.extend(at.to_be_bytes());
        list.extend([0, 1, 0, 0]);
    }
    list
}

#[test]
fn an_m4a_begins_and_ends_when_it_did_before() {
    let of = |all: &[(u32, i32)]| changed(PHONE, "moov trak edts elst", &|_| pieces(all));
    // What iTunes writes, in the middle of other things.
    let said = |file: &[u8], begins: u32, many: u32| {
        changed(file, "moov udta", &|inside| {
            let text = format!(" 00000000 {begins:08X} 0000033C {many:016X} 00000000");
            let mut all = inside.to_vec();
            all.extend(b"\0\0\0\x14name\0\0\0\0iTunSMPB\0\0\0\x99data\0\0\0\x01\0\0\0\0");
            all.extend(text.as_bytes());
            all
        })
    };
    let none = of(&[]);
    for (file, late, frames, why) in [
        (PHONE.to_vec(), 0, 14_700, "as it is"),
        (said(&none, 1024, 14_700), 0, 14_700, "said by iTunes"),
        (said(&none, 1500, 9000), -476, 9000, "said by iTunes"),
        (said(&of(&[(334, 1024)]), 1024, 14_700), 0, 14_700, "both"),
        (said(&of(&[(100, 2024)]), 1024, 14_700), -1000, 4410, "cut"),
        (
            of(&[(50, -1), (0, 1024)]),
            0,
            14_700,
            "later than a picture",
        ),
        // Nobody can begin before the first whole packet.
        (none.clone(), 0, 14_700, "nothing said"),
        (of(&[(400, 0)]), 0, 14_700, "nothing thought"),
    ] {
        let (sound, all) = whole(&file);
        assert_eq!((sound.format, sound.rate), (Format::M4a, 44_100));
        assert_eq!((sound.channels, sound.frames), (2, frames), "{why}");
        assert!(away(&all, 44_100, 2, late) < 0.001, "{why}");
        assert!(away(&all, 44_100, 2, late + 1) > 0.001, "{why}");
    }
    // One without anything around its packets only says how many of these there are.
    let (sound, all) = whole(BARE);
    assert_eq!((sound.format, sound.rate), (Format::Aac, 22_050));
    assert_eq!((sound.channels, sound.frames), (1, 8 * 1024));
    let far = [-1, 0, 1].map(|late| away(&all, 22_050, 1, late));
    assert!(far[1] < 0.1 && far[1] < far[0].min(far[2]), "{far:?}");
}

#[test]
fn every_channel_is_at_its_place() {
    for file in [AROUND, FREE_SIX, SMALL_SIX] {
        let (sound, all) = whole(file);
        assert_eq!((sound.channels, sound.frames), (6, 16_000));
        // The fourth one is only for sounds that are deeper than this one.
        for channel in [0, 1, 2, 4, 5] {
            let far = away_in(&all, 48_000, 6, channel, 0);
            assert!(far < 0.01, "{:?} {channel}: {far}", sound.format);
        }
        let sides = sound.sides();
        assert_eq!(
            (sides[0], sides[1], sides[3]),
            ([1.0, 0.0], [0.0, 1.0], [0.0; 2])
        );
    }
}

#[test]
fn an_ogg_begins_and_ends_when_it_did_before() {
    for (file, rate, channels) in [(FREE, 44_100, 2), (FREE_SLOW, 22_050, 1)] {
        let (sound, all) = whole(file);
        assert_eq!((sound.format, sound.rate), (Format::Ogg, rate));
        assert_eq!(
            (sound.channels, sound.frames),
            (channels, i64::from(rate / 3))
        );
        let far = [-1, 0, 1].map(|late| away(&all, rate, channels, late));
        assert!(far[1] < 0.02 && far[1] < far[0].min(far[2]), "{far:?}");
    }
}

#[test]
fn an_opus_begins_and_ends_when_it_did_before() {
    // What is made for talking is no exact picture, and two samples early, as in the program that
    // everybody makes it with.
    for (file, channels, early, most) in
        [(SONG, 2, 0, 0.01), (TALK, 1, 2, 0.05), (BOTH, 2, 2, 0.05)]
    {
        let (sound, all) = whole(file);
        assert_eq!((sound.format, sound.rate), (Format::Opus, 48_000));
        assert_eq!((sound.channels, sound.frames), (channels, 16_000));
        let far = [-2, 0, 2].map(|late| away(&all, 48_000, channels, late - early));
        assert!(far[1] < most && far[1] < far[0].min(far[2]), "{far:?}");
    }
}

/// The packets of an Ogg file.
fn packets(file: &[u8]) -> Vec<Vec<u8>> {
    let (mut all, mut one, mut at) = (Vec::new(), Vec::new(), 0);
    while at < file.len() {
        let lens = &file[at + 27..][..usize::from(file[at + 26])];
        at += 27 + lens.len();
        for len in lens {
            one.extend(&file[at..][..usize::from(*len)]);
            at += usize::from(*len);
            if *len < 255 {
                all.push(std::mem::take(&mut one));
            }
        }
    }
    all
}

/// Puts packets into pages with so many parts each, and says of these that so many samples are
/// there at the end of a packet.
fn paged(packets: &[Vec<u8>], parts: usize, whose: u8, until: &dyn Fn(usize) -> i64) -> Vec<u8> {
    let mut all: Vec<(usize, &[u8])> = Vec::new();
    for (i, packet) in packets.iter().enumerate() {
        all.extend(packet.chunks(255).map(|part| (i, part)));
        if packet.len() % 255 == 0 {
            all.push((i, &[]));
        }
    }
    let ends = |(_, part): &(usize, &[u8])| part.len() < 255;
    let mut file = Vec::new();
    let last = all.len().div_ceil(parts) - 1;
    for (n, page) in all.chunks(parts).enumerate() {
        let goes_on = n > 0 && !ends(&all[n * parts - 1]);
        let flags = u8::from(goes_on) | u8::from(n == 0) << 1 | u8::from(n == last) << 2;
        let end = page.iter().rfind(|part| ends(part));
        file.extend([b"OggS\0", &[flags][..]].concat());
        file.extend(end.map_or(-1, |(i, _)| until(*i)).to_le_bytes());
        file.extend([whose, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, page.len() as u8]);
        file.extend(page.iter().map(|(_, part)| part.len() as u8));
        file.extend(page.iter().flat_map(|(_, part)| *part));
    }
    file
}

#[test]
fn it_does_not_matter_how_an_ogg_is_put_into_pages() {
    for file in [FREE, FREE_SIX, SONG, SMALL_SIX] {
        let (sound, all) = whole(file);
        let packets = packets(file);
        // Opus says how many samples there are with those that nobody hears.
        let (heads, skip) = match sound.format {
            Format::Opus => (2, 312),
            _ => (3, 0),
        };
        // So many samples there are after each packet, as whoever reads it counts them.
        let is = paged(&packets, 255, 1, &|_| i64::MAX);
        let ends: Vec<i64> = (1..=packets.len())
            .map(|many| {
                let first = paged(&packets[..many], 255, 1, &|_| i64::MAX);
                Sound::of(&first).map_or(0, |is| is.frames)
            })
            .collect();
        assert!(ends.is_sorted() && ends.last() == Some(&Sound::of(&is).unwrap().frames));
        let until = |late: i64| {
            let (ends, frames) = (ends.clone(), sound.frames);
            move |i: usize| {
                if i < heads {
                    0
                } else {
                    ends[i].min(frames) + skip + late
                }
            }
        };
        for parts in [1, 2, 3, 7, 20] {
            let (again, rest) = whole(&paged(&packets, parts, 1, &until(0)));
            assert_eq!(again.frames, sound.frames, "{parts}");
            assert!(rest == all, "{parts}");
            // Somebody began to record when others had been listening for a while.
            let (again, rest) = whole(&paged(&packets, parts, 1, &until(500_000)));
            assert_eq!((again.frames, rest == all), (sound.frames, true), "{parts}");
            // The beginning of it was cut off.
            let (again, rest) = whole(&paged(&packets, parts, 1, &until(-700)));
            assert_eq!(again.frames, sound.frames - 700, "{parts}");
            assert!(rest == all[700 * sound.channels..], "{parts}");
        }
        // Something is between the pages, and one without a beginning is left out.
        let apart = paged(&packets, 2, 1, &until(0));
        let mut noisy = b"OggS\0\x01\0\0\0\0\0\0\0\0\x01\0\0\0\0\0\0\0\0\0\0\0\x01\x03abc".to_vec();
        let second = 1 + apart[1..].windows(4).position(|is| is == b"OggS").unwrap();
        noisy.splice(..0, apart[..second].iter().copied());
        noisy.extend(b"nothing");
        noisy.extend(&apart[second..]);
        assert!(whole(&noisy).1 == all);
    }
}

#[test]
fn an_ogg_that_cannot_be_read_says_why() {
    let zero = |_: usize| 0;
    let packets = packets(FREE);
    let with = |name: &[u8]| paged(&[name.to_vec(), vec![0; 40]], 2, 1, &zero);
    let changed = |which: usize, at: usize, is: u8| {
        let mut packets = packets.clone();
        packets[which][at] = is;
        paged(&packets, 255, 1, &zero)
    };
    let opus = |at: usize, is: u8| {
        let mut packets = self::packets(SONG);
        packets[0][at] = is;
        paged(&packets, 255, 1, &zero)
    };
    for (file, why) in [
        (with(b"OpusHead\x01\x02"), "what its samples are"),
        (opus(8, 16), "newer"),
        (opus(9, 3), "3 channels"),
        (opus(18, 255), "from where"),
        (opus(18, 1), "what its samples are"),
        (with(b"\x7fFLAC\x01"), "FLAC"),
        (with(b"Speex   1.2"), "Speex"),
        (with(b"\x80theora"), "without any sound"),
        (
            [FREE, &paged(&packets, 255, 2, &zero)].concat(),
            "several sounds",
        ),
        (changed(0, 11, 0), "0 channels"),
        (changed(0, 11, 9), "9 channels"),
        (changed(0, 7, 1), "what its samples are"),
        (changed(0, 28, 0x33), "what its samples are"),
        (changed(2, 8, 0), "damaged"),
        (paged(&packets[..2], 255, 1, &zero), "what its samples are"),
    ] {
        let is = Sound::of(&file).unwrap_err();
        assert!(is.contains(why), "{is}, and not {why}");
    }
}

#[test]
fn an_mp4_that_cannot_be_read_says_why() {
    let table = "moov trak mdia minf stbl";
    let named = |name: &str| {
        let name = name.as_bytes().to_vec();
        changed(PHONE, &format!("{table} stsd"), &move |inside| {
            let mut inside = inside.to_vec();
            inside[12..16].copy_from_slice(&name);
            inside
        })
    };
    // What its samples are stands in two bytes: AAC with low complexity, 44100 Hz, two channels.
    let of_kind = |bytes: [u8; 2]| {
        changed(PHONE, &format!("{table} stsd"), &move |inside| {
            let mut inside = inside.to_vec();
            let at = inside.windows(4).position(|is| is == [5, 0x80, 0x80, 0x80]);
            let at = at.unwrap() + 5;
            assert_eq!(inside[at..at + 2], [0x12, 0x10]);
            inside[at..at + 2].copy_from_slice(&bytes);
            inside
        })
    };
    let of = |names: &str, to: &[u8]| changed(PHONE, names, &|_| to.to_vec());
    for (file, why) in [
        (of_kind([0x2a, 0x10]), "HE-AAC"),
        (
            of_kind([0x0a, 0x10]),
            "a kind of AAC that cannot be read: 1",
        ),
        (of_kind([0x12, 0x14]), "960 samples"),
        (of_kind([0x12, 0x00]), "in an order"),
        (named("alac"), "Apple Lossless"),
        (named("enca"), "locked"),
        (named("Opus"), "holds \"Opus\", and only AAC"),
        (
            of("moov trak edts elst", &pieces(&[(100, 1024), (100, 9000)])),
            "in pieces",
        ),
        (
            of("moov trak mdia hdlr", b"\0\0\0\0\0\0\0\0vide"),
            "without any sound",
        ),
        (of("moov", b""), "without any sound"),
        (PHONE[..3000].to_vec(), "without an end"),
        (of(&format!("{table} stsz"), b""), "damaged"),
        (
            of("mdat", &[0x55; 8000]),
            "a kind of AAC that cannot be read",
        ),
        (changed(PHONE, "moov udta", &|_| Vec::new()), ""),
    ] {
        let is = Sound::of(&file).err().unwrap_or_default();
        assert!(
            is.contains(why) && is.is_empty() == why.is_empty(),
            "{why}: {is}"
        );
        assert!(is_sound(&file));
    }
}

/// Wherever somebody begins and in whatever order they go on, every sample stays the same.
#[test]
fn it_does_not_matter_where_somebody_begins() {
    // A longer one, for more than one place at which a reader begins.
    let tag = Sound::of(STEADY).unwrap();
    assert_eq!(tag.format, Format::Mp3);
    let frames = nanomp3::frames(PLAIN).map(|frame| frame.data);
    let once: Vec<u8> = frames.collect::<Vec<_>>().concat();
    let long = once.repeat(12);
    let many = packets(BOTH);
    let many = [&many[..2], &vec![&many[2..]; 40].concat()].concat();
    let many = paged(&many, 255, 1, &|_| i64::MAX);
    for file in [
        &long[..],
        &many,
        SMALL_SIX,
        SLOW,
        TWO,
        SIX,
        FINE,
        PHONE,
        AROUND,
        BARE,
        FREE,
        FREE_SIX,
    ] {
        let (sound, all) = whole(file);
        let channels = sound.channels;
        let rate = Rate::new(sound.rate, 48_000);
        for rate in [None, Some(&rate)] {
            let all = if rate.is_none() {
                all.clone()
            } else {
                let mut reading = Reading::new(&sound, file, rate);
                let mut all = vec![0.0; reading.frames() as usize * channels];
                reading.read(0, &mut all);
                all
            };
            let mut reading = Reading::new(&sound, file, rate);
            let mut dice = 7_u64;
            let mut next = |below: usize| {
                dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                (dice >> 33) as usize % below
            };
            let count = all.len() / channels;
            let mut at = 0;
            for _ in 0..60 {
                let many = 1 + next(700);
                // Mostly on and on, as when somebody listens.
                at = if next(3) == 0 || at >= count {
                    next(count)
                } else {
                    at
                };
                let mut some = vec![9.0; many * channels];
                reading.read(at as i64, &mut some);
                let there = many.min(count - at) * channels;
                assert!(
                    some[..there] == all[at * channels..][..there],
                    "{at} {many}"
                );
                assert!(some[there..].iter().all(|x| rate.is_some() || *x == 0.0));
                at += many;
            }
            // Before it and long after it there is nothing.
            for at in [-5000, count as i64 + 5000, i64::MIN / 4, i64::MAX / 4] {
                let mut some = vec![9.0; 100 * channels];
                reading.read(at, &mut some);
                assert!(some.iter().all(|x| *x == 0.0), "{at}");
            }
        }
    }
}

#[test]
fn what_is_missing_in_a_file_is_silent() {
    // The second frame is gone: what comes after it stays where it was.
    let (sound, all) = whole(TWO);
    let begins: Vec<usize> = (0..TWO.len() - 4)
        .filter(|at| TWO[*at..].starts_with(&[0xff, 0xf8, 0x59]))
        .collect();
    let less = [&TWO[..begins[1]], &TWO[begins[2]..]].concat();
    let (again, rest) = whole(&less);
    assert_eq!(again.frames, sound.frames);
    let one = 4608 * 2;
    for (i, (was, is)) in all.iter().zip(rest).enumerate() {
        let is_gone = (one..one * 2).contains(&i);
        assert_eq!(is, if is_gone { 0.0 } else { *was }, "{i}");
    }
}

#[test]
fn others_say_what_they_are() {
    for (file, why) in [
        (&b"OggS and more"[..], "Ogg"),
        (b"\0\0\0\x20ftypM4A ", "MP4"),
        (b"fLaC", "cut off"),
        (b"ID3\x04 and a song", "no sound"),
        (b"just a text", "no sound"),
        (b"", "no sound"),
        (
            include_bytes!("../../../tests/pictures/small/lossless.webp"),
            "no sound",
        ),
        (
            include_bytes!("../../../tests/pictures/small/deep.png"),
            "no sound",
        ),
        (
            include_bytes!("../../../tests/pictures/small/progressive-444.jpg"),
            "no sound",
        ),
    ] {
        let is = Sound::of(file).unwrap_err();
        assert!(is.contains(why), "{is}");
        assert_eq!(
            is_sound(file),
            is.contains("Ogg")
                || is.contains("MP4")
                || why == "cut off"
                || file.starts_with(b"ID3")
        );
    }
    assert!(ALL.iter().all(|file| is_sound(file)));
    let mut wav = wav_head(4000, 48_000, Depth::Float);
    write_samples(&vec![0.0009; 8000], Depth::Float, &mut wav);
    let sound = Sound::of(&wav).unwrap();
    assert_eq!(
        (sound.format, sound.silence(&wav, 0.001)),
        (Format::Wav, 4000)
    );
}

proptest! {
    /// Whatever is in a file, nothing stops, and no number is none.
    #[test]
    fn a_damaged_file_is_no_end(
        which in 0..ALL.len(),
        wrong in prop::collection::vec((any::<prop::sample::Index>(), any::<u8>()), 1..20),
        early in prop::collection::vec((0_usize..200, any::<u8>()), 0..4),
        keep in any::<prop::sample::Index>(),
        is_whole in any::<bool>(),
        first in any::<i64>(),
    ) {
        let mut file = ALL[which].to_vec();
        for (at, is) in wrong {
            let at = at.index(file.len());
            file[at] = is;
        }
        for (at, is) in early {
            file[at] = is;
        }
        if !is_whole {
            file.truncate(keep.index(file.len()));
        }
        if let Ok(sound) = Sound::of(&file) {
            let mut reading = Reading::new(&sound, &file, None);
            let mut all = vec![0.0; 3000 * sound.channels];
            for first in [first, 0, sound.frames / 2, sound.frames - 1000] {
                reading.read(first, &mut all);
                prop_assert!(all.iter().all(|x| x.is_finite()));
            }
        }
    }
}
