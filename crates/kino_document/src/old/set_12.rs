//! The same for what stands in a set, see `motion_8.rs`.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 12,
    first: same,
    each: same,
    fits: true,
};
