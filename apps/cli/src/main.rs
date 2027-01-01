//! `kino`: Kopfkino without a window.

mod args;
mod check;
mod compare;
mod defaults;
mod help;
mod mesh;
mod new_file;
mod picture;
mod sound;
mod video;

use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use kino_engine::{
    Files, Folder, Found, Kind, Project, Store, Trouble, Wrong, film_table, is_sound, look,
    look_as, picture_file, run_text, set_of, sound_file, where_is,
};

use crate::new_file::NewFile;

/// Waiting for the disk after every single command would take much longer on some systems.
const SAVE_EVERY: Duration = Duration::from_millis(20);

const HELP: &str = "\
kino <command>

  help [<name>]
        everything that can be done, or what one of these names needs and answers.

  run <project folder> <command file>
        runs the commands in the file, one on every line, on the project in the folder.
        A folder that is empty or not there becomes a new project.
        Every command is saved as soon as it is done, and \"saved up to line 12\" says how far
        that is. When a command is refused, nothing in the file is done.

  add <project folder> <file> [<file> ...]
        keeps these pictures and sounds with the project, and says what each one is: one line of
        JSON. entity.setMaterial puts a picture on a surface, and audio.addClip a sound on a
        track, by its \"asset\". PNG, JPEG, WebP, WAV, FLAC, MP3, M4A,
        AAC, OGG and OPUS are fine.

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

  check <project folder>
        what is wrong in the project: the file, the line, which rule it breaks, why, and what to
        do about it. It ends with 1 when there is anything. The project stays as it is.

  compare <project folder> --calc <name>=<number> [--shots <which>] [-o <folder>]
        how different the shots of the first film would look with another way of calculating, the
        most different ones first. The project stays as it is.
        <name> is color, light, shadow or sky. \"kino run\" with project.setCalc changes all of
        them, and with shot.setCalc one. With -o there are two pictures of the frame that
        changes most in each of these shots: as it is, and as it would be.
        The number goes from 0, where nobody sees a difference, to 1.

  mesh <file.kinomesh> [--json]
        what a shape is made of: how many points, faces, parts and more, and its size in metres.
        It ends with 1 when the file is broken, and says where. The file stays as it is.

  picture <project folder> (--at <time> | --frame <number>) [--size <width>x<height>]
          [--look <name>] [--samples 1|4] [--ways <number>] [--stack <number>] [--camera <which> | --what plan]
          [--transparent] [--bits 8|16] [--quality <number>] [--report] -o <file.png | file.jpg>
        one frame of the first film as a PNG or a JPG. The first frame is 0.
        <time> is 2.5s, a timecode of the film like 00:00:07:05 or 7:05, 173f, or a whole number
        of flicks, of which a second has 705600000.
        <which> is another camera in the scene of that shot: its id, its label or its name.
        A plan is all of that scene from above, and every kind of thing has one color in it.
        Without --size, the picture is as large as the film. It can be larger than what the
        graphics card draws at once, like 16384x9216: then it is drawn in parts, which nobody sees.

        With --transparent nothing is behind what is there, and a PNG says of every point how much
        of it is covered. --bits 16 has finer colors, for a program that works on them. --quality
        is for a JPG, from 1, for the smallest file, to 100.

        --look is how good the picture gets: draft is one picture, as it is in the app while
        somebody works. fast, good and best are the mean of 8, 32 and 128. Without it, it is good
        when there is a graphics card, and otherwise draft.
        --samples is how often the edges in every point are looked at, 1 or 4, and --ways along
        how many lines every point looks for what makes a corner dark, from 0 to 16. With
        --stack every picture is the mean of so many, from 1 to 1024, and each of them shows
        another part of the time in which the shutter is open, through another place of the lens
        and lit from another place of every light. What moves, what is out of focus and the soft
        edges of shadows are as they are for a camera then, and it takes so many times as long.
        Without them, all are as in that look. All pictures and films can be made with them.

  pictures <project folder> [--shots <which>] [--from <number>] [--to <number>]
           [--size <width>x<height>] [--look <name>] [--samples 1|4] [--ways <number>] [--stack <number>]
           [--transparent] [--bits 8|16] [--again] [--progress] [--report] -o <folder>
        these frames and all in between, as film-000000.png and so on. A picture that is
        there already stays as it is, whatever is in it, unless --again is given.
        <which> are shots by their numbers or ids, with commas in between: 001-0010,001-0030.
        Then there is nothing of the others. The pictures keep the numbers they have in the film.

        --report adds a line of JSON: the graphics card, how many pictures, how many seconds,
        and what it took to draw the last one.

  video <project folder> [--shots <which>] [--from <number>] [--to <number>]
        [--size <width>x<height>] [--quality <name>] [--sound aac|flac]
        [--look <name>] [--samples 1|4] [--ways <number>] [--stack <number>] [--progress] -o <file.mp4>
        the film, or these shots or frames of it one after another, as one MP4 with AV1 in it,
        and AAC when something is heard. It also says what the project is called, and which
        timecode its frames have, unless the first one is 00:00:00:00.
        <name> is how large the file becomes: small is to send it, large to go on working with it,
        and with normal, or without --quality, nobody sees or hears what is lost. Its sound is AAC, which every program
        knows, or FLAC, of which nothing at all is lost.

        --progress says after every frame how many are done and how long the rest takes.
        It goes to where the errors go, so the answer stays the same.

  sound <project folder> [--shots <which>] [--from <number>] [--to <number>]
        [--rate 48000|96000] [--bits 16|24|32] -o <file.wav or file.flac>
        all sounds of the film, or of these shots or frames of it, as one WAV or FLAC with a
        left and a right side. A FLAC has the very same samples and is smaller. Without --rate it has 48000 samples in a second, and without --bits 24 bits
        in each. With 32 nothing is ever too loud for it. What could not be heard is said.

  --defaults <folder> <any of these>
        does it with other numbers where nobody says any, and with other names for them: those in
        the files new.json, work.json, quality.json and files.json in this folder, which look like those of
        the app in its folder \"defaults\". Without one of them, that of the app counts.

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
    /// Something is wrong, and that was the answer.
    Said,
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
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() > 1 && args[0] == "--defaults" {
        let folder = args.drain(..2).next_back().unwrap_or_default();
        _ = defaults::FOLDER.set(folder.into());
    }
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
        Some("add") => match &args[1..] {
            [project, files @ ..] if !project.is_empty() && !files.is_empty() => {
                add(Path::new(project), files)
            }
            _ => Err(Stop::Unable(
                "usage: kino add <project folder> <file> [<file> ...]".into(),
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
        Some("check") => check::check(&args[1..]),
        Some("compare") => compare::compare(&args[1..]),
        Some("mesh") => mesh::mesh(&args[1..]),
        Some("help") => match &args[1..] {
            [] => {
                print!("{}", help::all());
                Ok(())
            }
            [name] => help::one(&name.to_string_lossy()).map(|text| print!("{text}")),
            _ => Err(Stop::Unable("usage: kino help [<name>]".into())),
        },
        Some("picture") => picture::picture(&args[1..]),
        Some("pictures") => picture::pictures(&args[1..]),
        Some("video") => video::video(&args[1..]),
        Some("sound") => sound::sound(&args[1..]),
        Some(other) => Err(Stop::Unable(format!(
            "there is no command \"{other}\". See: kino --help"
        ))),
    };
    let (why, number) = match done {
        Ok(()) => return ExitCode::SUCCESS,
        Err(Stop::Said) => return ExitCode::from(1),
        Err(Stop::Wrong(why)) => (why, 1),
        Err(Stop::Unable(why)) => (why, 2),
    };
    eprintln!("{why}");
    ExitCode::from(number)
}

fn run(project: &Path, commands: &Path) -> Result<(), Stop> {
    let text = std::fs::read_to_string(commands)
        .map_err(|e| Stop::Unable(format!("{}: {e}", commands.display())))?;
    let wrong = |wrong: Wrong| {
        let file = match wrong {
            Wrong::Project(_) => project,
            Wrong::Command { .. } => commands,
            Wrong::Stopped(why) => return Stop::Unable(format!("could not save: {why}")),
        };
        Stop::Wrong(format!("{}, {wrong}", file.display()))
    };
    // First without saving, so that a command that is refused leaves the folder as it was.
    let usual = defaults::usual()?;
    let folder = Folder::new(project);
    let mut trial = look_as(&folder, &usual).map_err(|trouble| stop(project, trouble))?;
    may_change(project, &trial)?;
    say(&trial);
    trial.project.usual = usual.clone();
    let (files, history) = (&trial.files, &mut trial.history);
    run_text(&mut trial.project, history, files, &text, |_, _, _| Ok(())).map_err(wrong)?;

    let mut new = Project::default();
    new.usual = usual;
    let (mut store, mut found) =
        Store::open(folder, &new).map_err(|trouble| stop(project, trouble))?;
    if found.kind == Kind::NewBesideOthers {
        eprintln!("a new project, but other files are in this folder too");
    }
    if !found.outside.is_empty() {
        eprintln!("changed outside: {}", found.outside.join(", "));
        eprintln!("what was done before cannot be taken back any more");
    }
    if found.missed > 0 {
        eprintln!("commands that are not in these files: {}", found.missed);
    }
    let begin = now();
    let (mut asked, mut saved, mut last) = (begin, 0, 0);
    let save = |store: &mut Store<Folder>, line: u32| {
        store.sync()?;
        // Whoever reads it may have seen enough.
        _ = writeln!(std::io::stdout(), "saved up to line {line}");
        Ok(())
    };
    let ran = run_text(
        &mut found.project,
        &mut found.history,
        &found.files,
        &text,
        |line, project, history| {
            store.keep(history)?;
            last = line;
            if asked.elapsed() >= SAVE_EVERY {
                save(&mut store, line)?;
                (saved, asked) = (line, now());
            }
            store.tick(project, begin.elapsed().as_millis() as u64)
        },
    );
    let ran = ran.map_err(wrong)?;
    let end = if last > saved {
        save(&mut store, last)
    } else {
        Ok(())
    };
    end.and_then(|()| store.close(&found.project))
        .map_err(|why| wrong(Wrong::Stopped(why)))?;
    let written = store.written();
    _ = writeln!(
        std::io::stdout(),
        "commands: {ran}, files written: {written}"
    );
    Ok(())
}

/// Those that can be used are kept, also when others cannot.
fn add(project: &Path, files: &[OsString]) -> Result<(), Stop> {
    // One that cannot be read says so elsewhere, and a file beside it does no harm.
    if let Ok(found) = found(project) {
        may_change(project, &found)?;
    }
    let quiet = defaults::usual()?.work().quiet;
    let mut stop = Ok(());
    for path in files.iter().map(Path::new) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let added = std::fs::read(path)
            .map_err(|e| Stop::Unable(format!("{}: {e}", path.display())))
            .and_then(|bytes| {
                let file = match is_sound(&bytes) {
                    true => sound_file(&name, &bytes, quiet),
                    false => picture_file(&name, &bytes),
                };
                let (to, said) = file.map_err(|no| Stop::Wrong(no.say))?;
                let folder = Folder::new(project);
                folder.put_asset(&to, &bytes).map_err(Stop::Unable)?;
                print(&said, "the answer")
            });
        if let Err(why) = added {
            // The last one is said at the end, as always.
            if let Err(Stop::Wrong(why) | Stop::Unable(why)) =
                std::mem::replace(&mut stop, Err(why))
            {
                eprintln!("{why}");
            }
        }
    }
    stop
}

