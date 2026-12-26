//! A path can say from when on something looks along it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 10,
    first: same,
    each: same,
    fits: true,
};
