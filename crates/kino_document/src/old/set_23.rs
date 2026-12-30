//! How fast a hand shakes is said where it shakes.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 23,
    first: same,
    each: same,
    fits: true,
};
