//! A light can shine through everything.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 6,
    first: same,
    each: same,
    fits: true,
};
