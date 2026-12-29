//! A scene can be as bright as its sky says.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "scene",
    from: 6,
    first: same,
    each: same,
    fits: true,
};
