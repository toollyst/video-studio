//! `kino sound`, and `kino add` with a sound.

use std::fs;
use std::path::Path;

use crate::ffmpeg::ask;
use crate::pictures::{answer, changed, kino, said};
use crate::{fresh, run};

/// One side with 16 bits, as any recorder writes it. `at` gives every sample.
fn wav(rate: u32, count: u32, at: impl Fn(i32) -> i16) -> Vec<u8> {
    let mut file = b"RIFF".to_vec();
    file.extend((36 + count * 2).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend([rate, rate * 2].map(u32::to_le_bytes).as_flattened());
    file.extend(b"\x02\0\x10\0data");
    file.extend((count * 2).to_le_bytes());
    file.extend((0..count as i32).flat_map(|i| at(i).to_le_bytes()));
    file
}

fn low(i: i32) -> i16 {
    (i % 200 * 100 - 10_000) as i16
}

fn high(i: i32) -> i16 {
    (i % 17 * 500 - 4000) as i16
}

/// The two shots with two sounds over each other, from the first second on and half a second
/// later.
pub fn with_sounds(folder: &Path) {
    changed(&folder.join("p"), &[]);
    fs::write(folder.join("low.wav"), wav(48_000, 72_000, low)).unwrap();
    fs::write(folder.join("high.wav"), wav(48_000, 48_000, high)).unwrap();
    let said = answer(folder, "add p low.wav high.wav");
    let mut hashes = said.lines().map(|line| {
        assert!(
            line.contains(r#""rate":48000,"channels":1,"bits":16,"float":false"#),
            "{line}"
        );
        line.split('"').nth(3).unwrap()
    });
    let film = r#""film":"fi_01kdvdna01e008000000000001""#;
    let mut clip = |at: i64| {
        let asset = hashes.next().unwrap();
        format!(r#"audio.addClip {{{film},"track":"$track","asset":"{asset}","at":{at}}}"#)
    };
    let commands = [
        format!(r#"track = audio.addTrack {{{film},"name":"Doors","bus":"effects"}}"#),
        clip(705_600_000),
        clip(705_600_000 + 352_800_000),
    ];
    fs::write(folder.join("c.txt"), commands.join("\n")).unwrap();
    assert_eq!(run(&folder.join("p"), &folder.join("c.txt")).0, 0);
}

/// What another program reads is what a pencil gives, in every kind of file.
#[test]
fn a_film_gives_its_sounds_as_one_file() {
    let folder = fresh("sound");
    with_sounds(&folder);
    let sum = |i: i32| {
        let part = |from: i32, count: i32, at: fn(i32) -> i16| match i - from {
            i if (0..count).contains(&i) => i32::from(at(i)),
            _ => 0,
        };
        part(48_000, 72_000, low) + part(72_000, 48_000, high)
    };
    for (bits, codec) in [(16, "pcm_s16le"), (24, "pcm_s24le"), (32, "pcm_f32le")] {
        let words = format!("sound p --bits {bits} -o a.wav");
        let line = "sounds: 2, 4.000 s, 48000 samples in a second: a.wav\n";
        assert_eq!(answer(&folder, &words), line);
        let args = "-show_entries stream=codec_name,sample_rate,channels -of csv=p=0";
        let Some(is) = ask("ffprobe", &folder.join("a.wav"), args) else {
            return;
        };
        assert_eq!(
            str::from_utf8(&is).unwrap().trim(),
            format!("{codec},48000,2")
        );
        let read = ask("ffmpeg", &folder.join("a.wav"), "-f s32le -").unwrap();
        let read = read
            .as_chunks::<4>()
            .0
            .iter()
            .map(|x| i32::from_le_bytes(*x));
        let read: Vec<_> = read.collect();
        assert_eq!(read.len(), 192_000 * 2);
        for (i, both) in (0..).zip(read.as_chunks::<2>().0) {
            assert_eq!(*both, [sum(i) << 16; 2], "{bits} bits, {i}");
        }
    }
    // Frames 30 to 59 are the samples from 60,000 to 119,999.
    let whole = fs::read(folder.join("a.wav")).unwrap();
    answer(&folder, "sound p --bits 32 --from 30 --to 59 -o part.wav");
    let part = fs::read(folder.join("part.wav")).unwrap();
    let head = whole.len() - 192_000 * 8;
    assert!(part[head..] == whole[head + 60_000 * 8..head + 120_000 * 8]);
}

/// Alone and with its pictures: the very same samples, in fewer bytes.
#[test]
fn a_flac_has_every_sample() {
    let folder = fresh("flac");
    with_sounds(&folder);
    let samples = |file: &str, form: &str| {
        ask(
            "ffmpeg",
            &folder.join(file),
            &format!("-xerror -vn -f {form} -"),
        )
    };
    for (bits, form) in [(16, "s16le"), (24, "s24le")] {
        for part in ["", " --from 30 --to 59"] {
            for file in ["a.wav", "a.flac"] {
                answer(&folder, &format!("sound p --bits {bits}{part} -o {file}"));
            }
            let Some(is) = samples("a.flac", form) else {
                return;
            };
            assert!(is == samples("a.wav", form).unwrap(), "{bits}{part}");
            let [flac, wav] = ["a.flac", "a.wav"].map(|file| fs::read(folder.join(file)).unwrap());
            assert!(
                flac.len() * 2 < wav.len(),
                "{} of {}",
                flac.len(),
                wav.len()
            );
            // What it says about itself is the sum of all samples, which ffmpeg does not look at.
            assert!(flac[26..42].iter().any(|byte| *byte != 0));
        }
    }
    let words = "video p --size 64x36 --sound flac --from 30 --to 59 -o a.mp4";
    assert!(answer(&folder, words).contains("sounds: 2"));
    let args = "-show_entries stream=codec_name,duration,bits_per_raw_sample -of csv=p=0";
    let is = ask("ffprobe", &folder.join("a.mp4"), args).unwrap();
    let is = str::from_utf8(&is).unwrap();
    assert!(is.contains("flac,1.250000,24"), "{is}");
    let [is, was] = ["a.mp4", "a.wav"].map(|file| samples(file, "s24le").unwrap());
    assert_eq!((is.len(), was.len()), (60_000 * 6, 60_000 * 6));
    assert!(is == was);
}

/// The sound in a film is the one of `kino sound`, at the same moment and nearly the same.
#[test]
fn a_film_has_its_sounds_in_it() {
    let folder = fresh("film-with-sound");
    with_sounds(&folder);
    for (part, seconds, samples) in [
        ("", "4.000", 192_000),
        (" --from 30 --to 59", "1.250", 60_000),
    ] {
        let film = answer(&folder, &format!("video p --size 64x36{part} -o a.mp4"));
        assert!(
            film.contains(&format!("{seconds} s, 64x36, sounds: 2: a.mp4")),
            "{film}"
        );
        answer(&folder, &format!("sound p{part} --bits 32 -o a.wav"));
        // What the pictures are called is one more, and no codec.
        let args = "-show_entries stream=codec_name,duration -of csv=p=0";
        let Some(is) = ask("ffprobe", &folder.join("a.mp4"), args) else {
            return;
        };
        let expected = format!("av1,{seconds}000 aac,{seconds}000");
        let is = str::from_utf8(&is).unwrap().split_whitespace();
        assert_eq!(is.take(2).collect::<Vec<_>>().join(" "), expected);
        let [is, was] = ["a.mp4", "a.wav"].map(|file| {
            let bytes = ask("ffmpeg", &folder.join(file), "-vn -f f32le -").unwrap();
            let all = bytes.as_chunks::<4>().0.iter();
            all.map(|x| f64::from(f32::from_le_bytes(*x)))
                .collect::<Vec<_>>()
        });
        assert_eq!(was.len(), samples * 2);
        // Some leave the rest of the last packet there.
        assert!(
            (was.len()..was.len() + 2048).contains(&is.len()),
            "{}",
            is.len()
        );
        let wrong = |late: usize| {
            let both = is[late * 2..].iter().zip(&was);
            both.map(|(is, was)| (is - was) * (is - was)).sum::<f64>()
        };
        let all: f64 = was.iter().map(|x| x * x).sum();
        assert!(wrong(0) < all / 100.0, "{} of {all}", wrong(0));
        assert!(wrong(0) < wrong(1), "it is a sample too late");
    }
    // The pictures and the sounds become smaller and larger, and it is the same film.
    let sizes = ["small", "normal", "large"].map(|quality| {
        let words = format!(
            "video p --size 320x180 --from 20 --to 43 --quality {quality} -o {quality}.mp4"
        );
        answer(&folder, &words);
        let args = "-show_entries packet=codec_type,size -of csv=p=0";
        let is = ask("ffprobe", &folder.join(format!("{quality}.mp4")), args).unwrap();
        ["video", "audio"].map(|kind| {
            let lines = str::from_utf8(&is).unwrap().lines();
            let sizes = lines.filter_map(|line| line.strip_prefix(kind)?.strip_prefix(','));
            let sizes = sizes.map(|size| size.trim_matches(',').parse::<u32>().unwrap());
            sizes.sum::<u32>()
        })
    });
    for kind in [0, 1] {
        assert!(sizes.is_sorted_by(|a, b| a[kind] < b[kind]), "{sizes:?}");
    }
    answer(&folder, "video p --size 320x180 --from 20 --to 43 -o a.mp4");
    let [is, normal] = ["a.mp4", "normal.mp4"].map(|file| fs::read(folder.join(file)).unwrap());
    assert!(is == normal);
    // One that is missing is said here too.
    let sounds: Vec<_> = crate::files(&folder.join("p/assets")).into_keys().collect();
    for file in sounds {
        fs::remove_file(folder.join("p/assets").join(file)).unwrap();
    }
    let (number, answer, beside) = said(&mut kino(&folder, "video p --size 64x36 --to 3 -o b.mp4"));
    assert!(
        number == 0 && !answer.contains("sounds"),
        "{answer}{beside}"
    );
    let (number, answer, beside) = said(&mut kino(&folder, "video p --size 64x36 -o b.mp4"));
    assert!(number == 0 && answer.contains("sounds: 0"), "{answer}");
    assert_eq!(beside.matches("is missing").count(), 2, "{beside}");
}

#[test]
fn what_is_not_heard_is_said_beside_the_answer() {
    let folder = fresh("silent");
    with_sounds(&folder);
    let assets = folder.join("p/assets");
    let is_low = |path: &Path| fs::metadata(path).unwrap().len() > 100_000;
    for part in fs::read_dir(&assets).unwrap() {
        for file in fs::read_dir(part.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            if is_low(&path) {
                fs::remove_file(path).unwrap();
            }
        }
    }
    let (number, answer, beside) = said(&mut kino(&folder, "sound p -o a.wav"));
    assert_eq!((number, &answer[..10]), (0, "sounds: 1,"));
    assert!(
        beside.lines().count() == 1 && beside.contains(".* is missing"),
        "{beside}"
    );

    fs::write(folder.join("cut.wav"), b"RIFF\0\0\0\0WAVEfmt ").unwrap();
    fs::write(folder.join("text.wav"), b"no sound").unwrap();
    for (words, why) in [
        (
            "sound p --rate 44100 -o a.wav",
            "48000 samples in a second, or 96000",
        ),
        ("sound p --bits 8 -o a.wav", "16 or 24 bits"),
        ("sound p -o a.mp3", ".wav or .flac"),
        ("sound p --bits 32 -o a.flac", "have no point"),
        ("sound p --from 96 -o a.wav", "96"),
        ("add p cut.wav", "cut.wav"),
        ("add p text.wav", "text.wav"),
    ] {
        let (number, answer, beside) = said(&mut kino(&folder, words));
        assert!(
            number != 0 && answer.is_empty() && beside.contains(why),
            "{words}: {beside}"
        );
    }
}
