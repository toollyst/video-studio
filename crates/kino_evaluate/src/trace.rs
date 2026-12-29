//! The way through a path of whatever is seen there. Something can stand on its feet or turn
//! around one of its corners, and then its middle goes beside the points.

use std::rc::Rc;

use kino_document::{LayerId, PlacementId, Project, ShotId};
use kino_math::{Time, add, subtract};

use crate::facing::apply;
use crate::frame::{Frame, undone};
use crate::kept::Kept;
use crate::order::Order;
use crate::shape::Shape;
use crate::stack::{Now, adds, laid_at};
use crate::still::Part;
use crate::way::{PIECES, Track, Way, layer_of, timed, way_of};

/// How often it is looked at between two points with a moment, and at the most on a whole path.
const OFTEN: usize = 24;
const MOST: usize = 512;

/// A path and how far the middle of what goes along it is from it.
#[derive(Clone, Default)]
pub struct Trace {
    /// Where the points are, whatever goes through them.
    pub way: Way,
    /// The line that the middle goes along.
    pub line: Vec<[f64; 3]>,
    /// How far each place of that is from the path. Empty when its middle is always on it. The
    /// path of a layer that adds is only how much further something goes, and this is from where.
    away: Vec<[f64; 3]>,
}

impl Trace {
    /// How far the middle is from the path at this place of the line, which can be between two.
    #[must_use]
    pub fn away(&self, at: f64) -> [f64; 3] {
        let Some(last) = self.away.len().checked_sub(1) else {
            return [0.0; 3];
        };
        let first = (at as usize).min(last);
        let [a, b] = [first, (first + 1).min(last)].map(|at| self.away[at]);
        between(a, b, at - first as f64)
    }

    /// Where the middle is when it goes through this point.
    #[must_use]
    pub fn point(&self, index: usize) -> [f64; 3] {
        add(self.way.points[index].p, self.away((index * PIECES) as f64))
    }

    /// The same as it is in the world, when it is in something that stands there.
    #[must_use]
    pub fn within(&self, frame: &Frame) -> Self {
        let axes = frame.axes();
        let mut all = self.clone();
        let Self { way, line, away } = &mut all;
        for point in &mut way.points {
            point.p = frame.place(point.p);
        }
        for handle in way.handles.as_flattened_mut() {
            *handle = apply(&axes, *handle);
        }
        for p in way.curves.as_flattened_mut().iter_mut().chain(line) {
            *p = frame.place(*p);
        }
        for away in away {
            *away = apply(&axes, *away);
        }
        all
    }
}

fn between(a: [f64; 3], b: [f64; 3], part: f64) -> [f64; 3] {
    add(a, subtract(b, a).map(|x| x * part))
}

impl Kept {
    /// The path of a placement in one of its layers, as for [`way_of`], and where its middle goes.
    pub fn trace(
        &mut self,
        project: &Project,
        id: PlacementId,
        into: Option<LayerId>,
    ) -> Rc<Trace> {
        self.catch_up(project);
        let at = match self.traces.binary_search_by_key(&(id, into), |is| is.0) {
            Ok(at) => return Rc::clone(&self.traces[at].1),
            Err(at) => at,
        };
        let way = way_of(project, id, into);
        let away = self.away(project, (id, into), &way);
        let mut line = way.line();
        for (p, away) in line.iter_mut().zip(&away) {
            *p = add(*p, *away);
        }
        let trace = Rc::new(Trace { way, line, away });
        self.traces.insert(at, ((id, into), Rc::clone(&trace)));
        trace
    }

    /// The same as it is in the world at `time` when this shot shows it. `None` when nobody can
    /// say that.
    pub fn trace_in_shot(
        &mut self,
        project: &Project,
        shot: Option<ShotId>,
        (id, into): (PlacementId, Option<LayerId>),
        time: Time,
    ) -> Option<Rc<Trace>> {
        let trace = self.trace(project, id, into);
        let Some(parent) = &project.placements.get(&id)?.1.parent else {
            return Some(trace);
        };
        let (kept, seen) = self.in_shot(project, shot);
        let frame = kept.frame_at(seen, parent.placement, time).ok()?;
        Some(Rc::new(trace.within(&frame)))
    }

    fn away(
        &mut self,
        project: &Project,
        (id, into): (PlacementId, Option<LayerId>),
        way: &Way,
    ) -> Vec<[f64; 3]> {
        let points = &way.points;
        let Some((scene, placement)) = project.placements.get(&id) else {
            return Vec::new();
        };
        let motion = project.motions.get(&(*scene, id));
        let layer = motion.and_then(|motion| layer_of(motion, into));
        let moves = motion.filter(|_| layer.is_some_and(adds));
        let is_beside = project.entities.get(&placement.entity).is_some_and(|it| {
            let shape = Shape::of(&it.body, Time::default()).and_then(Result::ok);
            shape.is_some_and(|shape| shape.on_floor || it.pivot != [0.0; 3])
        });
        if points.is_empty() || !is_beside && moves.is_none() {
            return Vec::new();
        }
        let order = Order::up_to(project, *scene, id);
        let part = Part::all(&order);
        let (timed, track) = (timed(points), Track::of(points));
        let calc = &project.settings.calc;
        // Where all layers together have it, from what this one adds.
        let below = |own: Time| {
            let Some(motion) = moves else {
                return Some([0.0; 3]);
            };
            let still = placement.at.p.fixed().copied();
            let now = Now::by(&placement.clock, own);
            let seen = laid_at(project, id, motion, still, now).or(still)?;
            let adds = track.walk(points, calc, own);
            let adds = adds.map_or(points[0].p, |(_, path, (s, _))| path.place(s));
            Some(subtract(seen, adds))
        };
        let mut beside = |own: Time| {
            if !is_beside {
                return Some([0.0; 3]);
            }
            let time = placement.clock.seen_at(own).unwrap_or(own);
            let is = self.stands_in(project, (*scene, id), (&order, &part), time);
            let is = is.ok()?.whereabouts;
            let way = subtract(is.middle, is.p);
            is.within.map_or(Some(way), |within| {
                undone(&within.axes()).map(|to| apply(&to, way))
            })
        };
        let mut away = |own: Time| Some(add(below(own)?, beside(own)?));
        let often = (MOST / timed.len().max(1)).clamp(1, OFTEN);
        let mut all = Vec::new();
        let mut look = |time| {
            let at = track.reached(points, calc, time);
            all.extend(at.zip(away(time)));
        };
        look(timed.first().map_or(Time::default(), |(_, [at, _])| *at));
        for two in timed.windows(2) {
            let [from, to] = [two[0].1[1], two[1].1[0]].map(Time::flicks);
            let long = to.saturating_sub(from) as f64;
            for n in 0..=often {
                let part = long * n as f64 / often as f64;
                look(Time::from_flicks(from.saturating_add(part as i64)));
            }
        }
        let Some((_, last)) = all.last().copied() else {
            // Without a moment it stays where it is, and goes nowhere along the path.
            let still = away(Time::default());
            return still.map_or(Vec::new(), |still| {
                vec![still; (points.len() - 1) * PIECES + 1]
            });
        };
        let line = (0..=(points.len() - 1) * PIECES).map(|n| n as f64 / PIECES as f64);
        let place = |at: f64| {
            let next = all.partition_point(|(there, _)| *there < at);
            match (next.checked_sub(1).map(|before| all[before]), all.get(next)) {
                (Some((from, a)), Some((to, b))) => between(a, *b, (at - from) / (to - from)),
                (None, Some((_, first))) => *first,
                (_, None) => last,
            }
        };
        line.map(place).collect()
    }
}
