//! `kino video`.

use std::fs::{self, File};
use std::io::Cursor;
use std::path::Path;

use kino_media::{Mp4Head, read_mp4_head, read_png};

use crate::ffmpeg::{ask, pictures};
use crate::pictures::{SHOTS, answer, changed, has_card, kino, said, without_card};
use crate::sound::with_sounds;
use crate::{fresh, run};

fn head(film: &Path) -> Mp4Head {
    read_mp4_head(File::open(film).unwrap()).unwrap()
}

/// How near two pictures are to each other, in decibels. The first one has no opacity.
fn psnr(rgb: &[u8], rgba: &[u8]) -> f64 {
    let (rgb, rgba) = (rgb.as_chunks::<3>().0, rgba.as_chunks::<4>().0);
    assert_eq!(rgb.len(), rgba.len());
    let points = rgb.iter().flatten().zip(rgba.iter().flat_map(|p| &p[..3]));
    let sum: f64 = points.map(|(a, b)| f64::from(a.abs_diff(*b)).powi(2)).sum();
    10.0 * (255.0 * 255.0 / (sum / (rgb.len() * 3) as f64)).log10()
}

/// Every one of these pictures has to look like the frame with that number as a PNG.
fn look_alike(folder: &Path, size: &str, pictures: &[(&Vec<u8>, usize)]) {
    for (picture, n) in pictures {
        let words = format!("picture {{}} --frame {n} --size {size} -o a.PNG");
        answer(folder, &words);
        looks_like(picture, *n, &folder.join("a.PNG"));
    }
}

fn looks_like(picture: &[u8], n: usize, file: &Path) {
    let (_, _, rgba) = read_png(Cursor::new(fs::read(file).unwrap())).unwrap();
    let near = psnr(picture, &rgba);
    assert!(near > 38.0, "{n}: {near}");
}

#[test]
fn a_film_has_the_same_pictures_as_the_png_files() {
    let folder = fresh("video");
    if !has_card(&folder) {
        return;
    }
    // Small and few, because all of it is drawn and packed without a graphics card in CI.
    let words = "video {} --size 320x180 -o all.mp4";
    let line = "frames 0 to 95 of 96, 4.000 s, 320x180: all.mp4\n";
    assert_eq!(answer(&folder, words), line);
    let Some(all) = pictures(&folder.join("all.mp4"), [320, 180]) else {
        return;
    };
    assert_eq!(all.len(), 96);
    let mut dice = 1_u64;
    let random = std::iter::repeat_with(|| {
        dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (dice >> 33) as usize % 96
    });
    let random: Vec<_> = random.take(5).map(|n| (&all[n], n)).collect();
    look_alike(&folder, "320x180", &random);
}

#[test]
fn a_part_of_a_film_begins_and_ends_where_it_was_told_to() {
    let folder = fresh("video-part");
    if !has_card(&folder) {
        return;
    }
    let words = "video {} --from 50 --to 69 --size 1280x720 -o part.MP4";
    let line = "frames 50 to 69 of 96, 0.833 s, 1280x720: part.MP4\n";
    assert_eq!(answer(&folder, words), line);
    let film = folder.join("part.MP4");
    let part = head(&film);
    assert_eq!((part.frames, part.timescale, part.duration), (20, 24, 20));
    // This one and the picture of `has_card`.
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
    let Some(part) = pictures(&film, [1280, 720]) else {
        return;
    };
    assert_eq!(part.len(), 20);
    // Many in a row are the same as each by itself, as another test says, and sooner there.
    answer(
        &folder,
        "pictures {} --from 50 --to 69 --size 1280x720 -o row",
    );
    for (picture, n) in part.iter().zip(50..) {
        looks_like(picture, n, &folder.join(format!("row/film-{n:06}.png")));
    }
}

