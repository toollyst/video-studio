//! `kino`: Kopfkino without a window.

mod args;
mod folder;
mod new_file;
mod picture;
mod video;

use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::process::ExitCode;

use kino_engine::{Files, Project, film_table, run_file, set_of, where_is};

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

  info <project folder> [--json]
        how much there is in the project and how long its films are.

  picture <project folder> (--at <time> | --frame <number>) [--size <width>x<height>]
          [--camera <which>] [--report] -o <file.png>
        one frame of the first film as a PNG. The first frame is 0.
        <which> is another camera in the scene of that shot: its id, its label or its name.
        Without --size, the picture is as large as the film.

  pictures <project folder> [--from <number>] [--to <number>] [--size <width>x<height>]
           [--again] [--report] -o <folder>
        these frames and all in between, as film-000000.png and so on. A picture that is
        there already stays as it is, whatever is in it, unless --again is given.

        --report adds a line of JSON: the graphics card, how many pictures, how many seconds.

  video <project folder> [--from <number>] [--to <number>] [--size <width>x<height>]
        -o <file.mp4>
        the film, or these frames and all in between, as one MP4 with AV1 in it, without sound.

  set <project folder> <scene> -o <file>
        writes everything that stands in a scene into one file, which can be put into any scene
        of any project. The project stays as it is.
        <scene> is the id of a scene, its name or its number.

It ends with 0 when all is done, with 1 when something in the project or in the commands is
wrong, and with 2 when it was called the wrong way, a file cannot be read or written, or this
computer has no graphics card that can do it.
";

/// Why it stops. Every command ends with one of these numbers.
enum Stop {
    /// Something in the project, a command or a value is wrong.
    Wrong(String),
    /// It was called the wrong way, a file cannot be read or written, or this computer has no
    /// graphics card for it.
    Unable(String),
}

impl Stop {
    fn wrong(what: impl AsRef<str>, why: impl AsRef<str>, fix: impl AsRef<str>) -> Self {
        Self::Wrong(three_lines(what.as_ref(), why.as_ref(), fix.as_ref()))
    }
    fn unable(what: impl AsRef<str>, why: impl AsRef<str>, fix: impl AsRef<str>) -> Self {
        Self::Unable(three_lines(what.as_ref(), why.as_ref(), fix.as_ref()))
    }
}

fn three_lines(what: &str, why: &str, fix: &str) -> String {
    let one = |text: &str| text.lines().map(str::trim).collect::<Vec<_>>().join(" ");
    format!("{}\n  why: {}\n  fix: {}", one(what), one(why), one(fix))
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
        Some("set") => match &args[1..] {
            [project, scene, o, file] if o == "-o" && !project.is_empty() && !file.is_empty() => {
                set(
                    Path::new(project),
                    &scene.to_string_lossy(),
                    Path::new(file),
                )
            }
            _ => Err(Stop::Unable(
                "usage: kino set <project folder> <scene> -o <file>".into(),
            )),
        },
        Some("info") => info(&args[1..]),
        Some("picture") => picture::picture(&args[1..]),
        Some("pictures") => picture::pictures(&args[1..]),
        Some("video") => video::video(&args[1..]),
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
        args::time(&text).ok_or_else(|| Stop::Unable(format!("\"{text}\" is no time. Try 2.5s")))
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
    print(&table, "the table")?;
    if let Some(note) = note {
        eprintln!("{note}");
    }
    Ok(())
}

fn set(project: &Path, scene: &str, file: &Path) -> Result<(), Stop> {
    let files = folder::read(project).map_err(Stop::Unable)?;
    let set = set_of(&files, scene)
        .map_err(|why| Stop::Wrong(format!("{}, {why}", project.display())))?;
    folder::write_file(file, set.text.as_bytes()).map_err(Stop::Unable)?;
    println!("placed: {}, entities: {}", set.placed, set.entities);
    if set.left_out > 0 {
        let lines = if set.left_out == 1 { "line" } else { "lines" };
        eprintln!(
            "left out {} {lines} this version does not know",
            set.left_out
        );
    }
    Ok(())
}

fn info(args: &[OsString]) -> Result<(), Stop> {
    let args = args::Args::read(args, &[], &["--json"])?;
    let (files, project) = open(&args.project)?;
    let text = kino_engine::info(&files, &project, args.has("--json"));
    print(&text.map_err(film_is_wrong)?, "the answer")
}

fn film_is_wrong(why: String) -> Stop {
    let fix = "correct the film, or take an older copy of its file";
    Stop::wrong("the frames of a film cannot be counted", why, fix)
}

/// Says `text`, which is `what`, to whoever called.
fn print(text: &str, what: &str) -> Result<(), Stop> {
    match std::io::stdout().write_all(text.as_bytes()) {
        // Whoever reads it has seen enough, as `head` does.
        Err(e) if e.kind() == ErrorKind::BrokenPipe => Ok(()),
        written => written.map_err(|e| Stop::Unable(format!("{what}: {e}"))),
    }
}

/// Opens the project in a folder that has to be there, and says what in it cannot be used yet.
fn open(folder: &Path) -> Result<(Files, Project), Stop> {
    let files = if folder.is_dir() {
        folder::read(folder)
    } else {
        Err("there is no such folder".into())
    };
    let files = files.map_err(|why| {
        let what = format!("the project {} cannot be read", folder.display());
        let fix = "look whether the folder is there and may be read";
        Stop::unable(what, why, fix)
    })?;
    let (project, remarks) = Project::open(&files).map_err(|remark| {
        let fix = if files.contains_key("project.json") {
            "correct this line, or take an older copy of the file"
        } else {
            "give the folder that has a project.json in it"
        };
        let what = format!("{} cannot be opened", folder.display());
        Stop::wrong(what, remark.to_string(), fix)
    })?;
    for remark in remarks {
        eprintln!("{remark}");
    }
    Ok((files, project))
}
