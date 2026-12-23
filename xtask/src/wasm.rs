//! Builds the engine for the browser.

use std::path::PathBuf;

use crate::run::{Outcome, output, read, root, run};

/// What visitors get.
const OUT: &str = "packages/editor/wasm";
/// The same with what only tests ask for.
const CHECKS: &str = "packages/editor/wasm-checks";

/// `Finished` is what visitors get. `Quick` is ready in seconds and only for working on it.
#[derive(Clone, Copy)]
pub enum Build {
    Finished,
    Quick,
}

/// The engine, and nothing else.
pub fn build(build: Build) -> Outcome {
    make(build, OUT, &[])
}

/// Also the one for the tests. It is made like the finished one, because that is what they are
/// about.
pub fn build_with_checks(engine: Build) -> Outcome {
    build(engine)?;
    make(Build::Finished, CHECKS, &["--features", "checks"])
}

/// Both builds have the same place in `target`, so each is taken from there before the next.
fn make(build: Build, out: &str, more: &[&str]) -> Outcome {
    let tool = tool()?;
    let profile = match build {
        Build::Finished => "wasm",
        Build::Quick => "wasm-quick",
    };
    let cargo = "build --locked --package kino_wasm --target wasm32-unknown-unknown --profile";
    let mut args: Vec<&str> = cargo.split(' ').collect();
    args.push(profile);
    args.extend(more);
    run("cargo", &args)?;

    let made = format!("target/wasm32-unknown-unknown/{profile}/kino_wasm.wasm");
    let options = "--target web --out-name kino --remove-name-section --remove-producers-section";
    let mut args = vec![made.as_str(), "--out-dir", out];
    args.extend(options.split(' '));
    run(&tool, &args)
}

pub fn build_if_missing() -> Outcome {
    let there = |out| root().join(out).join("kino.js").exists();
    if there(OUT) && there(CHECKS) {
        Ok(())
    } else {
        build_with_checks(Build::Quick)
    }
}

/// `wasm-bindgen`, in exactly the version the code was built for.
pub fn tool() -> Outcome<String> {
    let lock = read("Cargo.lock")?;
    let wanted = lock
        .split("[[package]]")
        .find(|package| package.contains("\nname = \"wasm-bindgen\"\n"))
        .and_then(|package| package.split("version = \"").nth(1)?.split('"').next())
        .ok_or("Cargo.lock does not have wasm-bindgen")?;
    let name = "wasm-bindgen";
    match output(name, &["--version"]) {
        Ok(found) if found.trim().ends_with(wanted) => Ok(name.into()),
        found => Err(format!(
            "wasm-bindgen {wanted} is needed, found {}: cargo install wasm-bindgen-cli --version {wanted} --locked",
            found.as_deref().map_or("none", str::trim)
        )),
    }
}

pub fn page() -> PathBuf {
    root().join("apps/web/dist")
}
