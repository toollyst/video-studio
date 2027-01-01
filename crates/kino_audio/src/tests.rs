use kino_frame::{Heard, Joined, Sounding};
use proptest::prelude::*;

use super::*;
use crate::wav::Wav;

const RATE: u32 = 48_000;

/// A sine of so many hertz with both sides alike, as the bytes of a file.
fn sine(hertz: f64, loud: f64, frames: usize, depth: Depth) -> Vec<u8> {
    let at = |i: usize| (loud * tone(hertz, i as i64)) as f32;
    let all: Vec<f32> = (0..frames).flat_map(|i| [at(i); 2]).collect();
    let mut file = wav_head(frames as u64, RATE, depth);
    write_samples(&all, depth, &mut file);
    file
}

fn tone(hertz: f64, i: i64) -> f64 {
    let turns = hertz * i as f64 / f64::from(RATE);
    kino_math::sin(turns * std::f64::consts::TAU)
}

fn sounding(file: &str, start: i64, from: i64, len: Option<i64>, gain: f32) -> Sounding {
    Sounding {
        number: 0,
        file: file.into(),
        start,
        from,
        len,
        gain: vec![(0, gain)],
        fades: [0; 2],
        faded: [0; 2],
        soft: [0; 2],
        bus: 0,
    }
}

fn heard(length: i64, sounds: Vec<Sounding>) -> Heard {
    let master = Joined { to: 0, gain: 1.0 };
    Heard {
        rate: RATE,
        length,
        buses: vec![master; 3],
        sounds,
    }
}

fn mixed(heard: &Heard, files: &[(&str, Vec<u8>)]) -> Vec<[f32; 2]> {
    let mut all = vec![[0.0; 2]; heard.length as usize];
    let wavs: Vec<Sound> = files.iter().map(|(_, is)| Sound::of(is).unwrap()).collect();
    let find = |name: &str| {
        let at = files.iter().position(|(is, _)| *is == name)?;
        Some((&wavs[at], &files[at].1[..], None))
    };
    Mixer::new(heard, 0..heard.length, &find).mix(0, &mut all);
    all
}

/// Two that lie over each other are the sum that a pencil gives, and nothing is anywhere else.
#[test]
fn two_sines_are_added() {
    let files = [
        ("a", sine(1000.0, 0.5, 48_000, Depth::Float)),
        ("b", sine(1000.0, 0.25, 48_000, Depth::TwentyFour)),
    ];
    let mut one = sounding("a", 100, 0, Some(20_000), 0.5);
    one.bus = 2;
    let list = heard(60_001, vec![one, sounding("b", 10_007, 5000, None, 1.0)]);
    let all = mixed(&list, &files);
    assert_eq!(all.len(), 60_001);
    let mut worst = 0.0_f64;
    for (i, [left, right]) in (0..).zip(&all) {
        let part = |from: i64, start: i64, end: i64, loud: f64| {
            let is_there = (start..end).contains(&i);
            if is_there {
                loud * tone(1000.0, i - start + from)
            } else {
                0.0
            }
        };
        let sum = part(0, 100, 20_100, 0.25) + part(5000, 10_007, 53_007, 0.25);
        worst = worst.max((f64::from(*left) - sum).abs());
        assert_eq!(left, right);
    }
    assert!(worst < 1e-6, "{worst}");
}

/// Louder and louder between two points, and the same before and after them.
#[test]
fn how_loud_it_is_goes_straight_between_points() {
    let mut file = wav_head(6000, RATE, Depth::Float);
    write_samples(&vec![1.0; 12_000], Depth::Float, &mut file);
    let mut one = sounding("a", 100, 500, None, 1.0);
    one.gain = vec![(1000, 0.0), (3000, 1.0)];
    let all = mixed(&heard(6000, vec![one]), &[("a", file)]);
    let at = [99, 100, 600, 1100, 1600, 2600, 2601, 5000, 5599, 5600].map(|at| all[at][0]);
    assert_eq!(at, [0.0, 0.0, 0.0, 0.25, 0.5, 1.0, 1.0, 1.0, 1.0, 0.0]);
}

/// The same power all the way where one goes and another one comes.
#[test]
fn it_comes_and_goes_with_the_same_power() {
    let all = vec![1.0; 2 * 48_000];
    let mut file = wav_head(48_000, RATE, Depth::Float);
    write_samples(&all, Depth::Float, &mut file);
    let mut goes = sounding("a", 0, 0, Some(10_000), 1.0);
    goes.fades = [0, 4000];
    let mut comes = sounding("a", 6000, 0, Some(10_000), 1.0);
    comes.fades = [4000, 0];
    let files = [("a", file)];
    let [goes, comes] = [goes, comes].map(|one| mixed(&heard(16_000, vec![one]), &files));
    for i in 0..16_000 {
        let [a, b] = [goes[i][0], comes[i][0]].map(f64::from);
        assert!((a * a + b * b - 1.0).abs() < 1e-6, "{i}: {a} {b}");
    }
    assert_eq!(
        [goes[6000][0], comes[6000][0], comes[10_000][0]],
        [1.0, 0.0, 1.0]
    );
}

