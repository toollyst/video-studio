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
const ALL: [&[u8]; 6] = [PLAIN, STEADY, SLOW, TWO, SIX, FINE];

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
    let mut sums = [0.0; 2];
    for (i, is) in all.iter().step_by(channels).enumerate() {
        let was = f64::from(knock(rate, 0, 16, i as i64 - late)) / 32_768.0;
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

/// Wherever somebody begins and in whatever order they go on, every sample stays the same.
#[test]
fn it_does_not_matter_where_somebody_begins() {
    // A longer one, for more than one place at which a reader begins.
    let tag = Sound::of(STEADY).unwrap();
    assert_eq!(tag.format, Format::Mp3);
    let frames = nanomp3::frames(PLAIN).map(|frame| frame.data);
    let once: Vec<u8> = frames.collect::<Vec<_>>().concat();
    let long = once.repeat(12);
    for file in [&long[..], SLOW, TWO, SIX, FINE] {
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
        (b"\0\0\0\x20ftypM4A ", "M4A"),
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
                || is.contains("M4A")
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
        which in 0_usize..6,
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
