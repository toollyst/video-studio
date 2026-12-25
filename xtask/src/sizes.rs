//! What a visitor downloads. Growing is allowed, but only on purpose: whoever needs more
//! raises the number here in the same change, where everybody sees it.

use std::fs;
use std::io::Write;
use std::path::Path;

use flate2::{Compression, write::GzEncoder};

use crate::{run::Outcome, wasm};

/// Compressed, in thousands of bytes.
// Reading and writing every record of a project took 80 of these, drawing a scene of shapes 18,
// changing any record by commands and taking that back 47, going through what was done, taking
// back one thing alone and dragging 24, working out where everything is at a moment 12, the
// frames of a film 10, new projects, sets and a sun 21, keeping a project in a folder and
// finding it again after a crash 43, playing a film 5, changing the row of shots, numbering them
// and drawing them small 20, colors, sizes, seeing a scene from anywhere and giving its files
// away 7, cutting shots in two and joining them 5, keeping a film as it is while the project
// changes and writing it as MP4 24, being somewhere at a moment of a film, the paths of things
// and what is seen at a point of the picture 12, and making colors of light 27. The panels of the
// editor, watching what the engine answers and starting it again took 5 of the rest, playing 2, the
// strip of shots 3, making things, looking around and packing the files 4, the keys and buttons that
// cut 2, feeding the encoder of the browser 4, keeping a project in the browser 3, moving things in
// the picture 3, and the room for color 2. One way to sort for everything took
// 33 away again, and saying once what every command needs 7 more of the engine. That list costs
// the page 7. Showing any number of pictures at once, also in a second window, took 7 of the
// engine and 3 of the page. Every field and record that a scene will need, each of them known
// by name, copied, compared, written and changed alone, took 68, and showing them 2 of the page. The row
// of everything that takes long took 5 of the page. Finding everything by a few letters, asking for
// what is missing, and saying of every button why it is off costs the page 8.
// Every field of a film, with the records that are only about it or about the whole project and
// counting the texts that miss a language, took 44 of the engine, and choosing a film and showing
// all of that 2 of the page. The same for all that an entity can say, about thirty records with
// parts, edits, materials, drawings and programs, took 46 of the engine, and showing that 2 of
// the page. The first film is 3 of the page.
// The shape of a path at each of its points, changing, adding and taking points away with that,
// and what a hand takes of a path took 15 of the engine, and doing it in the picture 3 of the page.
// What surfaces are like, and the light on them, took 35 of the engine: the shaders and the table
// they look into 8, and the rest is putting shaders together, hearing from the card whether they
// are good, and the questions about every value. Showing that costs the page 1.
// Naming files that are empty or missing, and making empty ones again from the journal, took 2.
// Paths that stay between the heights of their points, also when they are tilted, took 1.
// A scene in the colors of the film that is chosen, and asking a card again that refused, took 1.
// Exporting a film in its own size, taking what was typed when a field is left, and working where
// nothing can be kept cost the page 3.
// Finding whatever breaks one of fourteen rules, in a whole project and after every command, saying
// why and what to do about it, and keeping what cannot be read took 60 of the engine. The list of
// that is 1 of the page.
// Pictures on surfaces took 230 of the engine: about 170 read PNG, JPEG and WebP, so that all
// computers get the same bytes, and the rest makes their sizes, knows their color spaces, puts them
// where they were said to be, asks for them and keeps those that a film on its way still needs. The
// page needs 19 for the worker that reads them, for keeping files that are no records and for
// choosing one.
// Listing the projects in the browser, opening them again and giving away what is left of a broken
// one cost the page 3.
// Changing one entry of a long record without writing and reading all of it, and taking shapes
// from the card that nobody needs, took 20 of the engine together. Opening again for ever when
// the card is gone cost the page 1. Nobody uses 4 of the engine and 1 of the page yet, so that
// changes made side by side fit together.
// Reading what older versions wrote, a journal of another version too, keeping the old files, only
// showing what a newer one wrote, and saying how far everything moves when it is calculated in
// another way took 24 of the engine, and showing that 1 of the page.
// Saying when something is where on its path, how fast it goes and how long it stays, and
// answering with all of that in numbers, took 23 of the engine. The list where that is typed is 2
// of the page.
const ENGINE_KB: usize = 984;
const EVERYTHING_KB: usize = 1166;

pub fn check() -> Outcome {
    let mut files = Vec::new();
    collect(&wasm::page(), &mut files)?;
    if files.is_empty() {
        return Err("there is no page yet. First: cargo xtask browser".into());
    }
    files.sort_by_key(|(_, _, packed)| std::cmp::Reverse(*packed));

    let mut text = String::from("| file | on disk | compressed |\n|---|--:|--:|\n");
    for (name, full, packed) in &files {
        text += &format!("| {name} | {} KB | {} KB |\n", kb(*full), kb(*packed));
    }
    let engine = sum(files.iter().filter(|(name, ..)| name.ends_with(".wasm")));
    let all = sum(files.iter());
    text +=
        &format!("\nengine {engine} KB of {ENGINE_KB}, everything {all} KB of {EVERYTHING_KB}\n");
    println!("\n{text}");
    if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        let written = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(summary)
            .and_then(|mut file| write!(file, "### What a visitor downloads\n\n{text}\n"));
        written.map_err(|e| format!("the summary could not be written: {e}"))?;
    }
    if engine > ENGINE_KB || all > EVERYTHING_KB {
        return Err(
            "over the budget. If it is worth it, raise the number in xtask/src/sizes.rs".into(),
        );
    }
    Ok(())
}

type File = (String, usize, usize);

fn collect(folder: &Path, files: &mut Vec<File>) -> Outcome {
    let problem = |e: std::io::Error| format!("{}: {e}", folder.display());
    let Ok(entries) = fs::read_dir(folder) else {
        return Ok(());
    };
    for entry in entries {
        let path = entry.map_err(problem)?.path();
        if path.is_dir() {
            collect(&path, files)?;
            continue;
        }
        let bytes = fs::read(&path).map_err(problem)?;
        let mut packer = GzEncoder::new(Vec::new(), Compression::best());
        packer.write_all(&bytes).map_err(problem)?;
        let packed = packer.finish().map_err(problem)?.len();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        files.push((name.into_owned(), bytes.len(), packed));
    }
    Ok(())
}

fn sum<'a>(files: impl Iterator<Item = &'a File>) -> usize {
    kb(files.map(|(_, _, packed)| packed).sum())
}

fn kb(bytes: usize) -> usize {
    bytes.div_ceil(1000)
}
