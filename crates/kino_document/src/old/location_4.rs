//! Its sky says what a plain day is like, and what is taken for the sun of a photo.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "location",
    from: 4,
    first: same,
    each: same,
    fits: true,
};
