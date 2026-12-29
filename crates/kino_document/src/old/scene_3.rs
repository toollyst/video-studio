//! The sun that a scene has of its own can shine through everything.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 3,
    first: same,
    each: same,
    fits: true,
};
