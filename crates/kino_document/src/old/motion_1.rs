//! A point can say how long something stays there, and how fast it comes and goes. One that does
//! not say so is passed as before.

use super::{Raise, same};

pub(super) const RAISE: Raise = Raise {
    kind: "motion",
    from: 1,
    first: same,
    each: same,
    fits: true,
};
