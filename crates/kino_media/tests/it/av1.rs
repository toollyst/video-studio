use std::fs::File;

use kino_media::{Av1, Color, Encoder, Source, read_mp4_head};

use crate::ffmpeg::{ask, pictures};
use crate::film;

/// What `ffprobe` finds, one `name=value` on every line.
fn probe(film: &std::path::Path, what: &str) -> Option<String> {
    let args = format!("-count_frames -of default=noprint_wrappers=1 -show_entries stream={what}");
    Some(String::from_utf8(ask("ffprobe", film, &args)?).unwrap())
}

#[test]
fn a_film_is_exactly_as_long_as_its_pictures() {
    let rates = [
        (24, 1),
        (25, 1),
        (30, 1),
        (60, 1),
        (24_000, 1001),
        (30_000, 1001),
    ];
    for (scale, step) in rates {
        let name = format!("length-{scale}.mp4");
        let film = film(&name, [64, 64], (scale, step), 120, |n, x, y| {
            [(n * 2) as u8, (x * 4) as u8, (y * 4) as u8]
        });
        let head = read_mp4_head(File::open(&film).unwrap()).unwrap();
        let duration = 120 * u64::from(step);
        assert_eq!((head.frames, head.timescale), (120, scale));
        assert_eq!((head.duration, head.color), (duration, Some(Color::SRGB)));
        assert_eq!((head.width, head.height), (64, 64));
        // A key frame every two seconds.
        let every = (2 * scale).div_ceil(step);
        let keys = (1..=120).filter(|n| (n - 1) % every == 0);
        assert!(keys.eq(head.keys), "{scale}");
        if let Some(said) = probe(&film, "nb_read_frames,time_base,duration_ts") {
            let expected =
                format!("time_base=1/{scale}\nduration_ts={duration}\nnb_read_frames=120\n");
            assert_eq!(said, expected);
        }
    }
}

#[test]
fn colours_stay_what_they_are() {
    // White, yellow, cyan, green, magenta, red, blue, black.
    let bar = |x: u32| [2, 4, 1].map(|bit| if (x / 40) & bit == 0 { 255 } else { 0 });
    let film = film("colours.mp4", [320, 180], (24, 1), 10, |_, x, _| bar(x));
    let Some(pictures) = pictures(&film, [320, 180]) else {
        return;
    };
    assert_eq!(pictures.len(), 10);
    for picture in pictures {
        for (first, c) in (0..320)
            .step_by(40)
            .flat_map(|x| (0..3).map(move |c| (x, c)))
        {
            let points = (4..176).flat_map(|y| (first + 4..first + 36).map(move |x| (x, y)));
            let (mut sum, mut count) = (0.0, 0.0);
            for (x, y) in points {
                sum += f64::from(picture[(y * 320 + x) * 3 + c]);
                count += 1.0;
            }
            let expected = f64::from(bar(first as u32)[c]);
            assert!((sum / count - expected).abs() <= 3.0, "{first} {c}");
        }
    }
    let what = "color_range,color_space,color_transfer,color_primaries";
    let expected = "color_range=tv
color_space=bt709
color_transfer=iec61966-2-1
color_primaries=bt709
";
    assert_eq!(probe(&film, what).unwrap(), expected);
}

/// `tests/videos/numbers.mp4` is a copy of this film, for the browser.
#[test]
fn pictures_stay_in_order() {
    // Seven bars that are the number of the picture: white is 1, the last bar is the ones.
    let film = film("numbers.mp4", [320, 180], (30, 1), 90, |n, x, _| {
        [((n >> (6 - (x / 46).min(6))) & 1) as u8 * 255; 3]
    });
    let head = read_mp4_head(File::open(&film).unwrap()).unwrap();
    assert_eq!(head.keys, [1, 61]);
    let Some(pictures) = pictures(&film, [320, 180]) else {
        return;
    };
    let number = |picture: &Vec<u8>| {
        let bars = (0..7).map(|bar| picture[(90 * 320 + bar * 46 + 23) * 3] > 127);
        bars.fold(0, |number, one| number * 2 + usize::from(one))
    };
    assert!(pictures.iter().map(number).eq(0..90));
}

#[test]
fn it_keeps_a_few_pictures_back_and_never_more() {
    let mut encoder = Av1::default();
    let rgba: Vec<u8> = (0..64 * 48 * 4).map(|n| (n * n / 7) as u8).collect();
    let picture = |height| Source::Memory {
        width: 64,
        height,
        rgba: &rgba[..64 * 4 * height as usize],
    };
    assert!(encoder.push(picture(48), 0).is_err() && encoder.finish().is_err());
    // Twice, because it can be used again.
    for _ in 0..2 {
        encoder.start(64, 48, (24, 1)).unwrap();
        assert!(encoder.push(picture(48), 1).is_err());
        assert!(encoder.push(picture(46), 0).is_err());
        let mut out = 0;
        for n in 0..60 {
            for piece in encoder.push(picture(48), n).unwrap() {
                assert_eq!((piece.number, piece.key), (out, out % 48 == 0));
                out += 1;
            }
            assert!(n + 1 - out <= 8, "{out} of {n}");
        }
        assert_eq!(out + encoder.finish().unwrap().len() as u64, 60);
    }
    // No pictures are a film too.
    encoder.start(64, 48, (24, 1)).unwrap();
    assert!(encoder.finish().unwrap().is_empty());
    assert_eq!(encoder.description().len(), 4);

    for (width, height) in [(65, 48), (64, 47), (14, 48), (64, 14), (65_536, 48)] {
        assert!(encoder.start(width, height, (24, 1)).is_err());
    }
    // Slower than a picture in two seconds, and faster than anything.
    for rate in [(1, 5), (u32::MAX, 1)] {
        encoder.start(64, 48, rate).unwrap();
        encoder.push(picture(48), 0).unwrap();
        assert_eq!(encoder.finish().unwrap().len(), 1);
    }
}
