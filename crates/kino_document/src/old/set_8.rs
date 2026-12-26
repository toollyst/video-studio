//! What a camera in it stands on can go on without an end.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 8,
    first: same,
    each: same,
    fits: true,
};
