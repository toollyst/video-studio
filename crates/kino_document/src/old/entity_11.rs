//! A group is all that stands in a scene.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 11,
    first: same,
    each: same,
    fits: true,
};
