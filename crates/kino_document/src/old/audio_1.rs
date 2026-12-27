//! A sound can have a name.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "audio",
    from: 1,
    first: same,
    each: same,
    fits: true,
};
