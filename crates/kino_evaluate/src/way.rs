//! The points of a motion, and which way they lead at which moment.

pub(crate) mod facing;
pub(crate) mod follow;
pub(crate) mod legs;
pub(crate) mod opened;
pub(crate) mod path;
pub(crate) mod progress;
pub(crate) mod rig;
pub(crate) mod trace;
pub(crate) mod trail;

use std::cell::OnceCell;
use std::ops::Range;

use kino_document::{Calc, During, Early, Layer, LayerId, Motion, PlacementId, Point, Project};
use kino_math::{Bezier, Time, add, length, on_curve, subtract};

use crate::way::follow::follows;
use crate::way::path::{Corners, Path, SAME};
use crate::way::progress::{Stop, progress, reaches};

/// The layer that was made by hand and counts, and the points of its path.
#[must_use]
pub fn by_hand(motion: &Motion) -> Option<(&Layer, &[Point])> {
    let (Some(take), Some(layer)) = motion.hand_layer() else {
        return None;
    };
    let layer = &motion.takes[take].layers[layer];
    Some((layer, points_of(layer)))
}

/// The points of the path in a layer.
pub(crate) fn points_of(layer: &Layer) -> &[Point] {
    let path = layer.position.as_ref().and_then(|p| p.path.as_ref());
    path.map_or(&[], |path| &path.points)
}

/// Whether a layer that was made by hand has a point with a moment or keys along an axis, or
/// follows something. Without that nothing goes anywhere.
#[must_use]
pub fn goes_somewhere(motion: &Motion) -> bool {
    has_moments(motion) || by_hands(motion).any(follows)
}

/// Whether it does that only because it follows something, without any path or keys.
#[must_use]
pub fn only_follows(motion: &Motion) -> bool {
    !has_moments(motion) && by_hands(motion).any(follows)
}

fn by_hands(motion: &Motion) -> impl Iterator<Item = &Layer> {
    motion.layers().iter().filter(|layer| layer.from == "hand")
}

fn has_moments(motion: &Motion) -> bool {
    by_hands(motion).any(|layer| {
        let mut points = points_of(layer).iter();
        points.any(|point| point.t.is_some()) || layer.going().is_some()
    })
}

/// Which points say when it is there: the moments it comes and goes. One where it would have to
/// be before it has left the one before only bends the path.
pub(crate) fn timed(points: &[Point]) -> Vec<(usize, [Time; 2])> {
    let mut all: Vec<(usize, [Time; 2])> = Vec::new();
    for (index, point) in points.iter().enumerate() {
        if let (Some(t), Some(leaves)) = (point.t, point.leaves())
            && all.last().is_none_or(|(_, [_, last])| t > *last)
        {
            all.push((index, [t, leaves]));
        }
    }
    all
}

/// Whether it stands still from the one point to the other: all up to there are at one place.
#[must_use]
pub fn rests(points: &[Point], from: usize, to: usize) -> bool {
    let same = |point: &Point| length(subtract(points[from].p, point.p)) < SAME;
    points[from + 1..=to].iter().all(same)
}

/// The points in a row that are at the same place as this one. They are one corner of the path.
#[must_use]
pub fn corner_of(points: &[Point], index: usize) -> Range<usize> {
    let same = |point: &&Point| length(subtract(points[index].p, point.p)) < SAME;
    let before = points[..index].iter().rev().take_while(same).count();
    let after = points[index..].iter().take_while(same).count();
    index - before..index + after
}

