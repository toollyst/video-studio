//! What moves only every so many frames can say how many of them a second has, and need not say
//! from when to when. Nobody calculated that before.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "placements",
    from: 3,
    first: same,
    each: same,
    fits: true,
};
