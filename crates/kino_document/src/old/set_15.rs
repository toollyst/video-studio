//! An entity in it can be one of the new shapes.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 15,
    first: same,
    each: same,
    fits: true,
};