/// Only for how long something takes. What a project looks like never depends on it.
#[allow(clippy::disallowed_methods)]
fn now() -> Instant {
    Instant::now()
}

/// The project in a folder, with everything that was saved. Writes nothing.
fn found(project: &Path) -> Result<Found, Stop> {
    look(&Folder::new(project)).map_err(|trouble| stop(project, trouble))
}

/// Nothing is written into a project that a newer version wrote.
fn may_change(project: &Path, found: &Found) -> Result<(), Stop> {
    let why = found.project.read_only();
    why.map_or(Ok(()), |why| {
        let why = format!(
            "{}, {why}: use a newer version of this program",
            project.display()
        );
        Err(Stop::Unable(why))
    })
}

fn files(project: &Path) -> Result<Files, Stop> {
    let found = found(project)?;
    say(&found);
    Ok(found.files)
}

fn stop(project: &Path, trouble: Trouble) -> Stop {
    match trouble {
        Trouble::Wrong(remark) => Stop::Wrong(format!("{}, {remark}", project.display())),
        Trouble::Disk(why) => Stop::Unable(why),
    }
}

fn ask(project: &Path, what: &str, times: &[OsString]) -> Result<(), Stop> {
    let times = times.iter().map(|text| {
        let text = text.to_string_lossy();
        args::time(&text).ok_or_else(|| Stop::Unable(format!("\"{text}\" is no time. Try 2.5s")))
    });
    let times = times.collect::<Result<Vec<_>, _>>()?;
    let files = files(project)?;
    let lines = where_is(&files, what, &times)
        .map_err(|why| Stop::Wrong(format!("{}, {why}", project.display())))?;
    print!("{lines}");
    Ok(())
}

