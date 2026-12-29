//! It says which files belong to it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 2,
    first: same,
    each: same,
    fits: true,
};
