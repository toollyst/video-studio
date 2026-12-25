//! The same for what stands in a set, see `placements_1.rs`.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 4,
    first: same,
    each: same,
    fits: true,
};
