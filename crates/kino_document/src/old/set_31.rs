//! A group is all that stands in a scene. A set has none.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 31,
    first: same,
    each: same,
    fits: true,
};
