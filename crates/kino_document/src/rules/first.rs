//! V-05: a path begins at a moment.

use super::times::{called, paths};
use super::{Broken, Rule, field, motion};
use crate::change::{Place, Step};
use crate::files::Project;

pub fn look(project: &Project, at: Place, out: &mut Vec<Broken>) {
    for (path, points, moves) in motion(project, at).map(paths).unwrap_or_default() {
        if let Some(first) = points.first().filter(|first| moves && first.t.is_none()) {
            let say = format!(
                "the path of {} begins at the point {}, which has no time",
                project.name(at),
                called(first)
            );
            let path = [&path[..], &[Step::At(0), field("t")]].concat();
            let fix = "give the first point a time";
            out.push(Broken::new(Rule::First, at, path, say, fix).stops(true));
        }
    }
}
