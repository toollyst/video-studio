//! It also says how a picture is cut out of a sensor.

use super::{Raise, put, same};
use crate::json::{Is, Json, Problem};

/// What is older sees all of the width of a sensor.
pub(super) fn first(json: &mut Json) -> Result<(), Problem> {
    let Some(mut calc) = json.get("calc").cloned() else {
        return Ok(());
    };
    // What is none is said by who reads it.
    if matches!(calc.is, Is::Object(_)) {
        put(&mut calc, "lens", Json::read("1", json.line)?)?;
        put(json, "calc", calc)?;
    }
    Ok(())
}

pub(super) const RAISE: Raise = Raise {
    kind: "project",
    from: 2,
    first,
    each: same,
    fits: true,
};
