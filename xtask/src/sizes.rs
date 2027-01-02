//! What a visitor downloads: what comes before the first picture, which never gets more, and
//! everything, which may grow, but only on purpose.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write;
use std::path::Path;

use flate2::{Compression, write::GzEncoder};
use rustc_demangle::demangle;

use crate::{
    run::{Outcome, output, root},
    wasm,
};

/// How the files begin that a page only gets when they are needed. All others come first.
const LATER: [&str; 5] = ["media_bg", "png-", "later-", "speed", "updates"];

/// What comes first, compressed, in thousands of bytes. The engine comes in one piece, so whatever
/// can be done anew adds to it: whoever needs more raises this in the same change, by what it
/// takes. What is not needed for the first picture belongs into a later part all the same.
///
/// An engine that only opens, calculates, draws and plays was tried, with the whole one after it.
/// It has 55 % of the size, so on a slow line of 10 Mbit/s the first picture is there 0.4 seconds
/// sooner, but nothing can be changed until half a second later than now. That is not worth two
/// engines yet.
// The film that somebody sees first took 87 more when it got a sound, which has 82 of these.
// That what nobody sees is left out, and that shadows of what stands still are kept, took 6.
// That everything goes on with another graphics card took 2.
// That a camera is sharp on something and blurs the rest took 17.
// That what moves leaves a streak took 12.
// That the timeline can be made wider, with all that moves in it below each other, took 4.
// That whatever is in front covers what is behind it in a blur took 2.
// That every record is written nearly twice as quickly, because what is usual in it is known, took 2.
// That the editor is made of pieces, each about one thing, took 2.
// That light keeps its own width in a blur, and only changed projects are read again, took 1.
// That the files of a project are looked at while nobody needs anything, and broken ones told, took 8.
// That every frame of a file can be the mean of many moments took 8.
// That each picture of a frame is seen through another place of the lens, and that every picture that
// is not used is told, took 4.
// That each of them is lit from another place of every light took 1.
// To make something its own mirror image, whatever its size is by then, took 1.
// Files with four qualities, how long they take, a look before, and a frame bit by bit took 2.
// That refusals and values over time say more exactly what and in which unit took 1.
// That a hand takes bars, ends and stays through the time, and says to when, took 3.
// That whoever looks around stays above the ground, sees it as bright as before and finds back took 3.
// The lines of the speed and of every value in the timeline, and moving, copying and bending keys,
// took 20.
// That nothing is lost while a project opens, and that light stays in what is around a lamp, took 1.
// Markers, and what goes along with them, took 23.
// That sounds go along with scenes and markers took 9, and a bell in the example 7.
// That a film is heard while it plays took 7.
// That the plan names everything once, and what people found in the timeline, took 1.
// That nothing moves while another project opens, and a wide ground in cells, took 3.
// Photos of any size in parts, and files that are transparent or finer, took 10.
// More time in the middle of a scene, and a part taken out, with all that goes along, took 25.
// To trim the shots with the keys took 2.
// Several things that are made one, and scenes that stand in others, took 40.
// What turns before a part that is taken out, and two of a kind made at once, took 2.
// To move what a shot shows or where it stands, and to drop what is before or after, took 2.
// To find what is in the project by a few letters of its name took 8.
// Two frames beside each other while shots are trimmed took 2.
// A copy of a group with a scene of its own, and what turns after a part that is gone, took 2.
// To put parts of scenes in between, over the film or into a shot took 7.
const FIRST_KB: usize = 2117;
/// The test in the browser also counts what only that can see, like the page itself. And it packs
/// with Node, whose gzip leaves the same engine 13 KB larger than ours does.
const FIRST_KB_SEEN: usize = FIRST_KB + 14;
const FULL: &str = "a visitor would get more than FIRST_KB before the first picture. Move \
    something into a later part (LATER in xtask/src/sizes.rs), make it smaller, or, if it is \
    worth it, raise that number";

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
// A time of its own for each thing took 10: which moment it is for it and back, two commands and a
// question, and 1 of them for the page.
// Angles that add to how something is turned took 3: as one turn and by axis, what that lies on, and
// saying which of them it is.
// Following something a little late, exactly or ahead took 28: where it was in the time around a
// moment, that nothing jumps when it changes, a command and a question, and 2 of them for the page.
// What is done with all that moves something at once took 38: giving it to others, the other way
// around, in a mirror, longer, later and gone, and the value of a key that a picture can use.
// Making one of two layers took 58: writing down anew what they say together, looking at every frame
// whether all is as before, and finding whatever would be lost.
// Reading what somebody types as a time, and timecodes with a start and drop frame, took 13.
// That what comes late does not jump when it is attached or let go took 3.
// From when on something looks along a path that has not begun, which stays as it is when that begins
// at another moment, took 6.
// The same for whatever waits for something that is attached or let go, also when that leans or is
// stretched unevenly, took 5.
// Fields that calculate lengths, speeds, angles and all other numbers, with their units, and can be
// dragged took 7: 4 of the engine for reading them and 3 of the page.
// Keys for where something is along each axis took 19: with layers, whatever it is attached to and
// all that is done with a whole motion, and making a path of them and the other way around.
// What is different in one shot alone took 7: a scene of its own for it, which keeps up with
// whatever changes, and layers that lie on top of all others.
// Reading and showing every other time as a timecode too, with what lies between two frames, took 2.
// A list of any length, all of it by the keys alone, took 4 together with brackets in times.
// Six more shapes that are only numbers, box edges that are round, shapes that stand on their
// floor, and points that only an editor shows took 15: 13 of the engine and 2 of the page.
// Copies of entities, taking one away from everywhere at once, names that are put together in the
// same way everywhere, and a library in groups took 9: 6 of the engine and 3 of the page.
// Finding the very surface that is seen at a point, in a scene of any size and a shape with any
// number of triangles, and putting things onto what is under them took 10, nearly all of it of the
// engine.
// A line around what is chosen, whatever its paint does to its surface, and pictures that nobody
// sees, which tell what is within a box, took 15: 13 of the engine and 2 of the page.
// Lines of paths that go through the middle of what moves, and behind what is in front of them,
// took 6, nearly all of it of the engine.
// Looking for the line around what is chosen only where it can be took 1, and saves half of the time
// of a picture where no real card draws it.
// A plan of a scene, in which nothing gets smaller with the distance, that can be moved, tilted and
// cut, and in which a hand does the same as in what is filmed, took 7: 5 of the engine and 2 of the
// page.
// What stands still before it is somewhere along an axis, and sizes that fit another shape, took 2.
// The names of things in a plan, what the cameras see there, and lines on its floor took 7: 5 of the
// engine and 2 of the page.
// Where something comes to be that a hand lets go of in a picture, on a floor, a wall, a ceiling or
// in the air, and the hand that carries it there from the library, took 7: 5 of the engine and 2 of
// the page.
// The sounds of a film took 15 of the engine: seven commands for tracks and what is on them, where
// each of them begins, and that those of a locked track stay as they are.
// The room for sound took 38: 27 of what mixes them and reads WAV files, which is only fetched by who
// listens, brings a sound in or makes a file, 7 of the engine, which tells what is heard when, and 4
// of the page.
// MP3 and FLAC files, and sounds with another number of samples in a second, took 30 in the same part.
// M4A files took 16 there: the codes of AAC are a third of it. OGG files took 14.
// Films that have their sounds in them took 19 there, 14 of them for what makes AAC. Few browsers
// have something that does, and this way it is the same sound everywhere.
// That a sound goes along with the part of a cut shot in which it begins took 3.
// That a file can have only some shots or what is between two moments, and says what it and its
// pictures are called, took 9: 5 of the engine, which others tell what they want of a film, 2 of what
// writes MP4 files and 2 of the page.
// That a video can be smaller or larger and have the codec that was chosen took 1.
// What makes FLAC took 9 there: the sounds of a film without any loss.
// OPUS files took 36 there, which nobody fetches without a sound: they are two codes in one, one for
// voices and one for music, and a third of it is their numbers.
// Where everything goes, with marks for its frames, took 8: the engine keeps it for as long as nothing
// changes there, and thins it out for every picture.
// How things stand some frames before and after took 6.
// That a way is drawn by pressing where it goes took 15, 12 of them in the engine: it finds what stands
// there, and which frames the places come at.
// Arrows that move something along one axis, and finding which sides and middles of others something
// meets, took 12: 6 of the engine and 6 of the page.
// That a scene is listed in groups, whose lines are hidden, named and put elsewhere, and that a shot
// says what is seen in it, took 8: 5 of the engine and 3 of the page.
// Rings that turn something and squares that size it took 12: 9 of the engine, where what moves gets
// that only at one moment, and 3 of the page.
// That things are there once more with all that moves them, are lined up and stand evenly took 14:
// 12 of the engine, most of it for new ids and places in everything that is copied, and 2 of the
// page.
// That a film plays by what the sound device counts took 2: 1 of the engine and 1 of the page.
// That a film plays at any speed and backwards, that a part of it comes again and again, and all keys
// and buttons to go through it took 8: 4 of the engine and 4 of the page.
// That a hand moves where shots begin and end, and that the last one gets longer by itself, took 7:
// 5 of the engine and 2 of the page.
// That a shot runs slower, faster and back, that a moment is seen again with another camera, and that
// several shots go at once, took 5: 4 of the engine and 1 of the page.
// That everything is shown in the time of the film, with rows of what moves below the shots, took 14:
// 13 of the engine, which finds the way back from a scene to the film, and 1 of the page.
// That no shot changes with the camera of another before somebody said so, and that a shot can
// get a camera of its own, took 10: 8 of the engine and 2 of the page.
// That another camera shows the film before it takes a shot, with a small picture of each,
// took 4.
// That a hand on the picture moves the camera took 7: 4 of the engine and 3 of the page.
// That a picture is cut out of the middle of a sensor, that a lens is said by what it sees too, and
// lines that help to place things, took 6: 3 of the engine and 3 of the page.
// What a camera is set to, a scene's exposure, how bright a picture is and stripes in it took 11: 8
// of the engine and 3 of the page.
// Any number of lamps and spotlights, which of them light a point, and how much daylight comes in
// took 14: 12 of the engine and 2 of the page.
// What stands in the light of a sun, in four or so pictures of what that sees, took 11, all of the engine.
// The same for any number of lamps, and what a picture cuts out, took 8, all of the engine.
// The page that measures how fast it is on somebody's own computer took 18. Nobody else gets it.
// That what stands still is prepared once, and that the page says what is drawn, took 8: 7 of the
// engine and 1 of the page.
// That of a picture only comes what is needed to see it, and that everything on the card has room
// there, took 16: 15 of the engine and 1 of the page.
// That a file that got lost is missed, because records say which files they have, took 6 of the
// engine.
// Limits for lengths, a plan of all moments, cameras that keep what they see when what they
// stand on is attached, and parts of the page that fail alone took 7. Numbers that are refused
// with what is possible, and not cut, took 3.
// Which layer covers a value, a direction or what a camera stands on, and
// the points of a layer that adds took 3.
// That a project in a folder is one press away the next time took 1 of the page.
// A sky at an hour, with the sun, the air and the stars, took 22: 20 of the engine and 2 of the
// page.
// The light of that sky from every side, on what is matte and in what mirrors, took 6 of the engine.
// Photos of skies took 111: 103 of what reads pictures and sounds, with the many ways a photo of
// more than eight bits is packed, and 8 of the engine and the page.
// An exposure that follows the sky, and two ways to make a night, took 3 of the engine.
// A fog took 9 of the engine, half of it the shader and how its values change with time, and 2 of
// the page.
// That every command refuses the words it does not know took 3 of the engine.
// Smooth edges, dark corners, pictures that get better while nothing moves, and what each part of a
// picture took, together with all that says how much of that is done, took 21: 17 of the engine and
// 4 of the page.
// That a picture is asked for again when its file came while it was looked for took less than 1.
// That names and numbers come out of files, which the engine reads and the page shows, so that each
// can be another one, together with how a hand shakes, took 24: 15 of the engine and 9 of the page.
// That an entity is empty and whatever it is made of is put into it, so that one can be a shape, a
// light and a camera at once, took 26: 22 of the engine and 4 of the page.
// The list of what is new grows with every change, so there is room for a while.
// That a camera is sharp on something and blurs the rest took 18.
// That what moves leaves a streak took 13.
// That the timeline can be made wider, with all that moves in it below each other, took 4.
// That whatever is in front covers what is behind it in a blur took 2.
// That every record is written nearly twice as quickly, because what is usual in it is known, took 2.
// That light keeps its own width in a blur, and only changed projects are read again, took 2.
// That the files of a project are looked at while nobody needs anything, and broken ones told, took 8.
// That every frame of a file can be the mean of many moments took 6.
// That each picture of a frame is seen through another place of the lens, and that every picture that
// is not used is told, took 6.
// That each of them is lit from another place of every light took 1, and to tell of it 1.
// To make something its own mirror image, whatever its size is by then, took 1.
// Files with four qualities, how long they take, a look before, and a frame bit by bit took 5.
// That refusals and values over time say more exactly what and in which unit took 1.
// That a hand takes bars, ends and stays through the time, and says to when, took 5.
// That whoever looks around stays above the ground, sees it as bright as before and finds back took 5.
// The lines of the timeline took 26.
// That what is pressed while another project opens waits for that took 1.
// Markers took 27.
// Sounds that go along with scenes and markers took 10, and a bell 7.
// That a film is heard while it plays took 11.
// What people found in the plan, the timeline and while looking around took 3.
// The same took 3 here.
// Photos took 35, of which the panel and what writes a JPG are fetched later.
// More time in a scene, and less, took 28.
// To find a thing by its name took 8.
// Two pictures while shots are trimmed took 3.
// A copy of a group with a scene of its own, and what turns after a part that is gone, took 3.
// To put parts of scenes in between, over the film or into a shot took 9, and GitHub builds 1 more.
const EVERYTHING_KB: usize = 2803;

