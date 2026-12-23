//! Builds the engine for the browser.

use std::path::PathBuf;

use crate::run::{Outcome, output, read, root, run};

const OUT: &str = "packages/editor/wasm";

/// `Finished` is what visitors get. `Quick` is ready in seconds and only for working on it.
#[derive(Clone, Copy)]
pub enum Build {
    Finished,
    Quick,
}

pub fn build(build: Build) -> Outcome {
    let tool = tool()?;
    let profile = match build {
        Build::Finished => "wasm",
        Build::Quick => "wasm-quick",
    };
    let cargo = "build --locked --package kino_wasm --target wasm32-unknown-unknown --profile";
    let mut args: Vec<&str> = cargo.split(' ').collect();
    args.push(profile);
    run("cargo", &args)?;

    let made = format!("target/wasm32-unknown-unknown/{profile}/kino_wasm.wasm");
    let options = "--target web --out-name kino --remove-name-section --remove-producers-section";
    let mut args = vec![made.as_str(), "--out-dir", OUT];
    args.extend(options.split(' '));
    run(&tool, &args)
}

pub fn build_if_missing() -> Outcome {
    if root().join(OUT).join("kino.js").exists() {
        Ok(())
    } else {
        build(Build::Quick)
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
