//! What a visitor downloads: what comes before the first picture, which never gets more, and
//! everything, which may grow, but only on purpose.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::Path;

use flate2::{Compression, write::GzEncoder};
use rustc_demangle::demangle;

use crate::{
    run::{Outcome, root},
    wasm,
};

/// How the files begin that a page only gets when they are needed. All others come first.
const LATER: [&str; 2] = ["media_bg", "png-"];

/// What comes first, compressed, in thousands of bytes. This is what it was before the first part
/// was taken out of it. This one is never raised: move something into a later part or make it
/// smaller.
const FIRST_KB: usize = 1119;
const FULL: &str = "a visitor would get more than FIRST_KB before the first picture. That number \
    is never raised: move something into a later part (LATER in xtask/src/sizes.rs) or make it \
    smaller";

/// Everything, counted in the same way. Whoever needs more raises it in the same change, where
/// everybody sees it.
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
// Taking what reads pictures and writes films out of the engine costs 12: what both programs need
// is there twice, and the page has to fetch the second one and say so. 194 less come first for it.
// Naming the pictures that are not in a film took 2, together with holding on to what is typed when
// something is pressed without a pointer.
// Data in pieces, swapping some of them as one small step, and counting what only the steps still
// need took 13 of the engine, and what is said about that 1 of the page. Reading and writing the
// pieces themselves is not in it yet.
// Choosing which way something looks, at something else too, turning over some metres where a path
// comes back on itself, a second formula beside the first, and saying what looked at something that
// goes away and when a set was made with other formulas took 14: 13 of the engine, 1 of the page.
// Photos that stand upright as their files say took 3.
// Making what is drawn from faces with any number of corners, with the light on them, and saying
// what a shape is made of took 11. Reading and writing the file of a shape is not in it.
// Looking at every number for what nothing can have, however it is written, and saying what can be
// there instead, took 5 of the engine.
// Sizes, colors, lenses and all other values that change with time took 39 of the engine: which of
// them can, what they are between two moments, who says what one is, and three commands about that.
// Seeing and changing them is 3 of the page.
// Leaning on the way without taking the path along, however far, took 3.
// Things that go along with each other took 28: in what order everything is calculated, the ways
// that are kept, and saying a place anew so that nothing jumps.
// Keeping a project whole that several tabs have open, or that another program changes in its
// folder, took 6.
// Reading, writing, keeping and copying every record with the same code gave 72 of the engine back.
// Layers that lie on a motion took 29: what each does to what is below it, what to write so that it
// is seen as it was said, and five commands.
// Drawing again only what shows something new, after all answers have come, took 1 of the page.
// What is under a camera took 40: five levels with parts that follow each other, four commands, a
// question, and 3 of them for the page.
// Calculating what stands still only once, and saying of every field whether it can move something,
// took 16 of the engine.
// Three angles that stay as typed and turn over time took 30: reading and writing them in any
// order, finding the keys that turn something as before, never without an end, and three things to
// ask and to do. Making what answers questions small instead of fast took 33 away again.
const EVERYTHING_KB: usize = 1311;

/// What a record with ten fields may cost, in bytes that are not compressed. Everything that makes
/// a scene is a record, and there will be hundreds of them. Whoever needs more than this has put
/// something into `record!`, or into a list or a table of anything, that every one of them gets a
/// copy of: put it into a function that takes a `dyn Record` or a `dyn Field` instead.
const RECORD_BYTES: usize = 3360;
/// What every record looks like, see `crates/kino_document/src/shape.rs`.
const SHAPES: &str = "crates/kino_document/src/shapes";
/// These have a shape too, but only a few functions of their own and no fields.
const NO_RECORDS: [&str; 4] = ["Body", "Calc", "Set", "Value"];

/// What reads pictures. It is in the part that comes later, and in no other.
const READERS: [&str; 4] = ["zune_jpeg", "image_webp", "png", "fdeflate"];
/// So many crates have a line of their own.
const LINES: usize = 15;

