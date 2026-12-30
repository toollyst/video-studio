//! An entity is empty by itself, and what it was is the part `main` of it.

use super::{Raise, put, same};
use crate::field::object;
use crate::json::{Is, Json, Problem};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 8,
    first: into_a_part,
    each: same,
    // What was written about its body is put right by [`super::moved`].
    fits: true,
};

pub(super) fn into_a_part(json: &mut Json) -> Result<(), Problem> {
    let line = json.line;
    let mut all = object(std::mem::take(json))?;
    let mut take = |name: &str| {
        let at = all.iter().position(|(is, _)| is == name)?;
        Some(all.remove(at).1)
    };
    let (kind, body) = (take("kind"), take("body"));
    let missing = |name: &str| Problem::new(line, "is missing").named(name);
    let kind = kind.ok_or_else(|| missing("kind"))?;
    let has_eyes = matches!(kind.is.text(), Some("camera" | "light"));
    // Where something is wrong in them is still said by the line of the file.
    let group = |all: Vec<(String, Json)>, line: u32| Json {
        is: Is::Object(all),
        line,
    };
    let body = body.ok_or_else(|| missing("body"))?;
    let at = body.line;
    let part = vec![("kind".to_string(), kind), ("body".into(), body)];
    let mut parts = match take("parts") {
        Some(parts) => object(parts)?,
        None => Vec::new(),
    };
    parts.retain(|(name, _)| name != "main");
    parts.push(("main".into(), group(part, at)));
    all.push(("parts".into(), group(parts, at)));
    json.is = Is::Object(all);
    json.line = line;
    if has_eyes {
        // It was known by the kind which way these look, whatever stood here.
        put(json, "forward", Json::read("[0,0,-1]", line)?)?;
    }
    Ok(())
}
