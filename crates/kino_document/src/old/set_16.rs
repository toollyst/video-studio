//! A set says as well how a picture is cut out of a sensor.

use super::{Raise, project_2, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 16,
    first: project_2::first,
    each: same,
    fits: true,
};
