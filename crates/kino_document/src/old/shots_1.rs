//! A direction can be written as three angles.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "shots",
    from: 1,
    first: same,
    each: same,
    fits: true,
};