pub fn check() -> Outcome {
    let mut files = Vec::new();
    collect(&wasm::page(), &mut files)?;
    if files.is_empty() {
        return Err("there is no page yet. First: cargo xtask browser".into());
    }
    files.sort_by_key(|(_, _, packed)| std::cmp::Reverse(*packed));

    let is_first = |name: &str| !LATER.iter().any(|later| name.starts_with(later));
    let mut text = String::from("| file | comes | on disk | compressed |\n|---|---|--:|--:|\n");
    for (name, full, packed) in &files {
        let when = if is_first(name) { "first" } else { "later" };
        text += &format!(
            "| {name} | {when} | {} KB | {} KB |\n",
            kb(*full),
            kb(*packed)
        );
    }
    let first = sum(files.iter().filter(|(name, ..)| is_first(name)));
    let all = sum(files.iter());
    text += &format!("\nfirst {first} KB of {FIRST_KB}, everything {all} KB of {EVERYTHING_KB}\n");
    let named = root().join(wasm::NAMED);
    let mut inside = Vec::new();
    for name in ["kino", "media"] {
        let bytes = fs::read(named.join(name).with_extension("wasm"));
        let bytes =
            bytes.map_err(|_| "nobody knows what is in the engine. First: cargo xtask browser")?;
        let functions = functions(&bytes).ok_or("the engine cannot be read")?;
        text += &format!("\n{}", table(name, &functions));
        inside.push(functions);
    }
    let shapes = shapes()?;
    let record = ten_fields(&inside[0], &shapes).ok_or("the engine has no records in it")?;
    text += &format!("\na record with ten fields costs {record} bytes of {RECORD_BYTES}\n");
    println!("\n{text}");
    if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        let written = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(summary)
            .and_then(|mut file| write!(file, "### What a visitor downloads\n\n{text}\n"));
        written.map_err(|e| format!("the summary could not be written: {e}"))?;
    }

    // A browser that opens the page is held to the same.
    let names: Vec<_> = files.iter().map(|(name, ..)| name).collect();
    let names: Vec<_> = names.into_iter().filter(|name| is_first(name)).collect();
    let told = serde_json::json!({ "limit": FIRST_KB, "files": names }).to_string();
    fs::write(named.join("first.json"), told).map_err(|e| format!("first.json: {e}"))?;

    let readers = readers(&inside[0]);
    if !readers.is_empty() {
        let readers = readers.join(", ");
        return Err(format!(
            "the engine has {readers} in it, which belongs into the later part (kino_wasm_media)"
        ));
    }
    if record > RECORD_BYTES {
        return Err(format!(
            "every record costs more than it did: {record} bytes for ten fields, and \
             RECORD_BYTES in xtask/src/sizes.rs is {RECORD_BYTES}"
        ));
    }
    if first > FIRST_KB {
        return Err(FULL.into());
    }
    if all > EVERYTHING_KB {
        return Err(
            "over the budget. If it is worth it, raise EVERYTHING_KB in xtask/src/sizes.rs".into(),
        );
    }
    Ok(())
}

/// Every function of a program for the browser: its name and how many bytes it has.
type Functions = Vec<(String, usize)>;

/// `None` when it is no such program. One without names has none here either.
fn functions(wasm: &[u8]) -> Option<Functions> {
    let mut all = Bytes(wasm.strip_prefix(b"\0asm\x01\0\0\0")?);
    let (mut sizes, mut names, mut others) = (Vec::new(), BTreeMap::new(), 0);
    while !all.0.is_empty() {
        let kind = all.byte()?;
        let mut inside = Bytes(all.piece()?);
        match kind {
            // Functions that it gets from outside are counted first, and have no size.
            2 => {
                for _ in 0..inside.number()? {
                    inside.piece()?;
                    inside.piece()?;
                    others += usize::from(inside.import()?);
                }
            }
            10 => {
                for _ in 0..inside.number()? {
                    sizes.push(inside.piece()?.len());
                }
            }
            0 if inside.piece()? == b"name" => {
                while !inside.0.is_empty() {
                    let (what, mut part) = (inside.byte()?, Bytes(inside.piece()?));
                    for _ in 0..if what == 1 { part.number()? } else { 0 } {
                        let n = part.number()?;
                        let name = String::from_utf8_lossy(part.piece()?);
                        names.insert(n, format!("{:#}", demangle(&name)));
                    }
                }
            }
            _ => {}
        }
    }
    let named = |(n, size)| (names.remove(&(n + others)).unwrap_or_default(), size);
    Some(sizes.into_iter().enumerate().map(named).collect())
}

