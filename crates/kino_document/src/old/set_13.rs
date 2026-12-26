//! A key in it can have the shape `jump`.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 13,
    first: same,
    each: same,
    fits: true,
};
