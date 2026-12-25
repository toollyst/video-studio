//! The same for what moves in a set, see `motion_2.rs`.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 5,
    first: same,
    each: same,
    fits: true,
};
