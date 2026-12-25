//! Something can be turned around each axis on its own.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 4,
    first: same,
    each: same,
    fits: true,
};
