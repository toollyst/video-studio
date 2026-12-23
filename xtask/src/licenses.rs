//! Everything we use needs a license that somebody has read and that fits ours.

use serde_json::Value;

use crate::run::{Outcome, output, run};

/// For what visitors get. The Rust side has the same list in `deny.toml`.
const SHIPPED: [&str; 7] = [
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "MIT",
    "MIT OR Apache-2.0",
    "Zlib",
];
/// Fine as a tool on our own computers as well.
const TOOLS: [&str; 1] = ["MPL-2.0"];

pub fn check() -> Outcome {
    run("cargo", &["deny", "check"])?;
    let shipped = unknown(&list(&["--prod"])?, &SHIPPED);
    let tools = unknown(&list(&[])?, &[&SHIPPED[..], &TOOLS[..]].concat());
    if shipped.is_empty() && tools.is_empty() {
        println!("licenses: all known");
        return Ok(());
    }
    Err(format!(
        "Nobody has said yet that these licenses fit ours:\n  {}",
        [shipped, tools].concat().join("\n  ")
    ))
}

fn list(which: &[&str]) -> Outcome<Value> {
    let pnpm = if cfg!(windows) { "pnpm.cmd" } else { "pnpm" };
    let text = output(pnpm, &[&["licenses", "list", "--json"], which].concat())?;
    serde_json::from_str(&text).map_err(|e| format!("pnpm licenses: {e}"))
}

fn unknown(licenses: &Value, known: &[&str]) -> Vec<String> {
    let Some(licenses) = licenses.as_object() else {
        return vec!["pnpm gave no list".into()];
    };
    let mut found = Vec::new();
    for (license, packages) in licenses {
        if !known.contains(&license.as_str()) {
            for package in packages.as_array().into_iter().flatten() {
                found.push(format!(
                    "{} ({license})",
                    package["name"].as_str().unwrap_or("?")
                ));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_license_nobody_has_read_is_named() {
        let list = serde_json::json!({
            "MIT": [{ "name": "fine" }],
            "GPL-3.0": [{ "name": "not-fine" }],
        });
        assert_eq!(unknown(&list, &SHIPPED), ["not-fine (GPL-3.0)"]);
        assert_eq!(unknown(&Value::Null, &SHIPPED).len(), 1);
    }
}
