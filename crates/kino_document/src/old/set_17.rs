//! The cameras of a set say what they are set to.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 17,
    first: same,
    each: same,
    fits: true,
};
