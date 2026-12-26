//! What something follows can say on which side of that it is. Before this nothing was calculated
//! of it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 7,
    first: same,
    each: same,
    fits: true,
};