/// The first and the last of three shots: both have the pictures and the sound that they have in
/// the whole film, and the film says what it is and what its first picture is called.
#[test]
fn some_shots_of_a_film_are_a_film() {
    let folder = fresh("some-shots");
    if !has_card(&folder) {
        return;
    }
    with_sounds(&folder);
    let film = "\"film\":\"fi_01kdvdna01e008000000000001\"";
    let commands = format!(
        "film.setFormat {{{film},\"startTimecode\":\"01:00:00:00\"}}
shot.split {{{film},\"t\":{}}}",
        36 * 29_400_000,
    );
    fs::write(folder.join("c.txt"), commands).unwrap();
    assert_eq!(run(&folder.join("p"), &folder.join("c.txt")).0, 0);
    let table = answer(&folder, "frames p");
    let shot = |frame: usize| table.lines().nth(frame + 1)?.split('\t').nth(1);
    let [first, last] = [0, 60].map(|frame| shot(frame).unwrap());
    assert!(shot(35) == Some(first) && shot(36) != shot(35) && shot(59) != Some(last));

    let words = format!("p --shots {last},{first}");
    let size = "--size 320x180 -o a.mp4";
    let said = answer(&folder, &format!("video {words} {size}"));
    let line = "frames 0 to 35, 60 to 95 of 96, 3.000 s, 320x180, sounds: 2: a.mp4\n";
    assert_eq!(said, line);
    answer(&folder, &format!("sound {words} -o a.wav"));
    answer(&folder, "sound p -o all.wav");
    let [part, all] = ["a.wav", "all.wav"].map(|file| fs::read(folder.join(file)).unwrap());
    let head = part.len() - 3 * 48_000 * 6;
    let [end, from] = [36, 60].map(|frame| head + frame * 2000 * 6);
    assert!(part[head..] == [&all[head..end], &all[from..]].concat());

    let named = |file: &str, name: &str| {
        let args = "-show_entries stream_tags=timecode:format_tags=title -of csv=p=0";
        let is = ask("ffprobe", &folder.join(file), args)?;
        let is = String::from_utf8(is).unwrap();
        assert!(is.contains(name) && is.contains("Two shots"), "{is}");
        Some(())
    };
    let Some(()) = named("a.mp4", "01:00:00:00") else {
        return;
    };
    let pictures = pictures(&folder.join("a.mp4"), [320, 180]).unwrap();
    assert_eq!(pictures.len(), 72);
    let some: Vec<_> = [(0, 0), (35, 35), (36, 60), (71, 95)].into();
    let some: Vec<_> = some.iter().map(|(n, is)| (&pictures[*n], *is)).collect();
    look_alike(&folder.join("p"), "320x180", &some);

    // The numbers of the pictures stay those of the film.
    let words = format!("p --shots {last} --from 40 --to 61 --size 64x36");
    let said = answer(&folder, &format!("pictures {words} -o all"));
    assert_eq!(said, "drawn: 2, already there: 0\n");
    for name in ["film-000060.png", "film-000061.png"] {
        assert!(folder.join("all").join(name).exists());
    }
    answer(&folder, &format!("video {words} -o b.mp4"));
    named("b.mp4", "01:00:02:12");
}

#[test]
fn it_says_how_far_it_is_when_somebody_wants_to_know() {
    let folder = fresh("video-progress");
    if !has_card(&folder) {
        return;
    }
    let lines = |beside: &str, all: usize| {
        let lines: Vec<_> = beside.lines().collect();
        assert_eq!(lines.len(), all, "{beside}");
        for (at, line) in lines.iter().enumerate() {
            let rest = line
                .strip_prefix(&format!("{} of {all}, ", at + 1))
                .unwrap();
            assert_eq!(rest == "measuring", at < 2, "{line}");
            assert!(at < 2 || rest.ends_with(" s left"), "{line}");
        }
    };
    let part = "--from 50 --to 57 --size 64x36";
    for (words, made) in [
        ("video {} -o a.mp4", "a.mp4"),
        ("pictures {} --again -o a", "a/film-000053.png"),
    ] {
        let words = format!("{words} {part}");
        let quiet = answer(&folder, &words);
        let first = fs::read(folder.join(made)).unwrap();
        let (number, said, beside) = said(&mut kino(&folder, &format!("{words} --progress")));
        assert_eq!((number, said), (0, quiet));
        lines(&beside, 8);
        assert!(fs::read(folder.join(made)).unwrap() == first);
    }
}

#[test]
fn one_picture_is_a_film_and_none_as_well() {
    let folder = fresh("video-short");
    let [first, second] = ["\"length\":1764000000", "\"length\":1058400000"];
    let nothing = "\"length\":0";
    let changes = [(SHOTS, first, nothing), (SHOTS, second, nothing)];
    changed(&folder.join("empty"), &changes);
    let words = "video empty --size 64x36 -o none.mp4";
    let (number, line, beside) = said(without_card(&mut kino(&folder, words)));
    assert_eq!((number, &*beside), (0, "the film has no frames\n"));
    assert_eq!(line, "frames 0 of 0, 0.000 s, 64x36: none.mp4\n");
    let none = head(&folder.join("none.mp4"));
    assert_eq!((none.frames, none.duration, none.width), (0, 0, 64));
    // That is said before anything is drawn, not after hours.
    fs::create_dir_all(folder.join("folder.mp4")).unwrap();
    for words in ["video {} -o folder.mp4", "video empty -o folder.mp4"] {
        let (number, _, beside) = said(without_card(&mut kino(&folder, words)));
        assert_eq!(number, 2);
        assert!(
            beside.contains("folder.mp4 cannot be written\n"),
            "{beside}"
        );
    }
    let words = "video empty --from 0 -o no.mp4";
    assert_eq!(said(&mut kino(&folder, words)).0, 1);
    assert!(!folder.join("no.mp4").exists());

    if !has_card(&folder) {
        return;
    }
    let one = folder.join("one.mp4");
    // What was there under the name before is gone.
    fs::write(&one, "old").unwrap();
    let words = "video {} --from 5 --to 5 --size 64x36 -o one.mp4";
    let line = "frames 5 to 5 of 96, 0.042 s, 64x36: one.mp4\n";
    assert_eq!(answer(&folder, words), line);
    assert_eq!((head(&one).frames, head(&one).keys), (1, vec![1]));
    assert!(pictures(&one, [64, 36]).is_none_or(|pictures| pictures.len() == 1));
}

/// Linux says how much memory a program had at most.
#[cfg(target_os = "linux")]
#[test]
fn a_long_film_needs_no_more_memory_than_a_short_one() {
    let folder = fresh("video-memory");
    if !has_card(&folder) {
        return;
    }
    // 140 frames instead of 36. All the pictures it has more than the short one are 90 MB.
    let change = (SHOTS, "\"length\":1058400000", "\"length\":4116000000");
    changed(&folder.join("long"), &[change]);
    let most = |words: &str| {
        let mut kino = kino(&folder, &format!("video long --size 480x272 {words}"));
        let mut kino = kino.stdout(std::process::Stdio::null()).spawn().unwrap();
        let status = format!("/proc/{}/status", kino.id());
        let mut most = 0;
        while kino.try_wait().unwrap().is_none() {
            let text = fs::read_to_string(&status).unwrap_or_default();
            let line = text.lines().find_map(|line| line.strip_prefix("VmHWM:"));
            let kilobytes = line.and_then(|line| line.trim().strip_suffix(" kB"));
            most = kilobytes.map_or(most, |number| number.parse::<u64>().unwrap());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(kino.wait().unwrap().success() && most > 0);
        most
    };
    let (short, long) = (most("--to 29 -o short.mp4"), most("-o long.mp4"));
    assert_eq!(head(&folder.join("long.mp4")).frames, 200);
    assert!(long < short + 30_000, "{short} and {long} kB");
}
