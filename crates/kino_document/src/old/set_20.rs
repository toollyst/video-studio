//! What is in a set says which files belong to it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 20,
    first: same,
    each: same,
    fits: true,
};
