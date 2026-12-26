//! A key can have the shape `jump`.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 9,
    first: same,
    each: same,
    fits: true,
};
