//! Every development command, in one place: `cargo xtask`.

mod api;
mod formats;
mod guard;
mod layers;
mod licenses;
mod numbers;
mod room;
mod run;
mod sizes;
mod times;
mod wasm;

use std::process::ExitCode;

use run::{Outcome, node, run};
use wasm::Build;

const HELP: &str = "\
cargo xtask <command>

  setup           check the tools, install packages, turn on the commit check
  dev             build the engine and open the page; run again after changing Rust
  api             write what can be done for the web side      --check  is it up to date
  check           everything quick that CI checks
  test            tests without a browser      --accept  the new pictures are right
  browser         build the page and test it in a real browser
  wasm            build the engine for the browser
  sizes           what a visitor downloads, and whether it is within the budget
  times <file>    how long each test took, from what the tests wrote about themselves
  shares <files>  keep how long each file of browser tests takes, so that CI can share them out
  layers          is every crate using only what it may
  numbers         has every number in the engine a reason to be there
  licenses        may we use everything we use, and is any of it known to be unsafe
  guard [range]   is anything private about to be committed, or in these commits
  formats [range] is everything still there that old projects are read with
  room            how big the target folder is, and make room if it is too big
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let outcome = match words.as_slice() {
        ["setup"] => setup(),
        ["dev"] => room::make()
            .and_then(|()| wasm::build(Build::Quick))
            .and_then(|()| node(&["exec", "vite", "apps/web"])),
        ["api"] => api::write(),
        ["api", "--check"] => api::check(),
        ["check"] => check(),
        ["test"] => test(false),
        ["test", "--accept"] => test(true),
        ["browser"] => browser(),
        ["wasm"] => wasm::build_with_checks(Build::Finished),
        ["sizes"] => sizes::check(),
        ["times", file] => times::tell(file),
        ["shares", files @ ..] if !files.is_empty() => times::keep(files),
        ["layers"] => layers::check(),
        ["licenses"] => licenses::check(),
        ["numbers"] => numbers::check(),
        ["guard"] => guard::staged(),
        ["guard", range] => guard::commits(range),
        ["formats"] => formats::check(None),
        ["formats", range] => formats::check(Some(range)),
        ["room"] => room::make(),
        _ => {
            print!("{HELP}");
            return if words.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("\n{why}");
            ExitCode::FAILURE
        }
    }
}

fn setup() -> Outcome {
    let tools = [
        (
            "cargo-nextest",
            &["nextest", "--version"][..],
            "cargo install cargo-nextest --locked",
        ),
        (
            "node",
            &["--version"][..],
            "https://nodejs.org (26 or newer)",
        ),
        ("pnpm", &["--version"][..], "npm install --global pnpm"),
    ];
    let mut missing = String::new();
    for (tool, args, how) in tools {
        if run::output(tool, args).is_err() {
            missing += &format!("  {tool}: {how}\n");
        }
    }
    if let Err(why) = wasm::tool() {
        missing += &format!("  {why}\n");
    }
    if !missing.is_empty() {
        return Err(format!("These are missing:\n{missing}"));
    }
    run("git", &["config", "core.hooksPath", ".githooks"])?;
    node(&["install"])?;
    println!("Ready. Next: cargo xtask dev");
    Ok(())
}

fn check() -> Outcome {
    room::make()?;
    run("cargo", &["fmt", "--all", "--check"])?;
    layers::check()?;
    numbers::check()?;
    formats::check(None)?;
    api::check()?;
    run(
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--locked",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    node(&["run", "lint"])?;
    wasm::build_if_missing()?;
    node(&["run", "types"])
}

fn test(accept: bool) -> Outcome {
    room::make()?;
    if accept {
        run::with_env(
            "KINO_ACCEPT",
            "1",
            "cargo",
            &["nextest", "run", "--workspace", "--locked"],
        )?;
    } else {
        run("cargo", &["nextest", "run", "--workspace", "--locked"])?;
    }
    wasm::build_with_checks(Build::Quick)?;
    node(&["run", "test"])
}

fn browser() -> Outcome {
    wasm::build(Build::Finished)?;
    node(&["run", "build"])?;
    sizes::check()?;
    node(&["run", "browser"])
}
