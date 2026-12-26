//! What a camera does for a while can have no beginning. Before this everything had one.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 8,
    first: same,
    each: same,
    fits: true,
};
