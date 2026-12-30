use proptest::prelude::*;

use crate::aac::Aac;
use crate::{AacWriter, PACKET, aac_description};

/// Writes a sound in pieces of this length and reads it again.
fn again(rate: u32, sound: &[[f32; 2]], piece: usize) -> (Vec<Vec<u8>>, Vec<[f32; 2]>) {
    again_as(rate, sound, piece, 1.0)
}

fn again_as(
    rate: u32,
    sound: &[[f32; 2]],
    piece: usize,
    noise: f64,
) -> (Vec<Vec<u8>>, Vec<[f32; 2]>) {
    let mut to = AacWriter::new(rate, noise).unwrap();
    let mut packets = Vec::new();
    for some in sound.chunks(piece) {
        packets.extend(to.add(some));
    }
    packets.extend(to.finish());
    let mut reader = Aac::new(rate, 2).unwrap();
    let mut all = Vec::new();
    for (number, packet) in packets.iter().enumerate() {
        let mut both = [[0.0; 2]; PACKET];
        let is_whole = reader.next(packet, number, both.as_flattened_mut());
        assert!(
            is_whole && packet.len() <= 1536,
            "{number}: {}",
            packet.len()
        );
        all.extend(both);
    }
    assert_eq!(packets.len(), sound.len().div_ceil(PACKET) + 1);
    // The first packet is only there for the second one.
    all.drain(..PACKET);
    (packets, all)
}

fn tone(rate: u32, hertz: f64, at: usize) -> f64 {
    kino_math::sin(std::f64::consts::TAU * hertz * at as f64 / f64::from(rate))
}

/// How much louder something is than what is wrong with it, in decibels.
fn ratio(was: &[[f32; 2]], is: &[[f32; 2]]) -> f64 {
    let mut sums = [1e-12; 2];
    for (was, is) in was.as_flattened().iter().zip(is.as_flattened()) {
        sums[0] += f64::from(*was).powi(2);
        sums[1] += f64::from(is - was).powi(2);
    }
    3.0103 * kino_math::log2(sums[0] / sums[1])
}

#[test]
fn a_larger_file_is_nearer_to_the_sound() {
    let mut last = 1_u32;
    let sound: Vec<[f32; 2]> = (0..48_000)
        .map(|at| {
            last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = f64::from(last >> 16) / 65_536.0 - 0.5;
            let tones = [440.0, 3000.0].map(|hertz| tone(48_000, hertz, at) * 0.3);
            tones.map(|tone| (tone + noise * 0.05) as f32)
        })
        .collect();
    // Far too little and far too much are a file too, which is as good as one can be.
    let all = [1e9, 4.0, 1.0, 0.25, 1e-9].map(|noise| {
        let (packets, is) = again_as(48_000, &sound, 4800, noise);
        let bytes: usize = packets.iter().map(Vec::len).sum();
        (bytes, ratio(&sound, &is))
    });
    for (less, more) in all[1..].iter().zip(&all[2..4]) {
        assert!(more.0 > less.0 * 6 / 5 && more.1 > less.1 + 3.0, "{all:?}");
    }
    assert!(all[0].0 < all[1].0 && all[4].0 > all[3].0, "{all:?}");
    for none in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(AacWriter::new(48_000, none).is_none());
    }
}

#[test]
fn what_is_written_is_heard_when_it_was() {
    for (rate, description) in [
        (48_000, [0x11, 0x90]),
        (44_100, [0x12, 0x10]),
        (96_000, [0x10, 0x10]),
    ] {
        assert_eq!(aac_description(rate), Some(description));
        // Two tones, one on each side, and they begin and end in the middle of a packet.
        let sound: Vec<[f32; 2]> = (0..20_001)
            .map(|at| match at {
                2500..15_000 => [440.0, 3000.0].map(|hertz| (tone(rate, hertz, at) * 0.7) as f32),
                _ => [0.0; 2],
            })
            .collect();
        let (_, is) = again(rate, &sound, 777);
        let far = ratio(&sound, &is);
        assert!(far > 22.0, "{rate}: {far}");
        // One sample later or earlier it is something else.
        assert!(ratio(&sound[1..], &is) < far - 4.0 && ratio(&sound, &is[1..]) < far - 4.0);
    }
    assert!(AacWriter::new(44_000, 1.0).is_none() && aac_description(1).is_none());
}

