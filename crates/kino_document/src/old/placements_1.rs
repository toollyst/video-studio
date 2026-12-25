//! What goes along with another one can do without its size, and what stands in a scene can lean.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "placements",
    from: 1,
    first: same,
    each: same,
    fits: true,
};
