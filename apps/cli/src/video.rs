//! `kino video`

use std::ffi::OsString;
use std::fs::File;
use std::io::BufWriter;

use kino_engine::{Depth, FilmSound, Folder, Packing, Parts, Quality, SoundFile, tape_of};
use kino_media::{
    Av1, Codec, Color, Encoder, Mp4Writer, Piece, SoundTrack, Source, Tape, Track, look_again,
};

use crate::args::Args;
use crate::new_file::NewFile;
use crate::picture::{Film, Progress, Studio, has_place, not_written};
use crate::sound::{give_files, say_what_is_wrong};
use crate::{Stop, film_is_wrong, print};

pub fn video(args: &[OsString]) -> Result<(), Stop> {
    let with = [
        "--shots",
        "--from",
        "--to",
        "--size",
        "--samples",
        "--ways",
        "--quality",
        "--sound",
        "-o",
    ];
    let args = Args::read(args, &with, &["--progress"])?;
    let ends = args.range()?;
    let size = args.size("--size")?;
    if let Some((what, why, fix)) = size.and_then(does_not_fit) {
        return Err(Stop::unable(what, why, fix));
    }
    let why = "a film becomes small to send it, large to go on working with it, or normal";
    let quality = args.word("--quality", Quality::named, why, "small")?;
    let quality = quality.unwrap_or_default();
    let why = "the sound is aac, which every program knows, or flac, of which nothing is lost";
    let packing = |name: &str| match name {
        "aac" => Some(Packing::Aac(quality)),
        "flac" => Some(Packing::Flac),
        _ => None,
    };
    let packing = args.word("--sound", packing, why, "flac")?;
    let packing = packing.unwrap_or(Packing::Aac(quality));
    let to = args.file(".mp4")?;

    let film = Film::open(&args.project)?;
    let all = film.frames.frames;
    let parts = if all == 0 && ends == [None, None] {
        eprintln!("the film has no frames");
        Parts::of(&film.frames, None, 0..0).map_err(film_is_wrong)?
    } else {
        film.parts(&args, ends)?
    };
    let size = size.unwrap_or(film.size);
    if let Some((what, why, fix)) = does_not_fit(size) {
        return Err(Stop::wrong(what, why, fix));
    }
    has_place(&to)?;

    let mut sound = sound_of(&film, &parts, packing)?;
    let [width, height] = size;
    let track = Track {
        width,
        height,
        rate: film.rate.into(),
        codec: Codec::Av1.boxes(),
        color: Color::SRGB,
        sound: sound.as_ref().map(|sound| SoundTrack {
            rate: sound.rate(),
            channels: 2,
            packet: sound.packet,
            before: sound.before,
            samples: sound.samples,
            is_flac: sound.is_flac,
            description: sound.description.clone(),
        }),
        tape: Tape::read(&tape_of(&film.project, film.id, &parts)),
        title: film.project.settings.name.clone(),
    };
    let frames = parts.frames().unsigned_abs();
    let not_written = |why: String| not_written(&to, &why);
    let (new, file) = NewFile::create(&to).map_err(not_written)?;
    let mp4 = Mp4Writer::new(BufWriter::new(file), track.clone(), frames);
    let mut mp4 = mp4.map_err(not_written)?;

    let mut studio = Studio::new(&film, (Some(size), args.quality()?), None)?;
    let mut encoder = Av1::new(match quality {
        Quality::Small => 120,
        Quality::Normal => 60,
        Quality::Large => 25,
    });
    encoder
        .start(width, height, track.rate)
        .map_err(not_encoded)?;
    // One picture at a time, and what comes out goes into the file at once: a film may be longer
    // than what fits into the memory.
    let folder = Folder::new(&film.folder);
    let mut stored = 0;
    let mut put = |pieces: Vec<Piece>| {
        for piece in pieces {
            // What is heard in a second comes before the pictures of it.
            while mp4.needs_sound(stored) {
                let Some(sound) = &mut sound else { break };
                give_files(&mut sound.file, &folder)?;
                let Some(packets) = sound.packets() else {
                    break;
                };
                mp4.sound(packets).map_err(not_written)?;
            }
            mp4.piece(&piece).map_err(not_written)?;
            stored += 1;
        }
        Ok(())
    };
    let mut progress = Progress::new(&args, frames);
    for (number, n) in (0..).zip(parts.each().iter().cloned().flatten()) {
        let picture = studio.picture(n)?;
        let picture = Source::Memory {
            width,
            height,
            rgba: &picture.rgba,
        };
        let pieces = encoder.push(picture, number).map_err(not_encoded)?;
        put(pieces)?;
        progress.done(true);
    }
    put(encoder.finish().map_err(not_encoded)?)?;
    if let Some(sound) = &mut sound {
        while sound.file.left() > 0 {
            give_files(&mut sound.file, &folder)?;
            let packets = sound.packets().unwrap_or_default();
            mp4.sound(packets).map_err(not_written)?;
        }
    }
    let file = mp4.finish(&encoder.description()).map_err(not_written)?;
    let file = file.into_inner().map_err(|e| not_written(e.to_string()))?;
    let again = File::open(&new.beside).map_err(|e| e.to_string());
    let again = again.and_then(|film| look_again(film, &track, frames));
    again.map_err(|why| {
        let what = format!("{} did not become what it should be", to.display());
        let fix = "this is a mistake in kino, please report it with this message";
        Stop::unable(what, why, fix)
    })?;
    new.commit(file).map_err(not_written)?;

    let which = parts.each().iter();
    let which = which.map(|part| format!("{} to {}", part.start, part.end - 1));
    let which: Vec<_> = which.collect();
    let which = match frames {
        0 => "0".into(),
        _ => which.join(", "),
    };
    let (seconds, to) = (seconds(frames, film.rate), to.display());
    let heard = match &sound {
        Some(sound) => {
            say_what_is_wrong(&sound.file, "");
            format!(", sounds: {}", sound.file.sounds)
        }
        None => String::new(),
    };
    let said = format!("frames {which} of {all}, {seconds} s, {width}x{height}{heard}: {to}\n");
    print(&said, "the answer")
}

/// What is heard in these frames, or `None` when nothing is.
fn sound_of(film: &Film, parts: &Parts, packing: Packing) -> Result<Option<FilmSound>, Stop> {
    if parts.frames() == 0 {
        return Ok(None);
    }
    let sound = SoundFile::new(
        &film.project,
        film.id,
        Some(parts),
        48_000,
        Depth::TwentyFour,
    );
    let sound = sound.map_err(|why| {
        let fix = "see what is wrong with: kino check";
        Stop::wrong("this film cannot be heard", why, fix)
    })?;
    if sound.files().is_empty() {
        say_what_is_wrong(&sound, "");
        return Ok(None);
    }
    Ok(FilmSound::new(sound, packing))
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

/// With three digits after the point, in whole numbers.
fn seconds(frames: u64, [rate, per]: [u32; 2]) -> String {
    let rate = u128::from(rate);
    let thousandths = (u128::from(frames) * u128::from(per) * 1000 + rate / 2) / rate;
    format!("{}.{:03}", thousandths / 1000, thousandths % 1000)
}
