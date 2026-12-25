//! What a camera stands on has numbers, and a part of it need not begin and end.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 3,
    first: same,
    each: same,
    fits: true,
};
