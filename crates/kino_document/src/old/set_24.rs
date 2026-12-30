//! What an entity in it was is a part of it.

use super::{Raise, entity_8, put, same};
use crate::json::Is;

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 24,
    first: |json| {
        let Some(mut all) = json.get("entities").cloned() else {
            return Ok(());
        };
        if let Is::List(all) = &mut all.is {
            all.iter_mut().try_for_each(entity_8::into_a_part)?;
        }
        put(json, "entities", all)
    },
    each: same,
    fits: true,
};
