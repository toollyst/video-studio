//! What moves while the shutter is open can be spread over its way.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 29,
    first: same,
    each: same,
    fits: true,
};
