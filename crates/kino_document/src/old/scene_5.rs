//! A sky can be a photo.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 5,
    first: same,
    each: same,
    fits: true,
};