/// What was read and is written again is the same file, whatever its numbers are.
#[test]
fn nothing_changes_on_the_way() {
    for depth in [Depth::Sixteen, Depth::TwentyFour, Depth::Float] {
        let file = sine(997.0, 0.9, 5000, depth);
        let wav = Wav::of(&file).unwrap();
        assert_eq!((wav.channels, wav.rate, wav.frames), (2, RATE, 5000));
        let mut all = vec![0.0; 10_000];
        wav.read(&file, 0, &mut all);
        let mut again = wav_head(5000, RATE, depth);
        assert_eq!(write_samples(&all, depth, &mut again), 0);
        assert!(file == again, "{depth:?}");
    }
    // One that is too loud is cut off, and that is said.
    let mut to = Vec::new();
    assert_eq!(
        write_samples(&[1.0, -1.0, 1.2, -3.0], Depth::Sixteen, &mut to),
        2
    );
    let all = to
        .as_chunks::<2>()
        .0
        .iter()
        .map(|two| i16::from_le_bytes(*two));
    assert_eq!(all.collect::<Vec<_>>(), [32_767, -32_768, 32_767, -32_768]);
}

/// So long that its sizes do not fit where they are in every other file.
#[test]
fn a_file_can_have_more_than_four_gigabytes() {
    let frames = 48_000 * 60 * 60 * 5;
    let head = wav_head(frames, RATE, Depth::TwentyFour);
    assert_eq!((&head[..4], &head[12..16]), (&b"RF64"[..], &b"ds64"[..]));
    let small = wav_head(48_000, RATE, Depth::TwentyFour);
    assert_eq!((&small[..4], head.len()), (&b"RIFF"[..], small.len()));
    // All that follows the first eight bytes.
    let all = u64::from_le_bytes(head[20..28].try_into().unwrap());
    assert_eq!(all, head.len() as u64 - 8 + frames * 6);
}

/// A file with other channels, numbers and parts, and all that people get wrong in it.
#[test]
fn files_of_others_are_read() {
    let part = |name: &str, len: u32, is: &[u8]| [name.as_bytes(), &len.to_le_bytes(), is].concat();
    let format = |kind: u16, channels: u16, bits: u16| {
        let block = channels * (bits / 8);
        let mut is = [kind, channels].map(u16::to_le_bytes).concat();
        is.extend(44_100_u32.to_le_bytes());
        is.extend((44_100 * u32::from(block)).to_le_bytes());
        is.extend([block, bits].map(u16::to_le_bytes).concat());
        part("fmt ", 16, &is)
    };
    let file = |parts: &[&[u8]]| [&b"RIFF\0\0\0\0WAVE"[..], &parts.concat()].concat();
    let read = |file: &[u8]| {
        let wav = Wav::of(file).unwrap();
        let mut all = vec![0.0; wav.channels * wav.frames as usize];
        wav.read(file, 0, &mut all);
        (wav.channels, all)
    };
    let one = format(1, 1, 8);
    let byte = (1, vec![-1.0, 0.0, 0.5]);
    let samples = [0, 128, 192];
    let data = part("data", 3, &samples);
    // Something with an odd length in front, with the empty byte after it.
    let note = part("LIST", 3, b"abc\0");
    assert_eq!(read(&file(&[&note, &one, &data])), byte);
    // What it is comes after the samples.
    assert_eq!(read(&file(&[&data, b"\0", &one])), byte);
    // It is longer than the file, nobody knew how long it would be, or nobody said it.
    for len in [4000, u32::MAX, 0] {
        assert_eq!(read(&file(&[&one, &part("data", len, &samples)])), byte);
    }
    // An empty one that is followed by something else stays empty.
    assert_eq!(read(&file(&[&one, &part("data", 0, &note)])), (1, vec![]));
    let float = part(
        "data",
        16,
        &[0.25_f64, f64::NAN].map(f64::to_le_bytes).concat(),
    );
    assert_eq!(
        read(&file(&[&format(3, 2, 64), &float])),
        (2, vec![0.25, 0.0])
    );
    let whole = part(
        "data",
        8,
        &[i32::MIN, 1 << 30].map(i32::to_le_bytes).concat(),
    );
    assert_eq!(
        read(&file(&[&format(1, 1, 32), &whole])),
        (1, vec![-1.0, 0.5])
    );

    for (bad, why) in [
        (file(&[&data]), "nothing in it says"),
        (file(&[&one]), "no samples"),
        (file(&[&format(0x55, 2, 16), &data]), "0x0055"),
        (file(&[&format(1, 0, 16), &data]), "0 channels"),
        (b"ID3\x04 and a song".to_vec(), "no WAV"),
        (b"RIFF".to_vec(), "no WAV"),
    ] {
        let is = Wav::of(&bad).unwrap_err();
        assert!(is.contains(why), "{is}");
    }
}

