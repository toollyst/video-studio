//! The lights of a set can do that as well.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 18,
    first: same,
    each: same,
    fits: true,
};
