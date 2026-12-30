//! What the sky of a scene is made of stands in the scene.

use super::{Raise, put, same, scene_9};
use crate::json::Is;

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 25,
    first: |json| {
        let Some(mut all) = json.get("scenes").cloned() else {
            return Ok(());
        };
        if let Is::List(all) = &mut all.is {
            all.iter_mut().try_for_each(scene_9::on_earth)?;
        }
        put(json, "scenes", all)
    },
    each: same,
    fits: true,
};
