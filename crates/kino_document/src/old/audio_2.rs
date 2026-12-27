//! A fade that is cut goes on in the other part of its sound. Before it was gone from both, so
//! nothing of an older file is cut.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "audio",
    from: 2,
    first: same,
    each: same,
    fits: true,
};
