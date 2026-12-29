//! It says which files belong to it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "film",
    from: 1,
    first: same,
    each: same,
    fits: true,
};
