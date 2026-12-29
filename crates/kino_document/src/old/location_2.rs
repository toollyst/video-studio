//! A sky can be a photo.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "location",
    from: 2,
    first: same,
    each: same,
    fits: true,
};
