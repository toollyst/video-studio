//! Films, as this crate writes them and as others read them.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod av1;
#[path = "../../../../tests/ffmpeg.rs"]
mod ffmpeg;
mod mp4;

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use kino_media::{Av1, Codec, Color, Encoder, Mp4Writer, Source, Track};

fn track([width, height]: [u32; 2], rate: (u32, u32)) -> Track {
    Track {
        width,
        height,
        rate,
        codec: Codec::Av1.boxes(),
        color: Color::SRGB,
        sound: None,
        tape: None,
        title: String::new(),
    }
}

/// A film in a file, with a colour for every point of every picture.
fn film(
    name: &str,
    size: [u32; 2],
    rate: (u32, u32),
    frames: u64,
    color: impl Fn(u64, u32, u32) -> [u8; 3],
) -> PathBuf {
    let [width, height] = size;
    let mut encoder = Av1::default();
    encoder.start(width, height, rate).unwrap();
    let mut mp4 = Mp4Writer::new(Cursor::new(Vec::new()), track(size, rate), frames).unwrap();
    for n in 0..frames {
        let points = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let rgba = points.flat_map(|(x, y)| {
            let [r, g, b] = color(n, x, y);
            [r, g, b, 255]
        });
        let rgba: Vec<_> = rgba.collect();
        let picture = Source::Memory {
            width,
            height,
            rgba: &rgba,
        };
        for piece in encoder.push(picture, n).unwrap() {
            mp4.piece(&piece).unwrap();
        }
    }
    for piece in encoder.finish().unwrap() {
        mp4.piece(&piece).unwrap();
    }
    let file = mp4.finish(&encoder.description()).unwrap().into_inner();
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::write(&path, file).unwrap();
    path
}
