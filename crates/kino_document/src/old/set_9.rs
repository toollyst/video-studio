//! The same for what stands in a set, see `placements_3.rs`.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 9,
    first: same,
    each: same,
    fits: true,
};
