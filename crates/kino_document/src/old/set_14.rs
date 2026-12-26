//! A path in it can say from when on something looks along it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 14,
    first: same,
    each: same,
    fits: true,
};