#[test]
fn nothing_is_heard_long_before_it_begins() {
    let sound: Vec<[f32; 2]> = (0..60_000)
        .map(|at: usize| {
            let since = at % 7001;
            let loud = 0.8 * kino_math::pow(0.5, since as f64 / 60.0);
            [(tone(48_000, 2400.0, since) * loud) as f32; 2]
        })
        .collect();
    let (_, is) = again(48_000, &sound, 4096);
    for begins in (7001..60_000).step_by(7001) {
        // A short window is 256 samples long.
        let before = &is[begins - 1500..begins - 260];
        let most = before
            .as_flattened()
            .iter()
            .fold(0.0, |most: f32, x| most.max(x.abs()));
        assert!(most < 0.0005, "{begins}: {most}");
    }
}

/// Noise takes many bits, silence nearly none, and both sides alike take less than two others.
#[test]
fn it_takes_as_much_as_there_is_to_hear() {
    let mut dice = 1_u32;
    let mut noise = || {
        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(dice as i32) / f64::from(i32::MIN) * 0.3
    };
    let two: Vec<[f32; 2]> = (0..48_000)
        .map(|_| [noise() as f32, noise() as f32])
        .collect();
    let size = |sound: &[[f32; 2]]| {
        let (packets, _) = again(48_000, sound, 48_000);
        packets.iter().map(Vec::len).sum::<usize>() * 8 / 1000
    };
    let alike: Vec<_> = two.iter().map(|both| [both[0]; 2]).collect();
    let [two, alike, none] = [size(&two), size(&alike), size(&[[0.0; 2]; 48_000])];
    assert!((150..450).contains(&two), "{two} kbit/s");
    assert!(alike * 3 < two * 2 && none < 4, "{alike} and {none} kbit/s");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    /// Whatever sounds, the packets are whole and none is too large, and they are the same however
    /// the samples come.
    #[test]
    fn everything_can_be_written(
        parts in prop::collection::vec((0_u32..7, 1_usize..4000, -100.0_f64..0.0, 20.0..23_000.0), 1..8),
        piece in 1_usize..5000,
        seed in any::<u32>(),
    ) {
        let mut dice = seed;
        let mut sound: Vec<[f32; 2]> = Vec::new();
        for (kind, many, loud, hertz) in parts {
            let loud = kino_math::pow(10.0, loud / 20.0);
            for at in 0..many {
                dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let chance = f64::from(dice as i32) / f64::from(i32::MIN);
                let both = match kind {
                    0 => [0.0; 2],
                    1 => [chance, f64::from(dice.rotate_left(7) as i32) / f64::from(i32::MIN)],
                    2 => [tone(48_000, hertz, at).signum(); 2],
                    3 => [tone(48_000, hertz, at), 0.0],
                    4 => [1.0, -1.0],
                    5 => [chance.signum(), -chance.signum()],
                    _ => [f64::from(u8::from(at % 700 == 0)); 2],
                };
                sound.push(both.map(|x| (x * loud) as f32));
            }
        }
        let (packets, is) = again(48_000, &sound, piece);
        prop_assert!(packets == again(48_000, &sound, 100_000).0);
        prop_assert!(is.as_flattened().iter().all(|x| x.abs() < 4.0));
    }
}

/// A file can hold what is no number, and far too large ones. Then it goes on.
#[test]
fn what_is_no_number_is_silent() {
    for wrong in [
        f32::NAN,
        f32::INFINITY,
        f32::MIN,
        f32::MAX,
        f32::MIN_POSITIVE,
    ] {
        let mut sound = vec![[0.0; 2]; 9000];
        sound[3000..3010].fill([wrong, 0.5]);
        let (_, is) = again(48_000, &sound, 1000);
        assert!(is.as_flattened().iter().all(|x| x.is_finite()), "{wrong}");
    }
}
