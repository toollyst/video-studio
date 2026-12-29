//! A sky can be the one of an hour.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 4,
    first: same,
    each: same,
    fits: true,
};
