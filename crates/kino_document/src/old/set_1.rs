//! What moves in a set can stay at a point, as in a motion.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 1,
    first: same,
    each: same,
    fits: true,
};
