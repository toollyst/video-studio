//! How dark corners are is said in a scene.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 8,
    first: same,
    each: same,
    fits: true,
};
