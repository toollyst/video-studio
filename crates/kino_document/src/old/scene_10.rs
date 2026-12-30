//! Light gets lost in a fog on its way to a thing. Until then a fog only hid what was far away, and
//! one from before still does just that.

use super::{Raise, put, same};
use crate::json::{Is, Json, Problem};

pub(super) fn only_hides(json: &mut Json) -> Result<(), Problem> {
    let fog = json.get("fog").cloned();
    let Some(mut fog) = fog.filter(|fog| matches!(fog.is, Is::Object(_))) else {
        return Ok(());
    };
    put(&mut fog, "dims", Json::read("0", json.line)?)?;
    put(json, "fog", fog)
}

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 10,
    first: only_hides,
    each: same,
    fits: true,
};