/// What a record with ten fields may cost, in bytes that are not compressed. Everything that makes
/// a scene is a record, and there will be hundreds of them. Whoever needs more than this has put
/// something into `record!`, or into a list or a table of anything, that every one of them gets a
/// copy of: put it into a function that takes a `dyn Record` or a `dyn Field` instead.
///
/// It was raised by 30 for loops over all layers, keys and parts of a rig, which count here too, and
/// by 20 for those over the keys of each axis, and by 50 for those over what is different in one shot
/// alone, and by 10 for those over all moments that somebody set, and by 40 for those over what
/// stands in something else, and by 2 for those over all that has a name, and by 10 for
/// those over the points of every way and over what shots show.
const RECORD_BYTES: usize = 3382;
/// What every record looks like, see `crates/kino_document/src/shape.rs`.
const SHAPES: &str = "crates/kino_document/src/shapes";
/// These have a shape too, but only a few functions of their own and no fields.
const NO_RECORDS: [&str; 4] = ["Body", "Calc", "Set", "Value"];

/// What reads pictures. It is in the part that comes later, and in no other.
const READERS: [&str; 5] = ["zune_jpeg", "image_webp", "png", "fdeflate", "exr"];
/// So many crates have a line of their own.
const LINES: usize = 15;
/// What was counted for each commit, to compare the next ones with.
const COUNTED: &str = "target/sizes/of";
/// So much of what grew is named.
const GROWN: usize = 5;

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
    let firsts = files.iter().filter(|(name, ..)| is_first(name));
    text += &format!("\n{}", since(&Counted::of(firsts, &inside[0]))?);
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
    let told = serde_json::json!({ "limit": FIRST_KB_SEEN, "files": names }).to_string();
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