fn frames(project: &Path, film: Option<&str>) -> Result<(), Stop> {
    let files = files(project)?;
    let (table, note) = film_table(&files, film)
        .map_err(|why| Stop::Wrong(format!("{}, {why}", project.display())))?;
    print(&table, "the table")?;
    if let Some(note) = note {
        eprintln!("{note}");
    }
    Ok(())
}

fn set(project: &Path, scene: &str, file: &Path) -> Result<(), Stop> {
    let files = files(project)?;
    let set = set_of(&files, scene)
        .map_err(|why| Stop::Wrong(format!("{}, {why}", project.display())))?;
    NewFile::create(file)
        .and_then(|(new, mut to)| {
            to.write_all(set.text.as_bytes())
                .map_err(|e| e.to_string())?;
            new.commit(to)
        })
        .map_err(|why| Stop::Unable(format!("{}: {why}", file.display())))?;
    println!("placed: {}, entities: {}", set.placed, set.entities);
    if set.left_out > 0 {
        let lines = if set.left_out == 1 { "line" } else { "lines" };
        eprintln!(
            "left out {} {lines} about something else than what stands there",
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
    let found = if folder.is_dir() {
        look(&Folder::new(folder))
    } else {
        Err(Trouble::Disk("there is no such folder".into()))
    };
    let opened = found.and_then(|found| {
        if found.kind != Kind::Project {
            // Says what is not there.
            Project::open(&found.files)?;
        }
        Ok(found)
    });
    let found = opened.map_err(|trouble| match trouble {
        Trouble::Disk(why) => {
            let what = format!("the project {} cannot be read", folder.display());
            let fix = "look whether the folder is there and may be read";
            Stop::unable(what, why, fix)
        }
        Trouble::Wrong(remark) => {
            let fix = if folder.join("project.json").exists() {
                "correct this line, or take an older copy of the file"
            } else {
                "give the folder that has a project.json in it"
            };
            let what = format!("{} cannot be opened", folder.display());
            Stop::wrong(what, remark.to_string(), fix)
        }
    })?;
    say(&found);
    Ok((found.files, found.project))
}

fn say(found: &Found) {
    for remark in found.project.unread().iter().chain(&found.remarks) {
        eprintln!("{remark}");
    }
}
