//! The shape of a path. When it is where stays as it is.

use std::ops::Range;

use kino_document::{Calc, LayerId, Place, PlacementId, Point, PointId, Step, range};
use kino_evaluate::{corner_of, curves_of, handles_of, passes_at, rests};
use kino_math::{Time, add, split, subtract};

use super::motion::{BRIEF, New, Spot};
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::work::{Done, Work, there, tidy};

define! {
    /// Moves points of a path. Each keeps its moment and its handles.
    Command "motion.movePoints" => move_points, Edit, Quick,
        ["지점 옮기기", "Move points of a path"] when ["placement", "moves"],
    MovePoints {
        /// What moves along the path.
        placement: PlacementId,
        /// The points.
        points: Vec<PointId>,
        /// How far they go, in meters.
        by: [f64; 3],
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Says how a path goes through a point. Points at one place are one corner and get the same.
    Command "motion.setPointShape" => set_shape, Edit, Quick,
        ["지점의 모양", "Shape a point of a path"] when ["placement", "moves"],
    SetPointShape {
        /// What moves along the path.
        placement: PlacementId,
        /// The point.
        point: PointId,
        /// Smoothly, straight in and out, or as two handles say.
        shape: String where ["auto", "corner", "free"],
        /// How far from the point the handle on the way in is, in meters. Only when it is free.
        /// Without it the way stays as it is there.
        r#in as "in": Option<[f64; 3]>,
        /// The same on the way out.
        out: Option<[f64; 3]>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Puts a point between two others that only bends the path. The path stays as it is, or the
    /// new point goes somewhere at once.
    Command "motion.insertPoint" => insert_point, Edit, Quick,
        ["휘는 자리 넣기", "Bend a path here"] when ["placement", "moves"],
    InsertPoint {
        /// What moves along the path.
        placement: PlacementId,
        /// The point right before the new one.
        after: PointId,
        /// Where on the curve from that to the next point: more than 0 and less than 1.
        u: f64 => ["0.5"],
        /// How far the new point goes from there, in meters.
        by: Option<[f64; 3]>,
        /// The new point.
        point: PointId = new,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }

    /// Takes points out of a path. When the first or the last one goes, the one that is at that end
    /// now gets the moment at which it was passed.
    Command "motion.deletePoints" => delete_points, Delete, Quick,
        ["지점 지우기", "Delete points of a path"] when ["placement", "moves"],
    DeletePoints {
        /// What moves along the path.
        placement: PlacementId,
        /// The points.
        points: Vec<PointId>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }
}

/// The points of a path while a command changes them.
pub struct Line {
    pub at: Place,
    pub spot: Spot,
    pub points: Vec<Point>,
}

impl Line {
    pub fn of(work: &Work, id: PlacementId, into: Option<LayerId>) -> Done<Self> {
        let scene = work.placement(id)?.0;
        let motion = work.project.motions.get(&(scene, id));
        let spot = Spot::into(motion, into)?;
        let found = motion.zip(spot).and_then(|(motion, spot)| {
            let points = spot.there(motion).to_vec();
            (!points.is_empty()).then_some((spot, points))
        });
        let (spot, points) = there(found, "path of", id)?;
        let at = Place::Motion(scene, id);
        Ok(Self { at, spot, points })
    }

    pub fn find(&self, id: PointId) -> Done<usize> {
        let index = self.points.iter().position(|point| point.id == id);
        there(index, "point", id)
    }

    fn find_all(&self, ids: &[PointId]) -> Done<Vec<usize>> {
        ids.iter().map(|id| self.find(*id)).collect()
    }

    /// Gives these points handles made by hand.
    fn free(&mut self, which: Range<usize>, [into, out]: [[f64; 3]; 2]) {
        for point in &mut self.points[which] {
            point.shape = "free".into();
            (point.r#in, point.out) = (Some(tidy(into)), Some(tidy(out)));
        }
    }

    /// Writes them, or only that one, which is less to do as long as a hand moves it.
    pub fn done(self, work: &mut Work, one: Option<usize>) -> Done {
        self.points.iter().map(range::far).try_for_each(within)?;
        let mut path = self.spot.points().to_vec();
        let Some(one) = one else {
            return work.set(self.at, &path, &self.points);
        };
        path.push(Step::At(one));
        work.set(self.at, &path, &self.points[one])
    }
}

fn move_points(work: &mut Work, args: MovePoints) -> Done {
    let mut line = Line::of(work, args.placement, args.into)?;
    let all = kino_math::set(line.find_all(&args.points)?);
    for index in &all {
        let p = &mut line.points[*index].p;
        *p = tidy(add(*p, args.by));
    }
    line.done(work, all.first().copied().filter(|_| all.len() == 1))
}

fn set_shape(work: &mut Work, args: SetPointShape) -> Done {
    let mut line = Line::of(work, args.placement, args.into)?;
    let index = line.find(args.point)?;
    let corner = corner_of(&line.points, index);
    match args.shape.as_str() {
        "free" => {
            let [into, out] = handles_of(&line.points)[index];
            let handles = [args.r#in.unwrap_or(into), args.out.unwrap_or(out)];
            line.free(corner, handles);
        }
        "auto" | "corner" if args.r#in.or(args.out).is_some() => {
            let why = "only a point that is \"free\" has \"in\" and \"out\"";
            return Err(Refusal::bad(why));
        }
        "auto" | "corner" => {
            for point in &mut line.points[corner] {
                point.shape.clone_from(&args.shape);
                (point.r#in, point.out) = (None, None);
            }
        }
        _ => {
            let why = format!("there is no shape \"{}\"", args.shape);
            return Err(Refusal::bad(why).fix("the shapes are auto, corner and free"));
        }
    }
    line.done(work, None)
}

fn insert_point(work: &mut Work, args: InsertPoint) -> Done {
    let mut line = Line::of(work, args.placement, args.into)?;
    let after = line.find(args.after)?;
    let scene = work.placement(args.placement)?.0;
    let motion = work.project.motions.get(&(scene, args.placement));
    let id = New::of(motion).id("point", Some(args.point))?;
    if !(args.u > 0.0 && args.u < 1.0) {
        return Err(Refusal::bad("\"u\" is between 0 and 1"));
    }
    let next = after + 1;
    if next == line.points.len() {
        return Err(Refusal::bad("there is no point after the last one"));
    }
    let handles = handles_of(&line.points);
    let curve = curves_of(&line.points, &handles)[after];
    let [[a, ab, abc, middle], [_, bcd, cd, d]] = split(curve, args.u);
    // Several points at one place are one corner, and all of it keeps its shape.
    let before = corner_of(&line.points, after).start..next;
    let behind = next..corner_of(&line.points, next).end;
    line.free(before, [handles[after][0], subtract(ab, a)]);
    line.free(behind, [subtract(cd, d), handles[next][1]]);
    let p = match args.by {
        Some(by) => tidy(add(middle, by)),
        // Rounded it would not be at the same place, and nothing would stand still there.
        None if rests(&line.points, after, next) => a,
        None => tidy(middle),
    };
    let new = Point {
        id,
        p,
        ..Point::default()
    };
    line.points.insert(next, new);
    line.free(
        next..next + 1,
        [subtract(abc, middle), subtract(bcd, middle)],
    );
    line.done(work, None)
}

fn delete_points(work: &mut Work, args: DeletePoints) -> Done {
    let mut line = Line::of(work, args.placement, args.into)?;
    let gone = kino_math::set(line.find_all(&args.points)?);
    let calc = &work.project.settings.calc;
    let mut left = (0..line.points.len()).filter(|index| !gone.contains(index));
    let (first, last) = (left.next(), left.next_back());
    // The path ends where it comes to in the end.
    let ends = last.filter(|last| line.points[*last].t.is_none());
    let ends = ends.and_then(|last| Some((last, passes_at(calc, &line.points, last)?)));
    if let Some(first) = first.filter(|first| line.points[*first].t.is_none()) {
        line.points[first].t = moment_of(calc, &line.points, first);
    }
    if let Some((last, passed)) = ends {
        let before = (0..last).rev().filter(|index| !gone.contains(index));
        let left = before
            .filter_map(|index| line.points[index].leaves())
            .next();
        line.points[last].t = Some(passed).max(left.map(soon));
    }
    // Nobody sees the handle that points away from an end. What was made for a point that is
    // gone would count again for the next one that is added there.
    let count = line.points.len();
    if let Some(first) = first.filter(|first| *first > 0) {
        line.points[first].r#in = None;
    }
    if let Some(last) = last.or(first).filter(|last| last + 1 < count) {
        line.points[last].out = None;
    }
    let mut index = 0..;
    line.points
        .retain(|_| index.next().is_none_or(|index| !gone.contains(&index)));
    line.done(work, None)
}

/// The first moment that is another one for everybody.
pub fn soon(t: Time) -> Time {
    Time::from_flicks(t.flicks().saturating_add(BRIEF + 1))
}

/// When a point was passed that becomes the first one: not before the path began and still
/// before the next moment. `None` when the path had not begun by then.
fn moment_of(calc: &Calc, points: &[Point], index: usize) -> Option<Time> {
    let begun = points[..index].iter().find_map(Point::leaves)?;
    let next = points[index..].iter().filter_map(|point| point.t);
    let next = next.filter(|t| *t > begun).min();
    let last = next.map_or(i64::MAX, |t| t.flicks().saturating_sub(BRIEF + 1));
    let passed = passes_at(calc, points, index).unwrap_or(begun).flicks();
    Some(Time::from_flicks(passed.min(last).max(begun.flicks())))
}
