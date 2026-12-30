//! The light of a plain day, what is taken for the sun of a photo and how narrow the light of a sun
//! is in a fog can be said. Whoever says nothing gets what it always was.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 11,
    first: same,
    each: same,
    fits: true,
};
