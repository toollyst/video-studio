//! What a sky is made of can stand in it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "location",
    from: 3,
    first: same,
    each: same,
    fits: true,
};