/// What comes first, in bytes: the files compressed, and the functions of the engine as they are.
#[derive(Default)]
struct Counted {
    files: Bytewise,
    functions: Bytewise,
}
type Bytewise = BTreeMap<String, usize>;

impl Counted {
    fn of<'a>(files: impl Iterator<Item = &'a File>, functions: &Functions) -> Self {
        let mut all = Self::default();
        for (name, _, packed) in files {
            *all.files.entry(unhashed(name)).or_default() += packed;
        }
        for (name, size) in functions {
            *all.functions.entry(bare(name)).or_default() += size;
        }
        all
    }

    fn read(text: &str) -> Option<Self> {
        let mut all: serde_json::Value = serde_json::from_str(text).ok()?;
        let mut part = |name: &str| serde_json::from_value(all.get_mut(name)?.take()).ok();
        let (files, functions) = (part("files")?, part("functions")?);
        Some(Self { files, functions })
    }

    fn first(&self) -> usize {
        self.files.values().sum()
    }

    /// What is larger than it was: the files and then the functions, each with the most first.
    fn grown(&self, before: &Self) -> Vec<(String, usize)> {
        let more = |now: &Bytewise, was: &Bytewise, how: &str| {
            let one = now.iter().filter_map(|(name, size)| {
                let more = size.saturating_sub(*was.get(name).unwrap_or(&0));
                (more > 0).then(|| (format!("{name} ({how})"), more))
            });
            let mut all: Vec<_> = one.collect();
            all.sort_by_key(|(_, more)| std::cmp::Reverse(*more));
            all
        };
        let mut all = more(&self.files, &before.files, "compressed");
        let how = "in the engine, not compressed";
        all.extend(more(&self.functions, &before.functions, how));
        all
    }
}

