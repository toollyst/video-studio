//! `kino`: Kopfkino without a window.

mod folder;

use std::path::Path;
use std::process::ExitCode;

use kino_engine::run_file;

const HELP: &str = "\
kino <command>

  run <project folder> <command file>
        runs the commands in the file, one on every line, on the project in the folder.
        A folder that is empty or not there becomes a new project.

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
