//! How fast a hand shakes is said where it shakes.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 11,
    first: same,
    each: same,
    fits: true,
};