/// How much more comes first than for the last commit that was counted here, and why. Without
/// changes this one is counted for the next.
fn since(now: &Counted) -> Outcome<String> {
    let git = |args: &[&str]| output("git", args);
    let is_clean = git(&["status", "--porcelain"])?.trim().is_empty();
    let commits = git(&["rev-list", "--max-count=500", "HEAD"])?;
    let folder = root().join(COUNTED);
    let file = |commit: &str| folder.join(commit).with_extension("json");
    let mut earlier = commits.lines().skip(usize::from(is_clean));
    let last = earlier.find_map(|one| {
        let before = Counted::read(&fs::read_to_string(file(one)).ok()?)?;
        Some((&one[..7], before))
    });
    if let (true, Some(commit)) = (is_clean, commits.lines().next()) {
        let (first, files, functions) = (now.first(), &now.files, &now.functions);
        let all = serde_json::json!({ "first": first, "files": files, "functions": functions });
        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(file(commit), all.to_string()))
            .map_err(|e| format!("{COUNTED}: {e}"))?;
    }
    let Some((commit, before)) = last else {
        return Ok("no sizes of an earlier commit here\n".into());
    };
    let more = now.first().cast_signed() - before.first().cast_signed();
    let mut text = format!("since {commit}: first {more:+} bytes\n");
    for (name, more) in now.grown(&before).into_iter().take(GROWN) {
        text += &format!("- {name} +{more}\n");
    }
    Ok(text)
}

