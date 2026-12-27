//! `kino sound`

use std::ffi::OsString;
use std::io::{BufWriter, Write};

use kino_engine::{Depth, Folder, SoundFile, first_film, sound_paths};

use crate::args::Args;
use crate::new_file::NewFile;
use crate::picture::{Film, has_place, not_written};
use crate::{Stop, print};

pub fn sound(args: &[OsString]) -> Result<(), Stop> {
    let args = Args::read(args, &["--from", "--to", "--rate", "--bits", "-o"], &[])?;
    let range = args.range()?;
    let why = "a film has 48000 samples in a second, or 96000";
    let rate = args.one_of("--rate", &[(48_000, 48_000), (96_000, 96_000)], why)?;
    let rate: u32 = rate.unwrap_or(48_000);
    let all = [
        (16, Depth::Sixteen),
        (24, Depth::TwentyFour),
        (32, Depth::Float),
    ];
    let why = "a sample has 16 or 24 bits, or 32 with a point in it";
    let depth = args.one_of("--bits", &all, why)?.unwrap_or_default();
    let to = args.file(".wav")?;

    let film = Film::open(&args.project)?;
    let range = film.range(range)?;
    has_place(&to)?;
    let id = first_film(&film.project).unwrap_or_default();
    let times = [range.start, range.end].map(|frame| Some(film.frames.rate.start_of(frame)));
    let sound = SoundFile::new(&film.project, id, times, rate, depth);
    let mut sound = sound.map_err(|why| {
        let fix = "give other frames to --from and --to";
        Stop::wrong("this film cannot be heard", why, fix)
    })?;

    let folder = Folder::new(&film.folder);
    let samples = sound.left();
    let not_written = |why: String| not_written(&to, &why);
    let (new, file) = NewFile::create(&to).map_err(not_written)?;
    let mut file = BufWriter::new(file);
    let mut bytes = sound.head();
    loop {
        give_files(&mut sound, &folder)?;
        let more = sound.next(&mut bytes);
        file.write_all(&bytes)
            .map_err(|e| not_written(e.to_string()))?;
        bytes.clear();
        if !more {
            break;
        }
    }
    let file = file.into_inner().map_err(|e| not_written(e.to_string()))?;
    new.commit(file).map_err(not_written)?;

    say_what_is_wrong(&sound, ", or give --bits 32");
    let seconds = samples as f64 / f64::from(rate);
    let (sounds, to) = (sound.sounds, to.display());
    let said = format!("sounds: {sounds}, {seconds:.3} s, {rate} samples in a second: {to}\n");
    print(&said, "the answer")
}

/// Gives the next piece of the sounds the files that it needs.
pub fn give_files(sound: &mut SoundFile, folder: &Folder) -> Result<(), Stop> {
    for hash in sound.needed() {
        let mut paths = sound_paths(&hash).into_iter();
        let found = paths.find_map(|path| folder.asset(&path).transpose());
        sound.give(&hash, found.transpose().map_err(Stop::Unable)?);
    }
    Ok(())
}

/// Says what is not heard as it should be, and what somebody can do.
pub fn say_what_is_wrong(sound: &SoundFile, or: &str) {
    for remark in sound.remarks() {
        eprintln!("{remark}");
    }
    if sound.loud > 0 {
        let many = sound.loud;
        eprintln!(
            "{many} samples are too loud for the file and were cut off: make some sounds quieter{or}"
        );
    }
}
