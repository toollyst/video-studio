//! A project says which formulas it was made with.

use super::{Raise, put, same};
use crate::json::Json;

pub(super) const RAISE: Raise = Raise {
    kind: "project",
    from: 1,
    first: |json| {
        let first = r#"{"path":1,"progress":1,"facing":1,"layers":1,"evalOrder":1,"expr":1}"#;
        put(json, "calc", Json::read(first, json.line)?)
    },
    each: same,
    fits: true,
};