/// What is left to read.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn byte(&mut self) -> Option<u8> {
        let (first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*first)
    }

    /// Seven bits in a byte, the lowest first, and one that says whether more come.
    fn number(&mut self) -> Option<usize> {
        let mut is = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            is |= usize::from(byte & 127) << shift;
            if byte < 128 {
                return Some(is);
            }
        }
        None
    }

    /// As many bytes as the number in front of them says.
    fn piece(&mut self) -> Option<&'a [u8]> {
        let count = self.number()?;
        let (piece, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(piece)
    }

    /// What kind of thing comes from outside. Gives whether it is a function.
    fn import(&mut self) -> Option<bool> {
        let kind = self.byte()?;
        match kind {
            0 => _ = self.number()?,
            // A memory, or a table with what is in it: a least size, and perhaps a largest one.
            1 | 2 => {
                if kind == 1 {
                    self.byte()?;
                }
                let has_most = self.byte()? & 1 == 1;
                self.number()?;
                if has_most {
                    self.number()?;
                }
            }
            3 => _ = (self.byte()?, self.byte()?),
            _ => return None,
        }
        Some(kind == 0)
    }
}

/// Every crate in the name of a function, in turn: whatever begins a path.
fn crates(name: &str) -> impl Iterator<Item = &str> {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    name.match_indices("::").filter_map(move |(end, _)| {
        let start = name[..end].rfind(|c| !is_word(c)).map_or(0, |at| at + 1);
        let word = &name[start..end];
        (!word.is_empty() && !name[..start].ends_with("::")).then_some(word)
    })
}

/// Whose it is. What the standard library does, it does for the one that is named next.
fn owner(name: &str) -> &str {
    let every = ["core", "alloc", "std", "hashbrown"];
    crates(name)
        .find(|one| !every.contains(one))
        .unwrap_or("other")
}

/// How many bytes each crate has, the largest first.
fn by_crate(functions: &Functions) -> Vec<(&str, usize)> {
    let mut all = BTreeMap::new();
    for (name, size) in functions {
        *all.entry(owner(name)).or_default() += size;
    }
    let mut all: Vec<_> = all.into_iter().collect();
    all.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    all
}

fn table(name: &str, functions: &Functions) -> String {
    let all = by_crate(functions);
    let mut text = format!("| in {name}, not compressed | |\n|---|--:|\n");
    let mut line = |name: &str, bytes: usize| {
        text += &format!("| {name} | {}.{} KB |\n", bytes / 1000, bytes % 1000 / 100);
    };
    let (own, rest) = all.split_at(all.len().min(LINES));
    for (name, size) in own {
        line(name, *size);
    }
    line(
        &format!("{} more", rest.len()),
        rest.iter().map(|(_, size)| size).sum(),
    );
    line("all functions", all.iter().map(|(_, size)| size).sum());
    text
}

/// The newest text about every sort of file.
fn shapes() -> Outcome<Vec<String>> {
    let folder = root().join(SHAPES);
    let problem = |e: std::io::Error| format!("{SHAPES}: {e}");
    let mut newest = BTreeMap::new();
    for entry in fs::read_dir(&folder).map_err(problem)? {
        let name = entry.map_err(problem)?.file_name();
        let name = name.to_string_lossy();
        let mut parts = name.split('.');
        if let (Some(kind), Some(Ok(number))) = (parts.next(), parts.next().map(str::parse::<u32>))
        {
            let last = newest.entry(kind.to_string()).or_default();
            *last = number.max(*last);
        }
    }
    let read = |(kind, number)| fs::read_to_string(folder.join(format!("{kind}.{number}.txt")));
    newest
        .into_iter()
        .map(|one| read(one).map_err(problem))
        .collect()
}

/// How many bytes ten fields of a record have in functions that are there for one record alone,
/// on average over all of them. What a table of names and pointers has in it does not count, and
/// neither do the rules about what may be in a record.
fn ten_fields(functions: &Functions, shapes: &[String]) -> Option<usize> {
    let bare = |name: &str| name.split('<').next().unwrap_or_default().to_string();
    let mut records = BTreeMap::new();
    for shape in shapes {
        let mut record = "";
        for line in shape.lines() {
            if !line.starts_with(' ') {
                record = line;
            } else if !NO_RECORDS.contains(&&*bare(record)) {
                let fields: &mut BTreeSet<&str> = records.entry(record).or_default();
                fields.extend(line.split_whitespace().next());
            }
        }
    }
    let fields: usize = records.values().map(BTreeSet::len).sum();
    let names: BTreeSet<String> = records.keys().map(|name| bare(name)).collect();

    let is_of_one = |name: &str| {
        let mut types = name.split("kino_document::").skip(1).map(|rest| {
            let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_' && c != ':');
            rest[..end.unwrap_or(rest.len())].rsplit("::").next()
        });
        owner(name) == "kino_document"
            && !name.contains("kino_document::rules::")
            && types.any(|one| one.is_some_and(|one| names.contains(one)))
    };
    let own = functions.iter().filter(|(name, _)| is_of_one(name));
    let bytes: usize = own.map(|(_, size)| size).sum();
    (bytes * 10).checked_div(fields).filter(|bytes| *bytes > 0)
}

