//! There are more shapes, and each can say what of it is where it is put.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 3,
    first: same,
    each: same,
    fits: true,
};
