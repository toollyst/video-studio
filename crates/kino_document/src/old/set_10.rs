//! The same for the layers in a set, see `motion_6.rs`.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 10,
    first: same,
    each: same,
    fits: true,
};
