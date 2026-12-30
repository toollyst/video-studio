//! Contrast can turn around any light. Until then that was always middle grey, which it is for
//! whoever says nothing.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "film",
    from: 2,
    first: same,
    each: same,
    fits: true,
};
