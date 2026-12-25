//! The same for what moves in a set, see `motion_3.rs`.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 6,
    first: same,
    each: same,
    fits: true,
};
