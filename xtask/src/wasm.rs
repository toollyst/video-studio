//! Builds the engine for the browser, and the part that a page only gets when it is needed.

use std::fs;
use std::path::PathBuf;

use crate::run::{Outcome, output, read, root, run};

/// What visitors get.
const OUT: &str = "packages/editor/wasm";
/// The same with what only tests ask for.
const CHECKS: &str = "packages/editor/wasm-checks";

/// The same with the names of all functions in it, for `cargo xtask sizes`.
pub const NAMED: &str = "target/sizes";
/// What is built, and what it is called there.
const PARTS: [(&str, &str); 2] = [("kino_wasm", "kino"), ("kino_wasm_media", "media")];

/// `Finished` is what visitors get. `Quick` is ready in seconds and only for working on it.
#[derive(Clone, Copy)]
pub enum Build {
    Finished,
    Quick,
}

/// Both parts, and nothing else.
pub fn build(build: Build) -> Outcome {
    make(build, &PARTS, OUT, &[])?;
    let Build::Finished = build else {
        return Ok(());
    };
    // Before the one for the tests takes its place.
    let named = root().join(NAMED);
    fs::create_dir_all(&named).map_err(|e| format!("{}: {e}", named.display()))?;
    for (package, name) in PARTS {
        let from = root().join(made(build, package));
        let to = named.join(name).with_extension("wasm");
        fs::copy(&from, to).map_err(|e| format!("{}: {e}", from.display()))?;
    }
    Ok(())
}

/// Also the one for the tests. It is made like the finished one, because that is what they are
/// about.
pub fn build_with_checks(engine: Build) -> Outcome {
    build(engine)?;
    let checks = ["--features", "checks"];
    make(Build::Finished, &PARTS[..1], CHECKS, &checks)
}

/// Both builds have the same place in `target`, so each is taken from there before the next.
fn make(build: Build, parts: &[(&str, &str)], out: &str, more: &[&str]) -> Outcome {
    let tool = tool()?;
    let cargo = "build --locked --target wasm32-unknown-unknown --profile";
    let mut args: Vec<&str> = cargo.split(' ').collect();
    args.push(profile(build));
    for (package, _) in parts {
        args.extend(["--package", package]);
    }
    args.extend(more);
    run("cargo", &args)?;

    let options = "--target web --remove-name-section --remove-producers-section";
    for (package, name) in parts {
        let made = made(build, package);
        let mut args = vec![made.as_str(), "--out-dir", out, "--out-name", name];
        args.extend(options.split(' '));
        run(&tool, &args)?;
    }
    Ok(())
}

fn profile(build: Build) -> &'static str {
    match build {
        Build::Finished => "wasm",
        Build::Quick => "wasm-quick",
    }
}

fn made(build: Build, package: &str) -> String {
    let profile = profile(build);
    format!("target/wasm32-unknown-unknown/{profile}/{package}.wasm")
}

pub fn build_if_missing() -> Outcome {
    let there = |out, name| root().join(out).join(name).exists();
    if there(OUT, "kino.js") && there(OUT, "media.js") && there(CHECKS, "kino.js") {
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