fn readers(functions: &Functions) -> Vec<&'static str> {
    let is_there = |reader: &&str| {
        let mut names = functions.iter().map(|(name, _)| name);
        names.any(|name| crates(name).any(|one| one == *reader))
    };
    READERS.into_iter().filter(is_there).collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(bytes: &[u8]) -> Vec<u8> {
        // Two bytes for a number that needs one are allowed too.
        let count = [bytes.len() as u8 & 127 | 128, (bytes.len() >> 7) as u8];
        [&count, bytes].concat()
    }

    fn section(kind: u8, parts: &[Vec<u8>]) -> Vec<u8> {
        let inside = [vec![parts.len() as u8], parts.concat()].concat();
        [vec![kind], piece(&inside)].concat()
    }

    #[test]
    fn every_byte_of_a_function_belongs_to_one_crate() {
        // The third is a `Vec` of `alloc` that only came to be for zune_jpeg.
        let names = [
            "_RNvCs1_4kino4draw",
            "_RNvMCs1_3pngNtB2_6Reader4next",
            "_RNvNtCs2_5alloc7raw_vec11finish_growCs3_9zune_jpeg",
            "_RINvNtCs2_4core3ptr13drop_in_placeNtCs1_4kino5SceneECs3_9zune_jpeg",
            "memcpy",
        ];
        let from_outside = [
            [piece(b"a"), piece(b"b"), vec![0, 0]].concat(),
            [piece(b"a"), piece(b"memory"), vec![2, 1, 1, 200, 1]].concat(),
            [piece(b"a"), piece(b"c"), vec![0, 1]].concat(),
        ];
        let named = (0..).zip(names);
        let named = named.map(|(n, name)| [vec![n + 2], piece(name.as_bytes())].concat());
        let named = section(1, &named.collect::<Vec<_>>());
        let wasm = [
            b"\0asm\x01\0\0\0".to_vec(),
            section(2, &from_outside),
            section(10, &[3, 200, 5, 7, 11].map(|size| piece(&vec![0; size]))),
            [vec![0], piece(&[piece(b"name"), named].concat())].concat(),
        ]
        .concat();
        let all = functions(&wasm).unwrap();
        let sizes: Vec<_> = all.iter().map(|(_, size)| *size).collect();
        assert_eq!(sizes, [3, 200, 5, 7, 11]);
        assert_eq!(
            by_crate(&all),
            [("png", 200), ("other", 16), ("kino", 10)],
            "{all:?}"
        );
        assert_eq!(readers(&all), ["png"]);
        assert_eq!(functions(&wasm[..wasm.len() - 1]), None);
        assert_eq!(functions(b"<!doctype html>"), None);
    }

    #[test]
    fn only_what_is_there_for_one_record_counts() {
        let functions = [
            (
                "<kino_document::records::At as kino_document::field::Record>::values",
                30,
            ),
            (
                "<alloc::vec::Vec<kino_document::value::Key<f64>> as Clone>::clone",
                70,
            ),
            // For all of them, for none of them, a rule, and in another crate.
            ("kino_document::field::read_record", 1000),
            ("<kino_document::value::Value<f64> as Clone>::clone", 1000),
            (
                "kino_document::rules::of::<kino_document::records::At>",
                1000,
            ),
            ("kino_engine::<kino_document::records::At>::draw", 1000),
        ];
        let functions = functions
            .map(|(name, size)| (name.to_string(), size))
            .into();
        // The second text has one of them again.
        let shapes = [
            "At\n  p Value<f64> 0\n  q *Turn\nKey<f64>\n  t *Time\n",
            "At\n  p x\n",
        ];
        let shapes = [shapes[0], shapes[1], "Value<f64>\n  f64, keys: Keys\n"].map(String::from);
        assert_eq!(ten_fields(&functions, &shapes), Some(100 * 10 / 3));
        assert_eq!(ten_fields(&Vec::new(), &shapes), None);
    }
}
