//! A fog in a scene that lights got through as if it was not there says so.

use super::{Raise, put, same, scene_10};
use crate::json::Is;

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 26,
    first: |json| {
        let Some(mut all) = json.get("scenes").cloned() else {
            return Ok(());
        };
        if let Is::List(all) = &mut all.is {
            all.iter_mut().try_for_each(scene_10::only_hides)?;
        }
        put(json, "scenes", all)
    },
    each: same,
    fits: true,
};