/// Sounds with more channels come out of two loudspeakers, and a voice is as loud as it was.
#[test]
fn many_channels_become_two() {
    let of = |channels: u16| {
        let mut file = wav_head(1, RATE, Depth::Sixteen);
        // Where they stand in one without anything special.
        let at = file.windows(4).position(|is| is == b"fmt ").unwrap() + 10;
        file[at..at + 2].copy_from_slice(&channels.to_le_bytes());
        file[at + 10..at + 12].copy_from_slice(&(channels * 2).to_le_bytes());
        Wav::of(&file).unwrap().sides()
    };
    let less = std::f32::consts::FRAC_1_SQRT_2;
    assert_eq!(of(1), [[1.0; 2]]);
    assert_eq!(of(2), [[1.0, 0.0], [0.0, 1.0]]);
    let six = [
        [1.0, 0.0],
        [0.0, 1.0],
        [less; 2],
        [0.0; 2],
        [less, 0.0],
        [0.0, less],
    ];
    assert_eq!(of(6), six);
}

/// Some sounds, wherever and however long they are.
fn some() -> impl Strategy<Value = Vec<Sounding>> {
    let one = (
        prop::sample::select(vec!["a", "b", "nothing"]),
        -3000_i64..9000,
        -200_i64..5000,
        prop::option::of(0_i64..6000),
        prop::collection::btree_map(-900_i64..5000, 0.0_f32..2.0, 0..5),
        [0_i64..3000, 0..3000],
        0_usize..4,
    );
    let one = one.prop_map(|(file, start, from, len, gain, fades, bus)| Sounding {
        fades,
        bus,
        gain: gain.into_iter().collect(),
        ..sounding(file, start, from, len, 1.0)
    });
    prop::collection::vec(one, 0..12)
}

proptest! {
    /// Whoever asks for a part of a film hears what is there in the whole.
    #[test]
    fn a_part_is_the_same_as_in_the_whole(
        sounds in some(),
        parts in prop::collection::vec(1_usize..1500, 1..20),
    ) {
        let files = [
            ("a", sine(440.0, 0.7, 4000, Depth::Sixteen)),
            ("b", sine(1234.0, 0.3, 3000, Depth::Float)),
        ];
        let wavs = files.each_ref().map(|(_, is)| Sound::of(is).unwrap());
        let find = |name: &str| {
            let at = files.iter().position(|(is, _)| *is == name)?;
            Some((&wavs[at], &files[at].1[..], None))
        };
        let mut list = heard(8000, sounds);
        list.buses[2] = Joined { to: 1, gain: 0.3 };
        let whole = mixed(&list, &files);
        let some = parts.iter().sum::<usize>() as i64;
        let mut mixer = Mixer::new(&list, 0..some, &find);
        let mut at = 0;
        for many in parts {
            let mut part = vec![[9.0; 2]; many.min(whole.len() - at)];
            mixer.mix(at as i64, &mut part);
            prop_assert_eq!(&part[..], &whole[at..at + part.len()]);
            at += part.len();
        }
    }

    /// Whatever is in a file, nothing stops.
    #[test]
    fn a_broken_file_is_no_end(
        depth in prop::sample::select(vec![Depth::Sixteen, Depth::TwentyFour, Depth::Float]),
        wrong in prop::collection::vec((0_usize..160, any::<u8>()), 1..6),
        keep in 0_usize..700,
        first in any::<i64>(),
    ) {
        let mut file = sine(1000.0, 0.5, 80, depth);
        for (at, is) in wrong {
            if let Some(byte) = file.get_mut(at) {
                *byte = is;
            }
        }
        file.truncate(keep);
        if let Ok(wav) = Wav::of(&file) {
            let mut all = vec![0.0; 3 * wav.channels];
            for first in [first, 0, wav.frames - 1] {
                wav.read(&file, first, &mut all);
                prop_assert!(all.iter().all(|x| x.is_finite()));
            }
        }
    }
}
