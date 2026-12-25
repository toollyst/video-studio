//! Paints on a model with very many points, takes everything back and says what that needs:
//!
//! ```text
//! cargo run --release -p kino_store --example strokes [stroke | kill | big]
//! ```
//!
//! It ends with an error when something is not as it was, or needs too much memory. Every part of
//! it is a program of its own, because the most memory a program ever had is only known at its end.
#![allow(clippy::unwrap_used, clippy::disallowed_methods)]

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use kino_document::Place;
use kino_store::Folder;

mod painter;
use painter::{Done, Painter, mix, points, stroke, triangles};

const POINTS: usize = 500_000;
const MB: u64 = 1 << 20;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        [] => ["stroke", "kill", "big"].into_iter().try_for_each(all_of),
        [name] => all_of(name),
        ["make", folder, points, triangles] => make(folder, points, triangles),
        ["paint", folder, strokes, most] => paint(folder, strokes, most),
        ["go on", folder] => go_on(folder),
        _ => Err("stroke, kill or big".into()),
    };
    if let Err(why) = done {
        eprintln!("{why}");
        std::process::exit(1);
    }
}

fn all_of(name: &str) -> Done {
    let folder = std::env::temp_dir().join(format!("kino-strokes-{}", std::process::id()));
    let text = folder.display().to_string();
    let count = POINTS.to_string();
    let done = match name {
        "stroke" => {
            run(&["make", &text, &count, "0"]).and_then(|()| run(&["paint", &text, "1000", "200"]))
        }
        "big" => run(&["make", &text, "5000000", "10000000"])
            .and_then(|()| run(&["paint", &text, "200", "300"])),
        "kill" => run(&["make", &text, &count, "0"]).and_then(|()| kill(&folder)),
        _ => Err(format!("there is no {name}")),
    };
    _ = std::fs::remove_dir_all(folder);
    done
}

fn run(args: &[&str]) -> Done {
    let done = Command::new(std::env::current_exe().unwrap())
        .args(args)
        .status();
    let fine = done.is_ok_and(|status| status.success());
    fine.then_some(())
        .ok_or_else(|| format!("{args:?} went wrong"))
}