/// The name of a file without the letters that are others whenever something in it is new.
fn unhashed(name: &str) -> String {
    let parts = name.rsplit_once('.');
    let its = parts.and_then(|(stem, end)| Some((stem.get(..stem.len().checked_sub(9)?)?, end)));
    match its {
        Some((stem, end)) if name[stem.len()..].starts_with('-') => format!("{stem}.{end}"),
        _ => name.into(),
    }
}

/// The name of a function without the types it was made for, so that all of these are one.
fn bare(name: &str) -> String {
    let (mut out, mut last) = (String::new(), ' ');
    // Of every `<` that is still open, whether it only says for which types.
    let mut open: Vec<bool> = Vec::new();
    for c in name.chars() {
        let was = open.contains(&true);
        match c {
            '<' => {
                open.push(last.is_alphanumeric() || matches!(last, '_' | ':' | '}'));
                if !was && open.last() == Some(&true) {
                    out.truncate(out.trim_end_matches("::").len());
                }
            }
            '>' if last != '-' => _ = open.pop(),
            _ => {}
        }
        if !was && !open.contains(&true) {
            out.push(c);
        }
        last = c;
    }
    out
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
/// neither do the rules about what may be in a record, or what somebody wrote for one of them alone.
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
            && !is_by_hand(name)
            && types.any(|one| one.is_some_and(|one| names.contains(one)))
    };
    let own = functions.iter().filter(|(name, _)| is_of_one(name));
    let bytes: usize = own.map(|(_, size)| size).sum();
    (bytes * 10).checked_div(fields).filter(|bytes| *bytes > 0)
}

