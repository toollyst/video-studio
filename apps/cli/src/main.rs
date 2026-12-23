//! `kino`: Kopfkino without a window.

mod folder;

use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::process::ExitCode;

use kino_engine::{FLICKS_PER_SECOND, Time, film_table, run_file, where_is};

const HELP: &str = "\
kino <command>

  run <project folder> <command file>
        runs the commands in the file, one on every line, on the project in the folder.
        A folder that is empty or not there becomes a new project.

  ask <project folder> where <what> <time> [<time> ...]
        says where something in a scene is at these times, which way it looks and how fast it
        is: one line of JSON for each, in metres and metres per second.
        <what> is the id of a placement, its label, or the name of its entity.
        <time> is seconds, such as 2.5s, or a whole number of flicks.

  frames <project folder> [<film>]
        a table of every frame of a film: its number, its shot, which picture of the shot it
        is, and the moment of the scene in flicks and in seconds.
        <film> is the id of a film or its name. Without it, it is the first one.

It ends with 0 when all is done, with 1 when something in the project or in the commands is
wrong, and with 2 when it was called the wrong way or a file cannot be read or written.
";

/// Why it stops. Every command ends with one of these numbers.
enum Stop {
    /// Something in the project, a command or a value is wrong.
    Wrong(String),
    /// It was called the wrong way, or a file cannot be read or written.
    Unable(String),
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let done = match args.first().map(|arg| arg.to_string_lossy()).as_deref() {
        None | Some("--help") => {
            print!("{HELP}");
            Ok(())
        }
        Some("run") => match &args[1..] {
            // Usually a variable in a shell that was never set. As a path it would be the
            // folder one happens to be in.
            [project, _] if project.is_empty() => Err(Stop::Unable(
                "the name of the project folder is empty".into(),
            )),
            [project, commands] => run(Path::new(project), Path::new(commands)),
            _ => Err(Stop::Unable(
                "usage: kino run <project folder> <command file>".into(),
            )),
        },
        Some("ask") => match &args[1..] {
            [project, question, what, times @ ..]
                if question == "where" && !project.is_empty() && !times.is_empty() =>
            {
                ask(Path::new(project), &what.to_string_lossy(), times)
            }
            _ => Err(Stop::Unable(
                "usage: kino ask <project folder> where <what> <time> [<time> ...]".into(),
            )),
        },
        Some("frames") => match &args[1..] {
            [project, film @ ..] if !project.is_empty() && film.len() < 2 => {
                let film = film.first().map(|film| film.to_string_lossy());
                frames(Path::new(project), film.as_deref())
            }
            _ => Err(Stop::Unable(
                "usage: kino frames <project folder> [<film>]".into(),
            )),
        },
        Some(other) => Err(Stop::Unable(format!(
            "there is no command \"{other}\". See: kino --help"
        ))),
    };
    let (why, number) = match done {
        Ok(()) => return ExitCode::SUCCESS,
        Err(Stop::Wrong(why)) => (why, 1),
        Err(Stop::Unable(why)) => (why, 2),
    };
    eprintln!("{why}");
    ExitCode::from(number)
}

fn run(project: &Path, commands: &Path) -> Result<(), Stop> {
    let text = std::fs::read_to_string(commands)
        .map_err(|e| Stop::Unable(format!("{}: {e}", commands.display())))?;
    let before = folder::read(project).map_err(Stop::Unable)?;
    let ran = run_file(&before, &text).map_err(|wrong| {
        let file = match wrong {
            kino_engine::Wrong::Project(_) => project,
            kino_engine::Wrong::Command { .. } => commands,
        };
        Stop::Wrong(format!("{}, {wrong}", file.display()))
    })?;
    let written = folder::write(project, &before, &ran.files).map_err(Stop::Unable)?;
    println!("commands: {}, files written: {written}", ran.commands);
    Ok(())
}

fn ask(project: &Path, what: &str, times: &[OsString]) -> Result<(), Stop> {
    let times = times.iter().map(|text| {
        let text = text.to_string_lossy();
        time(&text).ok_or_else(|| Stop::Unable(format!("\"{text}\" is no time. Try 2.5s")))
    });
    let times = times.collect::<Result<Vec<_>, _>>()?;
    let files = folder::read(project).map_err(Stop::Unable)?;
    let lines = where_is(&files, what, &times)
        .map_err(|why| Stop::Wrong(format!("{}, {why}", project.display())))?;
    print!("{lines}");
    Ok(())
}

fn frames(project: &Path, film: Option<&str>) -> Result<(), Stop> {
    let files = folder::read(project).map_err(Stop::Unable)?;
    let (table, note) = film_table(&files, film)
        .map_err(|why| Stop::Wrong(format!("{}, {why}", project.display())))?;
    match std::io::stdout().write_all(table.as_bytes()) {
        // Whoever reads it has seen enough, as `head` does.
        Err(e) if e.kind() == ErrorKind::BrokenPipe => {}
        written => written.map_err(|e| Stop::Unable(format!("the table: {e}")))?,
    }
    if let Some(note) = note {
        eprintln!("{note}");
    }
    Ok(())
}

/// Seconds with an `s` at the end, or flicks.
fn time(text: &str) -> Option<Time> {
    let Some(seconds) = text.strip_suffix('s') else {
        return text.parse().ok().map(Time::from_flicks);
    };
    let flicks = seconds.parse::<f64>().ok()? * FLICKS_PER_SECOND as f64;
    // Further away there are no flicks to count.
    (flicks.abs() < i64::MAX as f64).then(|| Time::from_flicks(flicks.round() as i64))
}
