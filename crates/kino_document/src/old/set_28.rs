//! What a camera is sharp on can go on without an end, and be at one point of it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 28,
    first: same,
    each: same,
    fits: true,
};
