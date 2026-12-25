//! A picture on a surface can say that it stands upright as its file says. One that does not say so
//! is as its points stand in the file, as before.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "entity",
    from: 1,
    first: same,
    each: same,
    fits: true,
};
