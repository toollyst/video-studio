//! The points of a motion, and which way they lead at which moment.

use std::ops::Range;

use kino_document::{Layer, Motion, PlacementId, Point, Project};
use kino_math::{Time, length, subtract};

use crate::path::{Path, SAME};
use crate::progress::progress;

/// The layer that was made by hand and counts, and the points of its path.
pub fn by_hand(motion: &Motion) -> Option<(&Layer, &[Point])> {
    let (Some(take), Some(layer)) = motion.hand_layer() else {
        return None;
    };
    let layer = &motion.takes[take].layers[layer];
    let path = layer.position.as_ref().and_then(|p| p.path.as_ref());
    Some((layer, path.map_or(&[], |path| &path.points)))
}

/// Whether there is a point with a moment. Without one nothing goes anywhere.
#[must_use]
pub fn goes_somewhere(motion: &Motion) -> bool {
    by_hand(motion).is_some_and(|(_, points)| points.iter().any(|point| point.t.is_some()))
}

/// Which points say when it is there. One that is not later than the one before it only bends
/// the path.
fn timed(points: &[Point]) -> Vec<(usize, Time)> {
    let mut all: Vec<(usize, Time)> = Vec::new();
    for (index, point) in points.iter().enumerate() {
        if let Some(t) = point.t
            && all.last().is_none_or(|(_, last)| t > *last)
        {
            all.push((index, t));
        }
    }
    all
}

/// Whether it stands still from the one point to the other.
#[must_use]
pub fn rests(points: &[Point], from: usize, to: usize) -> bool {
    to == from + 1 && length(subtract(points[from].p, points[to].p)) < SAME
}

/// The parts of a path that are a curve of their own. One ends where something stood still
/// before it goes on. So whatever comes after that changes nothing before it.
fn parts(points: &[Point], timed: &[(usize, Time)]) -> Vec<Range<usize>> {
    let (mut parts, mut begin) = (Vec::new(), 0);
    for three in timed.windows(3) {
        let [before, at, after] = [three[0].0, three[1].0, three[2].0];
        if rests(points, before, at) && !rests(points, at, after) {
            parts.push(begin..at + 1);
            begin = at;
        }
    }
    parts.push(begin..points.len());
    parts
}

fn curve(points: &[Point]) -> Path {
    Path::through(&points.iter().map(|point| point.p).collect::<Vec<_>>())
}

/// The part of the path that counts at `time`, and how far it is on it and how fast.
pub fn walk(points: &[Point], time: Time) -> Option<(Range<usize>, Path, (f64, f64))> {
    let timed = timed(points);
    timed.first()?;
    let begun = |part: &Range<usize>| points[part.start].t.is_some_and(|t| t <= time);
    let mut parts = parts(points, &timed).into_iter().rev();
    let part = parts.find(|part| part.start == 0 || begun(part))?;
    let path = curve(&points[part.clone()]);
    let stops = timed.iter().filter(|(index, _)| part.contains(index));
    let stops: Vec<_> = stops
        .map(|(index, t)| (*t, path.stops[index - part.start]))
        .collect();
    let far = progress(&stops, time);
    Some((part, path, far))
}

/// Which place in the list belongs to a new point at `time`: between those that are earlier and
/// later, and behind what bends the path before it has come that far.
#[must_use]
pub fn place_in_path(points: &[Point], time: Time) -> usize {
    let later = |point: &Point| point.t.is_some_and(|t| t > time);
    let Some(next) = points.iter().position(later) else {
        return points.len();
    };
    let before = points[..next].iter().rposition(|point| point.t.is_some());
    let (Some(before), Some((part, path, (s, _)))) = (before, walk(points, time)) else {
        return next;
    };
    let ahead = |index: &usize| {
        let far = index
            .checked_sub(part.start)
            .and_then(|at| path.stops.get(at));
        far.is_none_or(|far| *far > s)
    };
    (before + 1..next).find(ahead).unwrap_or(next)
}

/// The points of the path of a placement, and the way through them as a line of short pieces.
/// Both are empty when it has none.
///
/// # Errors
/// When the path cannot be calculated yet.
pub fn way_of(project: &Project, id: PlacementId) -> Result<(Vec<Point>, Vec<[f64; 3]>), String> {
    let motion = project.placements.get(&id);
    let motion = motion.and_then(|(scene, _)| project.motions.get(&(*scene, id)));
    let Some((layer, points)) = motion.and_then(by_hand).filter(|(_, all)| !all.is_empty()) else {
        return Ok(<_>::default());
    };
    is_whole(layer)?;
    let mut line = vec![points[0].p];
    for part in parts(points, &timed(points)) {
        curve(&points[part]).draw(&mut line);
    }
    Ok((points.to_vec(), line))
}

pub fn is_whole(layer: &Layer) -> Result<(), String> {
    let why = "its path is added to another motion, which is not calculated yet";
    (layer.mode == "over")
        .then_some(())
        .ok_or_else(|| why.into())
}
