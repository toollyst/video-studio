//! The same for what stands in a set, see `motion_7.rs`.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 11,
    first: same,
    each: same,
    fits: true,
};
