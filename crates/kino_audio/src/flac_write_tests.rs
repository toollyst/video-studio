use std::io::Write;
use std::process::{Command, Stdio};

use proptest::prelude::*;

use crate::{Depth, FlacWriter, Reading, Sound, write_samples};

/// The file of a sound that is given in pieces of this size.
fn file(sound: &[[f32; 2]], depth: Depth, piece: usize) -> Vec<u8> {
    let mut to = FlacWriter::new(48_000, depth, sound.len() as u64).unwrap();
    let begins = to.head().len();
    let mut frames = Vec::new();
    for some in sound.chunks(piece) {
        frames.extend(to.add(some).concat());
    }
    frames.extend(to.finish().concat());
    assert_eq!(to.head().len(), begins);
    [to.head(), frames].concat()
}

/// The samples as they stand in a WAV file.
fn plain(sound: &[[f32; 2]], depth: Depth) -> Vec<u8> {
    let mut to = Vec::new();
    write_samples(sound.as_flattened(), depth, &mut to);
    to
}

fn read(bytes: &[u8]) -> Vec<[f32; 2]> {
    let sound = Sound::of(bytes).unwrap();
    let mut to = vec![[0.0; 2]; sound.frames as usize];
    Reading::new(&sound, bytes, None).read(0, to.as_flattened_mut());
    to
}

/// What ffmpeg makes of it, or `None` when there is no ffmpeg. It says so when the sum of all
/// samples or of a frame is wrong.
fn theirs(bytes: &[u8], depth: Depth) -> Option<Vec<u8>> {
    let form = if depth == Depth::Sixteen {
        "s16le"
    } else {
        "s24le"
    };
    let mut ffmpeg = Command::new("ffmpeg")
        .args(["-v", "error", "-xerror", "-err_detect", "crccheck+explode"])
        .args(["-f", "flac", "-i", "-", "-f", form, "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let mut to = ffmpeg.stdin.take()?;
    let bytes = bytes.to_vec();
    let writes = std::thread::spawn(move || to.write_all(&bytes));
    let is = ffmpeg.wait_with_output().ok()?;
    writes.join().ok()?.ok()?;
    assert_eq!(String::from_utf8_lossy(&is.stderr), "");
    Some(is.stdout)
}

fn noise(seed: u32) -> impl FnMut() -> f32 {
    let mut last = seed | 1;
    move || {
        last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((last >> 8) as f32 / 8_388_608.0) - 1.0
    }
}

#[test]
fn nothing_of_a_sound_is_lost() {
    let mut any = noise(5);
    let tone = |at: usize, hertz: f64| kino_math::sin(at as f64 * hertz / 7639.437) as f32;
    let sounds: [Vec<[f32; 2]>; 7] = [
        vec![[0.0; 2]; 10_000],
        vec![[1.0, -1.0]; 4097],
        vec![[0.25, -0.5]],
        (0..9000).map(|_| [any(), any()]).collect(),
        (0..30_000)
            .map(|at| [tone(at, 440.0) * 0.5, tone(at, 441.0) * 0.4])
            .collect(),
        // The loudest there is, up and down.
        (0..5000)
            .map(|at| {
                if at % 2 == 0 {
                    [1.0, -1.0]
                } else {
                    [-1.0, 1.0]
                }
            })
            .collect(),
        // From a file with 16 bits.
        (0..8192)
            .map(|at| [(tone(at, 300.0) * 9000.0).round() / 32_768.0; 2])
            .collect(),
    ];
    for (n, sound) in sounds.iter().enumerate() {
        for depth in [Depth::Sixteen, Depth::TwentyFour] {
            let is = file(sound, depth, 1000);
            assert_eq!(is, file(sound, depth, 48_000), "{n}");
            let was = plain(sound, depth);
            assert!(plain(&read(&is), depth) == was, "{n} {depth:?}");
            assert!(is.len() < was.len() + 80, "{n} {depth:?}: {}", is.len());
            if let Some(theirs) = theirs(&is, depth) {
                assert!(theirs == was, "{n} {depth:?} with ffmpeg");
            }
        }
    }
    // What is not there takes no room.
    let [fine, rough] =
        [Depth::TwentyFour, Depth::Sixteen].map(|depth| file(&sounds[6], depth, 1000));
    assert!(fine.len() < rough.len() + 40);
    assert!(FlacWriter::new(48_000, Depth::Float, 1).is_none());
}

#[test]
fn the_file_says_what_is_in_it() {
    let sound = vec![[0.5, 0.25]; 5000];
    let is = file(&sound, Depth::Sixteen, 5000);
    let [least, most] = [12, 15].map(|at| u32::from_be_bytes([0, is[at], is[at + 1], is[at + 2]]));
    // Two frames, and each of them says how large it is.
    assert_eq!((least + most) as usize, is.len() - 42);
    let sum = <md5::Md5 as md5::Digest>::digest(plain(&sound, Depth::Sixteen));
    assert_eq!(is[26..42], sum[..]);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn any_sound_stays_as_it_is(
        seed: u32,
        parts in prop::collection::vec((0_u8..6, 1_usize..3000, 0_u32..24), 1..6),
        fine: bool,
    ) {
        let mut any = noise(seed);
        let mut sound = Vec::new();
        for (kind, many, bits) in parts {
            let quiet = 0.5_f32.powi(bits as i32);
            let mut last = [0.0_f32; 2];
            for at in 0..many {
                last = match kind {
                    0 => [0.0; 2],
                    1 => [any() * quiet, any() * quiet],
                    2 => [any() * quiet; 2],
                    3 => last.map(|x| (x + any() * quiet).clamp(-1.0, 1.0)),
                    4 => [if at % 7 == 0 { 1.0 } else { -1.0 }, quiet],
                    _ => [quiet, -quiet],
                };
                sound.push(last);
            }
        }
        let depth = if fine { Depth::TwentyFour } else { Depth::Sixteen };
        let is = file(&sound, depth, 4000);
        let was = plain(&sound, depth);
        prop_assert!(plain(&read(&is), depth) == was);
        if seed % 16 == 0 && let Some(theirs) = theirs(&is, depth) {
            prop_assert!(theirs == was);
        }
    }
}
