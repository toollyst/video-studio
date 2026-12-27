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
fn with_sounds(folder: &Path) {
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
        beside.lines().count() == 1 && beside.contains(".wav is missing"),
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
        ("sound p -o a.mp3", ".wav"),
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
