//! A direction can be written as three angles.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "placements",
    from: 2,
    first: same,
    each: same,
    fits: true,
};
