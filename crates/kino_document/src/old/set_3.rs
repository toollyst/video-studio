//! The pictures in a set can say that they stand upright, as in an entity.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 3,
    first: same,
    each: same,
    fits: true,
};
