//! A shot can have other formulas for its pictures than the project.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "shots",
    from: 2,
    first: same,
    each: same,
    fits: true,
};
