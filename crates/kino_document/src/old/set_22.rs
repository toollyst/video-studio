//! A sky can be a photo.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 22,
    first: same,
    each: same,
    fits: true,
};
