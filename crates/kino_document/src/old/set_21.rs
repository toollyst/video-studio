//! A sky can be the one of an hour.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 21,
    first: same,
    each: same,
    fits: true,
};
