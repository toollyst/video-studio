//! It also says how its pictures are calculated.

use super::{Raise, put, same};
use crate::json::{Is, Json, Problem};

/// What is older was drawn with the first of each.
pub(super) fn first(json: &mut Json) -> Result<(), Problem> {
    let Some(mut calc) = json.get("calc").cloned() else {
        return Ok(());
    };
    // What is none is said by who reads it.
    if matches!(calc.is, Is::Object(_)) {
        for name in ["color", "light", "shadow", "sky"] {
            put(&mut calc, name, Json::read("1", json.line)?)?;
        }
        put(json, "calc", calc)?;
    }
    Ok(())
}

pub(super) const RAISE: Raise = Raise {
    kind: "project",
    from: 4,
    first,
    each: same,
    fits: true,
};