/// Whether a function belongs to a type and to no trait, like `<Clock>::own`. All that every
/// record gets is of a trait.
fn is_by_hand(name: &str) -> bool {
    let of = name
        .strip_prefix('<')
        .and_then(|name| name.split_once(">::"));
    of.is_some_and(|(of, _)| !of.contains(['<', ' ']))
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
    fn what_grew_is_named() {
        for (name, is) in [
            ("a::read::<b::X<u8>>", "a::read"),
            (
                "<a::At<f64> as b::Record>::put::<u8>",
                "<a::At as b::Record>::put",
            ),
            ("a::go::{closure#0}", "a::go::{closure#0}"),
            ("a::go::<fn(u8) -> b::Y<u8>>::to", "a::go::to"),
        ] {
            assert_eq!(bare(name), is);
        }
        let file = |name: &str, packed| (name.to_string(), 0, packed);
        let count = |files: &[File], functions: &[(&str, usize)]| {
            let functions = functions
                .iter()
                .map(|(name, size)| (name.to_string(), *size));
            Counted::of(files.iter(), &functions.collect())
        };
        let before = count(
            &[file("index-BNBn_Qc1.js", 100), file("index.html", 5)],
            &[("a::read::<u8>", 10), ("a::read::<u16>", 10), ("gone", 9)],
        );
        let kept = serde_json::json!({ "files": before.files, "functions": before.functions });
        let before = Counted::read(&kept.to_string()).unwrap();
        let now = count(
            &[file("index-a-NBnQQ1.js", 107), file("index.html", 4)],
            &[("a::read::<u8>", 40), ("new", 3)],
        );
        let named = now.grown(&before);
        let named: Vec<_> = named.iter().map(|(name, more)| (&**name, *more)).collect();
        assert_eq!(
            named,
            [
                ("index.js (compressed)", 7),
                ("a::read (in the engine, not compressed)", 20),
                ("new (in the engine, not compressed)", 3),
            ]
        );
        assert_eq!((before.first(), now.first()), (105, 111));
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

    #[test]
    fn what_works_on_every_frame_is_not_made_as_small_as_it_can_be() {
        let text = fs::read_to_string(root().join("Cargo.toml")).unwrap();
        let (_, packages) = text.split_once("[profile.wasm.package]\n").unwrap();
        let (packages, _) = packages.split_once("\n[").unwrap();
        let quick: Vec<_> = packages.lines().collect();
        for name in "evaluate finish frame gpu math render wasm".split(' ') {
            let line = format!("kino_{name}.opt-level = \"s\"");
            assert!(
                quick.contains(&&*line),
                "a frame takes longer without {line}"
            );
        }
    }
}