/// The parts of a path that are a curve of their own. One ends where something stood still
/// before it goes on. So whatever comes after that changes nothing before it.
pub(crate) fn parts(points: &[Point], timed: &[(usize, [Time; 2])]) -> Vec<Range<usize>> {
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

/// A part of a path, and when it has come how far on it.
pub(crate) fn stops(points: &[Point], timed: &[(usize, [Time; 2])], part: &Range<usize>) -> Stops {
    let path = Path::through(&points[part.clone()]);
    let stops = timed.iter().filter(|(index, _)| part.contains(index));
    let stops = stops.map(|(index, [at, leaves])| Stop {
        at: *at,
        leaves: *leaves,
        far: path.stops[index - part.start],
        arrive: points[*index].arrive.clone(),
        leave: points[*index].leave.clone(),
    });
    let stops = stops.collect();
    (path, stops)
}
type Stops = (Path, Vec<Stop>);

/// A path for whoever asks for more than one moment. It does not go through all points again for
/// that, however many there are, and only measures a part when somebody asks about it.
pub struct Track {
    timed: Vec<(usize, [Time; 2])>,
    parts: Vec<Part>,
    /// The first moment of a point. Without one it does not lead anywhere.
    pub first: Option<Time>,
}

struct Part {
    /// Which of the points it goes through.
    points: Range<usize>,
    /// From when on it counts. The first one always does.
    from: Option<Time>,
    made: OnceCell<Stops>,
}

impl Track {
    /// All parts of a path. Nothing of them is measured yet.
    #[must_use]
    pub fn of(points: &[Point]) -> Self {
        let timed = timed(points);
        let parts = parts(points, &timed).into_iter().map(|part| Part {
            from: points
                .get(part.start)
                .and_then(|point| point.t.filter(|_| part.start > 0)),
            made: OnceCell::new(),
            points: part,
        });
        Self {
            parts: parts.collect(),
            timed,
            first: points.iter().find_map(|point| point.t),
        }
    }

    /// The part of the path that counts at `time`, and how far it is on it and how fast. `calc`
    /// are the formulas of the project, and `points` the same as before. `None` when no point has a
    /// moment.
    pub fn walk(
        &self,
        points: &[Point],
        calc: &Calc,
        time: Time,
    ) -> Option<(Range<usize>, &Path, (f64, f64))> {
        self.first?;
        let begun = |part: &Part| part.from.is_none_or(|from| from <= time);
        // Each begins later than the one before.
        let after = self.parts.partition_point(begun);
        let part = self.parts.get(after.checked_sub(1)?)?;
        let made = || stops(points, &self.timed, &part.points);
        let (path, stops) = part.made.get_or_init(made);
        let far = progress(calc.way("progress"), stops, time);
        Some((part.points.clone(), path, far))
    }

    /// How fast it goes along the path at `time`, in meters per second.
    #[must_use]
    pub fn speed(&self, points: &[Point], calc: &Calc, time: Time) -> f64 {
        self.walk(points, calc, time)
            .map_or(0.0, |(_, _, (_, speed))| speed)
    }

    /// Which of the points it has come to at `time`, and how much of the curve to the next one it
    /// has behind it. `None` when no point has a moment.
    pub fn reached(&self, points: &[Point], calc: &Calc, time: Time) -> Option<f64> {
        let (part, path, (s, _)) = self.walk(points, calc, time)?;
        let come = path.stops.partition_point(|far| *far <= s).max(1) - 1;
        let is_there = come + 1 == path.stops.len();
        let more = if is_there { 0.0 } else { path.part(come, s) };
        Some((part.start + come) as f64 + more)
    }

    /// From when on something looks along it that is not told, and when it begins to lead
    /// somewhere: not while it only stands where it begins. `None` when it never does.
    fn begins(&self, points: &[Point], calc: &Calc) -> Option<[Time; 2]> {
        let first = self.first?;
        let from = self.parts.iter().map(|part| part.from.unwrap_or(first));
        let mut long = from.filter(|from| {
            let part = self.walk(points, calc, *from);
            part.is_some_and(|(_, path, _)| path.length() > 0.0)
        });
        let starts = long.next()?;
        // With 5, what only waits for its own time to begin already looks where it will go.
        let waits = starts == Time::default() && calc.way("facing") > 4;
        let waits = waits && starts == first;
        Some([if waits { During::NO_BEGINNING } else { starts }, starts])
    }

    /// The moment of its way at which something looks along it at `time`: later than that while
    /// it waits for the path to begin. `None` as long as it does not look along it.
    pub fn looked_at(
        &self,
        points: &[Point],
        calc: &Calc,
        early: Option<&Early>,
        time: Time,
    ) -> Option<Time> {
        let on_its_way = |(_, path, _): (_, &Path, _)| path.length() > 0.0;
        if self.first? <= time && self.walk(points, calc, time).is_some_and(on_its_way) {
            return Some(time);
        }
        let [usual, starts] = self.begins(points, calc)?;
        (time >= looks(early, usual, starts)).then(|| time.max(starts))
    }
}

/// From when on something looks along a path that begins to lead somewhere at `starts`.
fn looks(early: Option<&Early>, usual: Time, starts: Time) -> Time {
    match early {
        Some(Early::At(t)) => (*t).min(starts),
        Some(Early::Word(word)) if word == Early::ALWAYS => During::NO_BEGINNING,
        Some(Early::Word(word)) if word == Early::START => starts,
        _ => usual,
    }
}

/// From when on of its own time something looks along a path, the same if nobody had said it, and
/// when the path begins to lead somewhere. The beginning of all time is `During::NO_BEGINNING`.
/// `None` when it never leads anywhere.
#[must_use]
pub fn looks_from(calc: &Calc, path: &kino_document::Path) -> Option<[Time; 3]> {
    let [usual, starts] = Track::of(&path.points).begins(&path.points, calc)?;
    Some([looks(path.early.as_ref(), usual, starts), usual, starts])
}

/// When it comes to a point that only bends the path. `None` when it never does.
#[must_use]
pub fn passes_at(calc: &Calc, points: &[Point], index: usize) -> Option<Time> {
    let timed = timed(points);
    let next = timed.iter().position(|(at, _)| *at > index)?;
    let (_, [_, from]) = timed[next.checked_sub(1)?];
    let mut parts = parts(points, &timed).into_iter();
    let part = parts.find(|part| part.contains(&index))?;
    let (path, stops) = stops(points, &timed, &part);
    let far = path.stops[index - part.start];
    let between = [from, timed[next].1[0]];
    Some(reaches(calc.way("progress"), &stops, far, between).0)
}

/// Where the handles are that count, on the way in and out: how far from each point. All points
/// of a corner have the same.
#[must_use]
pub fn handles_of(points: &[Point]) -> Vec<[[f64; 3]; 2]> {
    let mut all = vec![[[0.0; 3]; 2]; points.len()];
    for part in parts(points, &timed(points)) {
        let corners = Corners::of(&points[part.clone()]);
        for (at, corner) in part.zip(&corners.which) {
            all[at] = corners.handles[*corner].map(|(handle, _)| handle);
        }
    }
    // Where one part ends and the next one begins, each of them knows only its own side.
    let corners = (0..points.len()).map(|at| corner_of(points, at));
    let handles = corners.map(|corner| [all[corner.start][0], all[corner.end - 1][1]]);
    handles.collect()
}

/// The curve from each point to the next. Between two at the same place it has no length.
#[must_use]
pub fn curves_of(points: &[Point], handles: &[[[f64; 3]; 2]]) -> Vec<Bezier> {
    let curve = |at: usize| {
        let [start, end] = [points[at].p, points[at + 1].p];
        if rests(points, at, at + 1) {
            return [start, start, end, end];
        }
        let [out, into] = [handles[at][1], handles[at + 1][0]];
        [start, add(start, out), add(end, into), end]
    };
    (1..points.len()).map(|next| curve(next - 1)).collect()
}

/// Which place in the list belongs to a new point at `time`: between those that are earlier and
/// later, and behind what bends the path before it has come that far. Also where on the curve
/// between those two that is, from 0 to 1.
#[must_use]
pub fn place_in_path(calc: &Calc, points: &[Point], time: Time) -> (usize, f64) {
    let later = |point: &Point| point.t.is_some_and(|t| t > time);
    let Some(next) = points.iter().position(later) else {
        return (points.len(), 1.0);
    };
    let before = points[..next].iter().rposition(|point| point.t.is_some());
    let track = Track::of(points);
    let (Some(before), Some((part, path, (s, _)))) = (before, track.walk(points, calc, time))
    else {
        return (next, 1.0);
    };
    let ahead = |index: &usize| {
        let far = index
            .checked_sub(part.start)
            .and_then(|at| path.stops.get(at));
        far.is_none_or(|far| *far > s)
    };
    let index = (before + 1..next).find(ahead).unwrap_or(next);
    (index, path.part(index - 1 - part.start, s))
}

/// Where on this path something is at `time`. `None` when no point has a moment.
#[must_use]
pub fn place_at(calc: &Calc, points: &[Point], time: Time) -> Option<[f64; 3]> {
    let track = Track::of(points);
    track
        .walk(points, calc, time)
        .map(|(_, path, (s, _))| path.place(s))
}

/// A path as somebody sees it.
#[derive(Clone, Default)]
pub struct Way {
    /// In their order.
    pub points: Vec<Point>,
    /// See [`handles_of`].
    pub handles: Vec<[[f64; 3]; 2]>,
    /// See [`curves_of`].
    pub curves: Vec<Bezier>,
}

/// In so many pieces every curve of a way is drawn.
pub const PIECES: usize = 16;

impl Way {
    /// A line of short pieces from the first point to the last.
    #[must_use]
    pub fn line(&self) -> Vec<[f64; 3]> {
        let place = |curve, piece: usize| on_curve(curve, piece as f64 / PIECES as f64);
        let pieces = |curve| (1..=PIECES).map(move |piece| place(curve, piece));
        let first = self.points.first().map(|point| point.p);
        let rest = self.curves.iter().flat_map(pieces);
        first.into_iter().chain(rest).collect()
    }
}

/// The path of a placement in one of its layers, or else in the uppermost that was made by hand.
/// It is empty when there is none. Of a layer that adds it is how far away that goes, and
/// [`Kept::trace`](crate::Kept::trace) knows where that is seen.
#[must_use]
pub fn way_of(project: &Project, id: PlacementId, into: Option<LayerId>) -> Way {
    let motion = project.placements.get(&id);
    let motion = motion.and_then(|(scene, _)| project.motions.get(&(*scene, id)));
    let layer = motion.and_then(|motion| layer_of(motion, into));
    let points = layer.map_or(&[][..], points_of);
    let handles = handles_of(points);
    Way {
        points: points.to_vec(),
        curves: curves_of(points, &handles),
        handles,
    }
}

/// This layer of the take that counts, or the uppermost that was made by hand when it is not
/// there.
#[must_use]
pub fn layer_of(motion: &Motion, into: Option<LayerId>) -> Option<&Layer> {
    let mut all = motion.layers().iter();
    let found = into.and_then(|id| all.find(|layer| layer.id == id));
    found.or_else(|| by_hand(motion).map(|(layer, _)| layer))
}
