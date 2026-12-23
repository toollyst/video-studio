use std::path::PathBuf;
use std::process::Command;

/// Done, or why not in words for a person.
pub type Outcome<T = ()> = Result<T, String>;

/// The folder of the repository.
pub fn root() -> PathBuf {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    here.parent().map(PathBuf::from).unwrap_or(here)
}

pub fn run(program: &str, args: &[&str]) -> Outcome {
    start(Command::new(program).args(args), program, args)
}

pub fn with_env(name: &str, value: &str, program: &str, args: &[&str]) -> Outcome {
    start(
        Command::new(program).args(args).env(name, value),
        program,
        args,
    )
}

fn start(command: &mut Command, program: &str, args: &[&str]) -> Outcome {
    println!("> {program} {}", args.join(" "));
    match command.current_dir(root()).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(format!("failed: {program} {}", args.join(" "))),
        Err(e) => Err(format!(
            "{program} does not start ({e}). Try: cargo xtask setup"
        )),
    }
}

/// What the program prints.
pub fn output(program: &str, args: &[&str]) -> Outcome<String> {
    let out = Command::new(program)
        .args(args)
        .current_dir(root())
        .output()
        .map_err(|e| format!("{program} does not start: {e}"))?;
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{program} {}: {why}", args.join(" ")));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Runs pnpm. On Windows it is a script, and those have to be started by name.
pub fn node(args: &[&str]) -> Outcome {
    run(if cfg!(windows) { "pnpm.cmd" } else { "pnpm" }, args)
}

pub fn read(path: &str) -> Outcome<String> {
    std::fs::read_to_string(root().join(path)).map_err(|e| format!("{path}: {e}"))
}
