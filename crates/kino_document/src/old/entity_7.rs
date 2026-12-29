//! It says which files belong to it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 7,
    first: same,
    each: same,
    fits: true,
};
