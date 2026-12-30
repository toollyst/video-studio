//! There can be a fog in a scene.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 7,
    first: same,
    each: same,
    fits: true,
};
