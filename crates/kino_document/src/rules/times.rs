//! V-04: the moments on a path follow each other, at least a millisecond after it has left the
//! one before.

use super::{Broken, MOMENT, Rule, field, layers, motion, seconds, way};
use crate::change::{Place, Step};
use crate::files::Project;
use crate::records::{Motion, Point};

pub fn look(project: &Project, at: Place, out: &mut Vec<Broken>) {
    for (path, points, _) in motion(project, at).map(paths).unwrap_or_default() {
        let mut last: Option<i64> = None;
        for (i, point) in points.iter().enumerate() {
            let (Some(t), Some(leaves)) = (point.t, point.leaves()) else {
                continue;
            };
            let Some(before) = last.replace(leaves.flicks()) else {
                continue;
            };
            let next = before.saturating_add(MOMENT);
            if t.flicks() >= next {
                continue;
            }
            let [before, next] = [before, next]
                .map(kino_math::Time::from_flicks)
                .map(seconds);
            let (point, who) = (called(point), project.name(at));
            let say = format!(
                "the point {point} of {who} is at {}, but it is at the one before until {before}",
                seconds(t)
            );
            let fix = format!("give it a time of {next} or later, or take its time away");
            let path = [&path[..], &[Step::At(i), field("t")]].concat();
            out.push(Broken::new(Rule::Times, at, path, say, fix).stops(true));
        }
    }
}

pub fn called(point: &Point) -> String {
    let name = point.name.as_ref().map(|name| format!("\"{name}\""));
    name.unwrap_or_else(|| point.id.to_string())
}

/// The points of every path of a motion, the way to them, and whether they say where it is at
/// which moment. Those of something that is done need not.
pub fn paths(motion: &Motion) -> Vec<(Vec<Step>, &[Point], bool)> {
    let mut all = Vec::new();
    for (_, to, layer) in layers(motion) {
        if let Some(position) = &layer.position {
            if let Some(path) = &position.path {
                let to = way(&to, "position.path.points", &[]);
                all.push((to, &path.points[..], true));
            }
            for (i, span) in position.spans.iter().enumerate() {
                if let Some(path) = &span.path {
                    let to = way(&to, "position.spans.#.path.points", &[i]);
                    all.push((to, &path.points[..], true));
                }
            }
        }
        for (i, act) in layer.acts.iter().enumerate() {
            all.push((way(&to, "acts.#.path", &[i]), &act.path[..], false));
        }
    }
    all
}
