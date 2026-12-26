//! What a camera stands on can go on without an end.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 5,
    first: same,
    each: same,
    fits: true,
};
