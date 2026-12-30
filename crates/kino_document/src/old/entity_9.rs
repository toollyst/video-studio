//! How large a sun is in the sky is said in it.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 9,
    first: same,
    each: same,
    fits: true,
};
