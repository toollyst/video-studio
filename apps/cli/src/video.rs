//! `kino video`

use std::ffi::OsString;
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

use kino_media::{Av1, Color, Encoder, Mp4Writer, Piece, Source, Track, read_mp4_head};

use crate::args::Args;
use crate::new_file::NewFile;
use crate::picture::{Film, Studio, has_place, not_written};
use crate::{Stop, print};

pub fn video(args: &[OsString]) -> Result<(), Stop> {
    let args = Args::read(args, &["--from", "--to", "--size", "-o"], &[])?;
    let range = args.range()?;
    let size = args.size("--size")?;
    if let Some((what, why, fix)) = size.and_then(does_not_fit) {
        return Err(Stop::unable(what, why, fix));
    }
    let to = args.file(".mp4")?;

    let film = Film::open(&args.project)?;
    let all = film.frames.frames;
    let range = if all == 0 && range == [None, None] {
        eprintln!("the film has no frames");
        0..all
    } else {
        film.range(range)?
    };
    let size = size.unwrap_or(film.size);
    if let Some((what, why, fix)) = does_not_fit(size) {
        return Err(Stop::wrong(what, why, fix));
    }
    has_place(&to)?;

    let [width, height] = size;
    let track = Track {
        width,
        height,
        rate: film.rate.into(),
        codec: [*b"av01", *b"av1C"],
        color: Color::SRGB,
    };
    let (first, end) = (range.start, range.end);
    let frames = (end - first).unsigned_abs();
    let not_written = |why: String| not_written(&to, &why);
    let (new, file) = NewFile::create(&to).map_err(not_written)?;
    let mp4 = Mp4Writer::new(BufWriter::new(file), track, frames);
    let mut mp4 = mp4.map_err(not_written)?;

    let mut studio = Studio::new(&film, Some(size), None)?;
    let mut encoder = Av1::default();
    encoder
        .start(width, height, track.rate)
        .map_err(not_encoded)?;
    // One picture at a time, and what comes out goes into the file at once: a film may be longer
    // than what fits into the memory.
    let mut put = |pieces: Vec<Piece>| pieces.iter().try_for_each(|piece| mp4.piece(piece));
    for (number, n) in (0..).zip(range) {
        let picture = studio.picture(n)?;
        let picture = Source::Memory {
            width,
            height,
            rgba: &picture.rgba,
        };
        let pieces = encoder.push(picture, number).map_err(not_encoded)?;
        put(pieces).map_err(not_written)?;
    }
    put(encoder.finish().map_err(not_encoded)?).map_err(not_written)?;
    let file = mp4.finish(&encoder.description()).map_err(not_written)?;
    let file = file.into_inner().map_err(|e| not_written(e.to_string()))?;
    look_again(&new.beside, &track, frames).map_err(|why| {
        let what = format!("{} did not become what it should be", to.display());
        let fix = "this is a mistake in kino, please report it with this message";
        Stop::unable(what, why, fix)
    })?;
    new.commit(file).map_err(not_written)?;

    let which = match frames {
        0 => "0".into(),
        _ => format!("{first} to {}", end - 1),
    };
    let (seconds, to) = (seconds(frames, film.rate), to.display());
    let said = format!("frames {which} of {all}, {seconds} s, {width}x{height}: {to}\n");
    print(&said, "the answer")
}

/// What is wrong with a size, why, and what to do.
fn does_not_fit(size: [u32; 2]) -> Option<(String, &'static str, String)> {
    let fits = |side: u32| side.is_multiple_of(2) && (16..=65_534).contains(&side);
    if size.into_iter().all(fits) {
        return None;
    }
    // Next to an odd number there is always one that four divides, as all usual sizes are.
    let near = |side: u32| match fits(side) {
        true => side,
        false => (side.saturating_add(1) / 4 * 4).clamp(16, 65_532),
    };
    let [width, height] = size;
    let what = format!("a film cannot be {width}x{height}");
    let why = "it keeps one colour for two by two points, so both sides are even, and 16 to 65534";
    let fix = format!("add --size {}x{}", near(width), near(height));
    Some((what, why, fix))
}

fn not_encoded(why: String) -> Stop {
    Stop::unable("the film cannot be encoded", why, "try another --size")
}

/// Whether the file says of itself what was put into it.
fn look_again(file: &Path, track: &Track, frames: u64) -> Result<(), String> {
    let file = File::open(file).map_err(|e| e.to_string())?;
    let length = file.metadata().map_err(|e| e.to_string())?.len();
    let head = read_mp4_head(file)?;
    let (scale, step) = track.rate;
    let end = head.samples.last();
    let end = end.map_or(length, |(at, size)| at + u64::from(*size));
    let is = [head.frames, head.duration, head.timescale.into(), end];
    let expected = [frames, frames * u64::from(step), scale.into(), length];
    let is = (is, [head.width, head.height], head.color);
    let expected = (expected, [track.width, track.height], Some(track.color));
    if is == expected {
        return Ok(());
    }
    let what = "how many pictures, steps, steps in a second and bytes, which size and colours";
    Err(format!("{what}: it says {is:?} instead of {expected:?}"))
}

/// With three digits after the point, in whole numbers.
fn seconds(frames: u64, [rate, per]: [u32; 2]) -> String {
    let rate = u128::from(rate);
    let thousandths = (u128::from(frames) * u128::from(per) * 1000 + rate / 2) / rate;
    format!("{}.{:03}", thousandths / 1000, thousandths % 1000)
}
