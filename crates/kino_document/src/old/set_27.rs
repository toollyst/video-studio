//! A scene says more of its light, and nothing that was said before means something else.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 27,
    first: same,
    each: same,
    fits: true,
};
