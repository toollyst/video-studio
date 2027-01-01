//! It also says how its pictures were calculated, which a project does too.

use super::{Raise, project_4, same};

pub(super) const RAISE: Raise = Raise {
    kind: "set",
    from: 30,
    first: project_4::first,
    each: same,
    fits: true,
};
