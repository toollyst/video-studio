//! A scene says how much of the light of the day comes into it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 1,
    first: same,
    each: same,
    fits: true,
};