/// The most memory this program ever had, where that can be known.
fn most_memory() -> Option<u64> {
    let said = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = said.lines().find(|line| line.starts_with("VmHWM:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb << 10)
}

fn open(folder: &str) -> Done<Painter<Folder>> {
    Painter::open(Folder::new(Path::new(folder)))
}

fn size(folder: &Path) -> u64 {
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let one = |path: PathBuf| match path.is_dir() {
        true => size(&path),
        false => path.metadata().map_or(0, |is| is.len()),
    };
    all.map(|entry| one(entry.path())).sum()
}

fn make(folder: &str, points: &str, triangles: &str) -> Done {
    let start = Instant::now();
    let (points, triangles) = (points.parse().unwrap(), triangles.parse().unwrap());
    open(folder)?.make(points, triangles)?;
    println!(
        "made {points} points and {triangles} triangles: {} MB in {:.1?}, {} MB on the disk, \
         {:?} MB of memory",
        (points + triangles) * 12 / MB as usize,
        start.elapsed(),
        size(Path::new(folder)) / MB,
        most_memory().map(|is| is / MB)
    );
    Ok(())
}

/// Paints, takes all of it back, does it once more, and looks whether everything is the same.
fn paint(folder: &str, strokes: &str, most: &str) -> Done {
    let (strokes, most): (usize, u64) = (strokes.parse().unwrap(), most.parse().unwrap());
    let mut painter = open(folder)?;
    let before = size(&Path::new(folder).join("assets"));
    let begin = Instant::now();
    let (mut took, mut changed) = (Vec::new(), 0);
    for _ in 0..strokes {
        let start = Instant::now();
        let swaps = painter.paint()?;
        took.push(start.elapsed());
        let full = swaps.iter().filter_map(|swap| swap.to.as_ref());
        changed += full.map(|piece| u64::from(piece.full)).sum::<u64>();
        painter
            .store
            .tick(&painter.project, begin.elapsed().as_millis() as u64)?;
    }
    let painted = painter.data(0).parts.clone();
    let wrote = size(&Path::new(folder).join("assets")) - before;
    took.sort();
    // The text that says which pieces the points have.
    let record = Place::Data(painter.data(0).id).file();
    let record = painter.project.files_at(&[record].into());
    let record = record.into_values().flatten();
    let millis = |took: Duration| took.as_secs_f64() * 1000.0;
    println!(
        "{strokes} strokes: {:.1} ms each, {:.1} ms at most. {} KB of pieces changed and {} KB \
         were written for each. The record has {} KB",
        millis(took[strokes / 2]),
        millis(took[strokes - 1]),
        (changed / strokes as u64) >> 10,
        (wrote / strokes as u64) >> 10,
        record.map(|bytes| bytes.len()).sum::<usize>() >> 10
    );
    let mut walk = |name: &str| -> Done<Duration> {
        let start = Instant::now();
        (0..strokes).try_for_each(|_| painter.go(name))?;
        Ok(start.elapsed())
    };
    let undone = walk("history.undo")?;
    let count = painter.points.len() / 12;
    let is = |from: usize, to: usize| painter.points[from * 12..to * 12] == points(from, to);
    let all = (0..count).step_by(10_000);
    if !all.clone().all(|from| is(from, count.min(from + 10_000))) {
        return Err("not everything was taken back".into());
    }
    let mut walk = |name: &str| (0..strokes).try_for_each(|_| painter.go(name));
    walk("history.redo")?;
    // As it is on the disk, and not only in the hand.
    let same = painter.data(0).parts == painted && painter.read_all(0)? == painter.points;
    if !same {
        return Err("doing it again gave something else".into());
    }
    if painter.project.data.len() > 1 {
        let mut from = 0;
        for piece in painter.data(1).parts.clone() {
            let bytes = painter.parts.get(painter.store.disk(), &piece);
            let to = from + piece.full as usize / 12;
            if bytes.map_err(|no| no.to_string())?[..] != triangles(from, to) {
                return Err("the triangles are not what they were".into());
            }
            from = to;
        }
    }
    let memory = most_memory().map(|is| is / MB);
    println!(
        "all of it taken back in {undone:.1?}, and done again: the same to the last bit. \
         {memory:?} MB of memory, and {most} are fine"
    );
    match memory {
        Some(memory) if memory > most => Err("that is too much memory".into()),
        _ => Ok(()),
    }
}

/// Paints until somebody stops it.
fn go_on(folder: &str) -> Done {
    let (mut painter, begin) = (open(folder)?, Instant::now());
    loop {
        painter.paint()?;
        println!("{}", painter.history.last());
        std::io::stdout().flush().map_err(|e| e.to_string())?;
        painter
            .store
            .tick(&painter.project, begin.elapsed().as_millis() as u64)?;
    }
}

/// Stops the one who paints at any moment, 200 times.
fn kill(folder: &Path) -> Done {
    let text = folder.display().to_string();
    // What has to be there after the last step that is known.
    let (mut points, mut last, mut one_more) = (points(0, POINTS), 1, 0);
    for round in 0..200 {
        let program = std::env::current_exe().unwrap();
        let program = Command::new(program)
            .args(["go on", &text])
            .stdout(Stdio::piped())
            .spawn();
        let mut program = program.map_err(|e| e.to_string())?;
        // Also while it still opens what is there.
        std::thread::sleep(Duration::from_micros(mix(round) % 100_000));
        program
            .kill()
            .and_then(|()| program.wait())
            .map_err(|e| e.to_string())?;
        let said = BufReader::new(program.stdout.take().unwrap()).lines();
        let saved = said.map_while(Result::ok).last();
        let saved = saved.map_or(last, |saved| saved.parse().unwrap());
        let painter = open(&text)?;
        let is = painter.history.last();
        if is < saved || is > saved + 1 {
            return Err(format!(
                "{round}: {saved} strokes were saved, and {is} are there"
            ));
        }
        (last..is).for_each(|number| _ = stroke(&mut points, number));
        (last, one_more) = (is, one_more + is - saved);
        if painter.points != points {
            return Err(format!(
                "{round}: the points are not those after stroke {is}"
            ));
        }
    }
    println!(
        "stopped 200 times in {last} strokes: everything that was saved is there, to the last \
         bit, and {one_more} times also the one that was not"
    );
    Ok(())
}
