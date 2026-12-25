//! What stands in it can be turned around each axis on its own.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 7,
    first: same,
    each: same,
    fits: true,
};
