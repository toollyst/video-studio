//! A key of a value can have the shape `jump`.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 2,
    first: same,
    each: same,
    fits: true,
};
