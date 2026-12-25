//! A layer can say which values it is about. One that does not say so is about all of them.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 2,
    first: same,
    each: same,
    fits: true,
};
