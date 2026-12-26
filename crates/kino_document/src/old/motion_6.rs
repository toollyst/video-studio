//! A layer that adds can say how its angles are added.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 6,
    first: same,
    each: same,
    fits: true,
};
