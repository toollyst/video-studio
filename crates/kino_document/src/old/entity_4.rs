//! A camera can say what it is set to.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 4,
    first: same,
    each: same,
    fits: true,
};
