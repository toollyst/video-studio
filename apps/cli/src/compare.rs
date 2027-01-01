//! `kino compare`: what another way of calculating would change, before it is used.

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use kino_engine::{Engine, Field, Is, Json, ShotId, Small};

use crate::args::Args;
use crate::picture::{Film, no_place, not_written, start, write_png};
use crate::{Stop, print};

/// What was found of one shot: how different it is, its number, and the frames with their own.
struct Found {
    far: f64,
    shot: ShotId,
    number: String,
    /// The number of the way that only this shot has.
    own: Option<i64>,
    frames: Vec<(i64, f64)>,
}

pub fn compare(args: &[OsString]) -> Result<(), Stop> {
    let args = Args::read(args, &["--calc", "--shots", "--look", "-o"], &[])?;
    let calc = args.text("--calc").unwrap_or_default();
    let read = calc.split_once('=');
    let read = read.and_then(|(name, to)| Some((name, to.parse::<i64>().ok()?)));
    let Some((name, to)) = read else {
        let what = format!("--calc is \"{calc}\"");
        let why = "it says what is calculated, and the number of another way";
        return Err(Stop::unable(what, why, "write it as in --calc light=2"));
    };
    let film = Film::open(&args.project)?;
    let shots = match args.text("--shots") {
        Some(shots) => film.shots(&shots)?,
        None => film.frames.shots.iter().map(|shot| shot.shot).collect(),
    };
    let folder = args.text("-o").map(PathBuf::from);
    if let Some(folder) = &folder {
        fs::create_dir_all(folder).map_err(|e| no_place(folder, &e.to_string()))?;
    }
    let mut engine = start(&film, None, &args.look()?)?;
    let mut all = Vec::new();
    for shot in shots {
        all.push(found(&mut engine, &film, shot, (name, to))?);
    }
    // Those that are as different stay in the order of the film.
    all.sort_by(|a, b| b.far.total_cmp(&a.far));
    let mut said = String::new();
    for one in &all {
        let Found {
            far,
            number,
            own,
            frames,
            ..
        } = one;
        let each: Vec<_> = frames
            .iter()
            .map(|(n, far)| format!("{n}: {far:.4}"))
            .collect();
        said += &format!("{number}  {far:.4}  (frame {})", each.join(", "));
        if let Some(own) = own {
            said +=
                &format!("  has {name} {own} for itself, so project.setCalc leaves it as it is");
        }
        said.push('\n');
        if let Some(folder) = &folder {
            both(&mut engine, one, folder, (name, to))?;
        }
    }
    let other = all.iter().filter(|one| one.far > 0.0).count();
    said += &format!("{other} of {} shots would look different\n", all.len());
    print(&said, "the answer")
}

fn found(
    engine: &mut Engine,
    film: &Film,
    shot: ShotId,
    (name, to): (&str, i64),
) -> Result<Found, Stop> {
    let asked = format!(
        r#"{{"name":"shot.compareCalc","args":{{"shot":"{shot}","name":{name:?},"to":{to}}}}}"#
    );
    let number = film.project.shots[&shot].1.number.clone();
    let not_drawn = |why: String| {
        let what = format!("shot {number} could not be drawn");
        Stop::unable(what, why, "try again")
    };
    let said =
        pollster::block_on(engine.ask_drawn(&asked)).map_err(|e| not_drawn(e.to_string()))?;
    let said = Json::read(&said, 1).map_err(|e| not_drawn(format!("{e:?}")))?;
    if let Some(no) = said.get("refused") {
        let fix: String = of(no, "fix");
        return Err(Stop::unable(
            "this cannot be compared",
            of::<String>(no, "say"),
            fix,
        ));
    }
    let frames = match said.get("frames").map(|frames| &frames.is) {
        Some(Is::List(all)) => all
            .iter()
            .map(|one| (of(one, "n"), of(one, "far")))
            .collect(),
        _ => Vec::new(),
    };
    Ok(Found {
        far: of(&said, "far"),
        own: of::<bool>(&said, "own").then(|| of(&said, "is")),
        shot,
        number,
        frames,
    })
}

/// Writes the frame that changes most, as it is and as it would be.
fn both(
    engine: &mut Engine,
    one: &Found,
    folder: &std::path::Path,
    (name, to): (&str, i64),
) -> Result<(), Stop> {
    let most = one.frames.iter().max_by(|a, b| a.1.total_cmp(&b.1));
    let Some((n, _)) = most.filter(|(_, far)| *far > 0.0) else {
        return Ok(());
    };
    for (word, calc) in [
        ("now".to_string(), String::new()),
        (
            format!("{name}-{to}"),
            format!(r#","calc":{{{name:?}:{to}}}"#),
        ),
    ] {
        let to = folder.join(format!("{}-frame-{n}-{word}.png", one.number));
        let of = format!(r#"{{"shot":"{}","n":{n}{calc}}}"#, one.shot);
        let of = Small::read(&of).map_err(|no| not_written(&to, &no.say))?;
        let drawn = pollster::block_on(engine.small_picture(of, None));
        let drawn = drawn.map_err(|e| not_written(&to, &e.to_string()))?;
        if let Some((_, picture)) = drawn {
            write_png(&to, &picture).map_err(|why| not_written(&to, &why))?;
        }
    }
    Ok(())
}

fn of<T: Field + Default>(json: &Json, name: &str) -> T {
    let value = json.get(name).cloned();
    value.and_then(|value| value.to().ok()).unwrap_or_default()
}
