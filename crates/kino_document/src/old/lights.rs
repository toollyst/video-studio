//! What the step from entity/6 forgot: since then a light has shadows when it says nothing, and one
//! from before had none. The step was released, so it stays as it is. From the number after it
//! nobody can tell any more which lights those are, so it is done for files from before it.

use super::put;
use crate::json::{Is, Json, Problem};

pub(super) fn go_on(json: &mut Json) -> Result<(), Problem> {
    if json.get("kind").and_then(|kind| kind.is.text()) != Some("light") {
        return Ok(());
    }
    let Some(mut body) = json.get("body").cloned() else {
        return Ok(());
    };
    let none = || Is::Object(Vec::new()).into();
    let mut params = body.get("params").cloned().unwrap_or_else(none);
    // What is none is said by who reads it.
    if matches!((&body.is, &params.is), (Is::Object(_), Is::Object(_))) {
        put(&mut params, "shadows", Json::read("false", json.line)?)?;
        put(&mut body, "params", params)?;
        put(json, "body", body)?;
    }
    Ok(())
}
