//! What moves while the shutter is open can be spread over its way.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 10,
    first: same,
    each: same,
    fits: true,
};
