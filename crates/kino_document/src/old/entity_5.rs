//! A light can have a temperature and a color, shine from one place, and be a spot.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 5,
    first: same,
    each: same,
    fits: true,
};
