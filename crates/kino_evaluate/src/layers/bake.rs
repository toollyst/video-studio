//! What layers say together, written down again as one: moments, and what is between them.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use kino_document::{
    Axes, Calc, Entity, Field, Handle, Json, Key, Keyed, Layer, LayerId, Motion, Own, Pace,
    Placement, PlacementId, Point, PointId, Project, SceneId, TurnAxes,
};
use kino_math::{AxisOrder, FLICKS_PER_SECOND, Quat, Time, length, subtract, unit};

use crate::differs::between;
use crate::kept::Kept;
use crate::layers::drawn::as_drawn;
use crate::layers::fit::{CLOSE, LOOK, Piece, Span, Walk, between_ends, keys_of, split};
use crate::layers::keys::{NITS, Numbers, away, numbers, written};
use crate::layers::place::{Elsewhere, axes_elsewhere, one_of};
use crate::layers::same::{FAR, TURN};
use crate::layers::stack::{Angles, Laid, Now, places, stack, value};
use crate::layers::written_at;
use crate::order::Order;
use crate::still::Part;
use crate::way::{Track, points_of};

/// The numbers of a value: those that it does not have are 0. A place has three.
pub type Four = Numbers;

/// How something is turned, when anything says it.
type Turned = Option<(Quat, Angles)>;

/// What the layers of one thing say at the moments of its own time, whatever is only looked at.
pub struct Sight<'a> {
    project: &'a Project,
    of: (SceneId, PlacementId),
    is: (&'a Placement, &'a Entity),
    motion: &'a Motion,
    /// What it needs, and all of that.
    order: (Order, Part),
    kept: RefCell<Kept>,
    /// How it is turned, for the same moment is asked for again and again.
    turns: RefCell<BTreeMap<(usize, i64), Turned>>,
}

/// Some layers by their numbers. `alone` is whether they lie on nothing, and else on all that is
/// below them, when they begin at 0.
#[derive(Clone, Copy, Debug)]
#[allow(missing_docs)]
pub struct Which {
    pub from: usize,
    pub to: usize,
    pub alone: bool,
}

impl Which {
    pub(crate) const ALL: Self = Self {
        from: 0,
        to: usize::MAX,
        alone: false,
    };
}

/// What a layer can say that is numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum About<'a> {
    /// Where it is.
    Place,
    /// A field that has keys.
    Field(&'a str, Keyed),
}

impl<'a> Sight<'a> {
    /// `None` when nothing moves it.
    #[must_use]
    pub fn of(project: &'a Project, id: PlacementId) -> Option<Self> {
        let (scene, placement) = project.placements.get(&id)?;
        let order = Order::up_to(project, *scene, id);
        let part = Part::all(&order);
        Some(Self {
            project,
            order: (order, part),
            of: (*scene, id),
            is: (placement, project.entities.get(&placement.entity)?),
            motion: project.motions.get(&(*scene, id))?,
            kept: RefCell::default(),
            turns: RefCell::default(),
        })
    }

    fn stack(&self, which: Which, t: i64) -> Vec<Laid<'a>> {
        let time = Time::from_flicks(t);
        let mut all = stack(self.motion, time, false, &mut Vec::new());
        all.retain(|laid| (which.from..which.to).contains(&laid.at));
        all
    }

    /// What these layers make of it. `instead` is what one of them says instead of its keys.
    /// `None` when that is no number.
    #[must_use]
    pub fn says(
        &self,
        which: Which,
        about: About,
        t: i64,
        instead: Option<(usize, Four)>,
    ) -> Option<Four> {
        let (time, stack) = (Time::from_flicks(t), self.stack(which, t));
        let (field, keyed) = match about {
            About::Field(field, keyed) => (field, keyed),
            About::Place => {
                let stands = self.is.0.at.p.fixed().copied();
                let below = if which.alone { Some([0.0; 3]) } else { stands };
                let below = || below.ok_or_else(String::new);
                let instead = instead.map(|(at, [x, y, z, _])| (at, [x, y, z]));
                let kept = &mut self.kept.borrow_mut();
                let now = Now::by(&self.is.0.clock, time);
                let lies = places(kept, self.project, self.of, &stack, now, &below, instead);
                let [x, y, z] = lies.ok()?.p.map_or_else(below, Ok).ok()?;
                return Some([x, y, z, 0.0]);
            }
        };
        let own = Own::of(self.is.0, self.is.1);
        let below = || match which.alone {
            true => Some(written(
                keyed,
                [f64::from(u8::from(field == "at.s")); 4],
                true,
            )),
            false => written_at(&own, field, keyed, time),
        };
        let instead = instead.map(|(at, x)| (at, written(keyed, x, true)));
        let instead = instead.as_ref().map(|(at, x)| (*at, x));
        let what = (field, keyed);
        let is = value(self.project, self.of, &stack, what, time, &below, instead);
        let is = is.or_else(below)?;
        match keyed {
            Keyed::Switch => Some([f64::from(u8::from(is.to::<bool>().ok()?)), 0.0, 0.0, 0.0]),
            _ => numbers(keyed, &is),
        }
    }

    /// How the lowest `count` layers turn it within what it goes along with, before a camera moves
    /// its head, and its angles when it is turned just as somebody wrote them down.
    #[must_use]
    pub fn turn(&self, count: usize, t: i64) -> Turned {
        if let Some(known) = self.turns.borrow().get(&(count, t)) {
            return *known;
        }
        let own = Time::from_flicks(t);
        let time = self.is.0.clock.seen_at(own).unwrap_or_default();
        let kept = &mut self.kept.borrow_mut();
        let order = (&self.order.0, &self.order.1);
        let is = kept.turned_by(self.project, self.of, order, [time, own], count);
        let is = is.ok();
        self.turns.borrow_mut().insert((count, t), is);
        is
    }

    /// How much of a layer counts at a moment.
    #[must_use]
    pub fn weight(&self, at: usize, t: i64) -> f64 {
        let all = self.stack(
            Which {
                from: at,
                to: at + 1,
                alone: true,
            },
            t,
        );
        all.first().map_or(0.0, |laid| laid.w)
    }
}

/// Where new keys can begin, when somebody will look at them, and how close they have to come.
pub struct Fit<'a> {
    /// In turn, at least one.
    pub starts: Vec<i64>,
    /// In turn.
    pub seen: &'a [i64],
    /// The first and the last moment at which there can be one.
    pub can: [i64; 2],
    /// 1 as a rule, and less is closer than usual.
    pub tight: f64,
    /// How far away the furthest thing is that goes along with it, see [`crate::reach`].
    pub reach: [f64; 2],
    /// The moments of which a key somewhere else has the value.
    pub instead: RefCell<BTreeMap<i64, i64>>,
    /// How often it can still be looked at. When nothing is left, what was made is not to be used.
    pub left: &'a Cell<usize>,
    /// The largest number that what is written comes from.
    pub large: &'a Cell<f64>,
}

/// Something that is not found within so long can be a jump.
const SHORT: i64 = FLICKS_PER_SECOND / 30;

/// The first moment after a jump between two others. `far` is how much changes between two
/// moments. What goes on without a jump changes less in less time.
fn jump(far: &dyn Fn(i64, i64) -> f64, [mut a, mut b]: [i64; 2]) -> Option<i64> {
    let whole = far(a, b);
    while b - a > 1 {
        let m = a + (b - a) / 2;
        let (one, two) = (far(a, m), far(m, b));
        if one.max(two) < (whole / 4.0).max(1.0) {
            return None;
        }
        (a, b) = if one > two { (a, m) } else { (m, b) };
    }
    Some(b)
}

impl Fit<'_> {
    /// The last moment before `t` at which it is looked at, when that is less than `near` ago.
    fn before(&self, t: i64, near: i64) -> Option<i64> {
        let at = self.seen.partition_point(|seen| *seen < t).checked_sub(1)?;
        Some(self.seen[at]).filter(|is| t - is < near)
    }

    /// The same from `t` on.
    fn after(&self, t: i64, near: i64) -> Option<i64> {
        let at = self.seen.partition_point(|seen| *seen < t);
        self.seen.get(at).copied().filter(|is| is - t < near)
    }

    /// The moments between which it waits, when something jumps at `t` between two others: from
    /// when it is seen for the last time until it is seen again, with room for a key at both.
    fn waits(&self, [a, b]: [i64; 2], t: i64) -> [i64; 2] {
        let last = self.before(t, 2 * CLOSE).unwrap_or(t - CLOSE);
        let last = if last - a < CLOSE { a } else { last };
        let mut to = t.max(last + CLOSE);
        to = match self.after(t, 2 * CLOSE) {
            // Somebody sees already there what comes after it.
            Some(first) if first < to => first.max(a + CLOSE),
            _ => self.after(to, CLOSE).unwrap_or(to),
        };
        if b - to < CLOSE {
            to = b;
        }
        let from = last.min(to - CLOSE);
        if from - a < CLOSE {
            return [a, to];
        }
        if from < last {
            // What is seen between them is what it was then.
            self.instead.borrow_mut().insert(from, last);
        }
        [from, to]
    }

    /// The moment of which a key at `t` has the value.
    fn of(&self, t: i64) -> i64 {
        self.instead.borrow().get(&t).copied().unwrap_or(t)
    }

    /// The first and the last moment at which a key can be, so that there can be one at each at
    /// which it is looked at. Nothing changes before or after.
    fn ends(&self) -> [i64; 2] {
        let [first, last] = [self.starts[0], self.starts[self.starts.len() - 1]];
        let begins = self.after(first, CLOSE).filter(|seen| *seen > first);
        let begins = begins.map(|seen| (seen - CLOSE).max(self.can[0]));
        let ends = self
            .before(last, CLOSE)
            .map(|seen| (seen + CLOSE).min(self.can[1]));
        let first = begins.unwrap_or(first);
        [first, ends.unwrap_or(last).max(first)]
    }

    /// The parts that begin where something is written, and whether it only waits in them.
    fn parts(&self, far: &dyn Fn(i64, i64) -> f64) -> Vec<Span> {
        let ([mut a, last], mut all) = (self.ends(), Vec::new());
        for t in self.starts[1..].iter().copied() {
            if far(t - 1, t) > 0.02 && last - a >= CLOSE {
                let [from, to] = self.waits([a, last], t);
                all.extend([([a, from], false), ([from, to], true)]);
                a = to;
                continue;
            }
            // Where somebody looks it is just so.
            let t = match (self.before(t, CLOSE), self.after(t, CLOSE)) {
                (Some(t), None) | (None, Some(t)) => t,
                _ => t,
            };
            if t - a >= CLOSE && last - t >= CLOSE {
                all.push(([a, t], false));
                a = t;
            }
        }
        if last - a >= CLOSE {
            all.push(([a, last], false));
        }
        all.retain(|([a, b], _)| a < b);
        all
    }

    /// The moments between two others at which it is looked at.
    fn between(&self, [a, b]: [i64; 2]) -> impl Iterator<Item = i64> {
        let first = self.seen.partition_point(|seen| *seen <= a);
        let seen = self.seen[first..].iter().take_while(move |t| **t < b);
        // At least some, but nobody sees what is that short.
        let some = if b - a < LOOK { 0..0 } else { 1..8 };
        let all = seen.copied().chain(some.map(move |n| a + (b - a) * n / 8));
        all.take_while(|_| self.can_look(1))
    }

    /// Whether it can still be looked at so often. What needs a key at nearly every moment, with
    /// all of them looked at again for each, would take for ever.
    fn can_look(&self, often: usize) -> bool {
        self.left.set(self.left.get().saturating_sub(often));
        self.left.get() > 0
    }

    /// The moment from which another piece goes on. None when no number would be close enough,
    /// however many pieces there are, because `is` or what it comes from is that large.
    fn goes_on(&self, t: i64, is: f64, limit: f64) -> Option<i64> {
        if is.abs().max(self.large.get()) * f64::EPSILON * 8.0 > limit {
            self.left.set(0);
        }
        (self.left.get() > 0).then_some(t)
    }

    /// The same for every small step between two moments.
    fn can_walk(&self, [a, b]: [i64; 2]) -> bool {
        self.can_look(((b - a) / LOOK) as usize)
    }

    /// The moment nearest to `t` at which another piece can begin between two others: one that is
    /// seen, and not too close to either.
    fn begins(&self, [a, b]: [i64; 2], t: i64) -> Option<i64> {
        let first = self.seen.partition_point(|seen| *seen < a + CLOSE);
        let all = self.seen[first..].iter().copied();
        let all = all.take_while(|t| b - t >= CLOSE);
        all.min_by_key(|one| (one - t).abs())
    }

    /// From one key to the next. `far` is how much changes between two moments, where 1 is as much
    /// as can be off, and `worst` where one that does not wait is the furthest off if it is too far.
    fn spans(
        &self,
        far: &dyn Fn(i64, i64) -> f64,
        worst: &mut dyn FnMut([i64; 2]) -> Option<i64>,
    ) -> Vec<Span> {
        split(self.parts(far), &mut |(ends @ [a, b], waits)| {
            let worst = if waits { None } else { worst(ends) }?;
            let jump = (b - a < SHORT).then(|| jump(far, ends)).flatten();
            let mut parts = match jump {
                Some(t) => {
                    let [from, to] = self.waits(ends, t);
                    vec![([a, from], false), ([from, to], true), ([to, b], false)]
                }
                None => {
                    let t = self.begins(ends, worst)?;
                    vec![([a, t], false), ([t, b], false)]
                }
            };
            parts.retain(|([a, b], _)| a < b);
            Some(parts)
        })
    }
}

/// How fast something changes at `t`, looking towards `other`, for every flick.
pub(crate) fn slope<const N: usize>(at: &dyn Fn(i64) -> [f64; N], t: i64, other: i64) -> [f64; N] {
    let little = ((other - t) / 1000).abs().max(16) * (other - t).signum();
    let [a, b, c] = [0, 1, 2].map(|n| at(t + n * little));
    std::array::from_fn(|i| (4.0 * b[i] - 3.0 * a[i] - c[i]) / (2 * little) as f64)
}

/// How much the numbers of a value change over some moments, and how far off each can be: a
/// 10,000th of that, or a 1024th of a color, but never closer than numbers of that size go.
#[must_use]
pub fn limits(keyed: Keyed, all: &mut dyn Iterator<Item = Four>) -> (f64, Four) {
    let (mut least, mut most) = ([f64::INFINITY; 4], [f64::NEG_INFINITY; 4]);
    for v in all {
        for i in 0..4 {
            (least[i], most[i]) = (least[i].min(v[i]), most[i].max(v[i]));
        }
    }
    let one = [0, 1, 2, 3].map(|i| (most[i] - least[i]).max(0.0));
    let largest = [0, 1, 2, 3].map(|i| least[i].abs().max(most[i].abs()));
    let least = |i: usize| 1e-6 * largest[i].max(1.0);
    if keyed == Keyed::Color {
        let light = 1.0 / 1024.0;
        return (1.0, [light, light, light, (one[3] / 1e4).max(least(3))]);
    }
    let width = one.into_iter().fold(0.0, f64::max);
    (width, [0, 1, 2, 3].map(|i| (width / 1e4).max(least(i))))
}

/// The keys of a value that is `at` so much, in a layer that adds or covers.
#[must_use]
pub fn bake_keys(fit: &Fit, keyed: Keyed, adds: bool, at: &dyn Fn(i64) -> Four) -> Vec<Key<Json>> {
    let first = fit.starts[0];
    if keyed == Keyed::Switch {
        return switches(fit, at);
    }
    let seen = || fit.starts.iter().chain(fit.seen).map(|t| at(*t));
    let mut limit = limits(keyed, &mut seen()).1;
    if keyed == Keyed::Numbers(3) {
        limit = limit.map(|x| x.min(FAR / 4.0 / fit.reach[1]));
    }
    limit = limit.map(|x| x * fit.tight);
    let off = |a: Four, b: Four| {
        let all = [0, 1, 2, 3].map(|i| (a[i] - b[i]).abs() / limit[i]);
        all.into_iter().fold(0.0, f64::max)
    };
    let usual = if adds { 0.0 } else { NITS };
    let nits = keyed == Keyed::Color && seen().any(|v| (v[3] - usual).abs() > 1e-9);
    let to = |v| written(keyed, v, nits);
    if seen().all(|v| off(v, at(first)) <= 0.01) {
        return keys_of((first, at(first)), &[], &to);
    }
    let first = fit.ends()[0];
    let piece = |(ends, waits): Span| {
        let v = ends.map(|t| at(fit.of(t)));
        if waits {
            return Piece::waits(ends, v);
        }
        let [a, b] = ends;
        let slopes = [slope(at, a, b), slope(at, b, a)];
        Piece {
            t: ends,
            v,
            slopes,
            shape: "free",
        }
    };
    let all = fit.spans(&|a, b| off(at(a), at(b)), &mut |ends| {
        let is = piece((ends, false));
        let t = worst(&mut fit.between(ends), &|t| off(is.at(t), at(t)))?;
        let v = at(t);
        (0..4).try_fold(t, |t, i| fit.goes_on(t, v[i], limit[i]))
    });
    let all: Vec<_> = all.into_iter().map(piece).collect();
    keys_of((first, at(first)), &all, &to)
}

/// At which of these moments something is the furthest off, when that is more than 1.
fn worst(all: &mut dyn Iterator<Item = i64>, off: &dyn Fn(i64) -> f64) -> Option<i64> {
    let mut worst = (1.0, None);
    for t in all {
        let is = off(t);
        if is > worst.0 {
            worst = (is, Some(t));
        }
    }
    worst.1
}

/// The same for what is on or off. It changes at once.
fn switches(fit: &Fit, at: &dyn Fn(i64) -> Four) -> Vec<Key<Json>> {
    let is = |t| at(t)[0] != 0.0;
    let key = |t| Key {
        t: Time::from_flicks(t),
        v: is(t).write(),
        shape: "step".into(),
        ..Key::default()
    };
    let (first, last) = (fit.starts[0], fit.starts[fit.starts.len() - 1]);
    let there = |t: &&i64| (first..=last).contains(*t);
    let all = fit.starts.iter().chain(fit.seen.iter().filter(there));
    let all: Vec<i64> = kino_math::set(all.copied()).into_iter().collect();
    let mut keys = vec![key(first)];
    for pair in all.windows(2) {
        let [mut a, mut b] = [pair[0], pair[1]];
        if is(a) == is(b) {
            continue;
        }
        let was = is(a);
        while b - a > 1 {
            let m = a + (b - a) / 2;
            (a, b) = if is(m) == was { (m, b) } else { (a, m) };
        }
        // As late as it has to be after the one before.
        let last = keys[keys.len() - 1].t.flicks();
        keys.push(Key {
            t: Time::from_flicks(b.max(last + CLOSE)),
            ..key(b)
        });
    }
    keys
}

/// The points of a path on which something is `at` these places. `calc` are the formulas of the
/// project, and the ids follow from `id`.
#[must_use]
pub fn bake_path(fit: &Fit, calc: &Calc, id: LayerId, at: &dyn Fn(i64) -> [f64; 3]) -> Vec<Point> {
    let near = near(fit);
    let far = |a: [f64; 3], b: [f64; 3]| length(subtract(a, b)) / near;
    let point = |t: i64| Point {
        p: at(fit.of(t)),
        t: Some(Time::from_flicks(t)),
        shape: "free".into(),
        ..Point::default()
    };
    let leg = |(ends, waits): Span| {
        let mut two = ends.map(point);
        if waits || !fit.can_walk(ends) {
            let even = Pace::Word("even".into());
            (two[0].leave, two[1].arrive) = (even.clone(), even);
        } else {
            shape(&mut two, ends, at);
        }
        two
    };
    let first = fit.starts[0];
    let mut all = fit.starts.iter().chain(fit.seen);
    let mut points = vec![point(first)];
    if !all.all(|t| far(at(*t), at(first)) < 1e-3) {
        let legs = fit.spans(&|a, b| far(at(a), at(b)), &mut |ends| {
            let two = leg((ends, false));
            let track = Track::of(&two);
            let is = |t| track.walk(&two, calc, Time::from_flicks(t));
            let t = worst(&mut fit.between(ends), &|t| {
                let is = is(t).map(|(_, path, (s, _))| path.place(s));
                is.map_or(f64::INFINITY, |is| far(is, at(t)))
            })?;
            fit.goes_on(t, length(at(t)), near)
        });
        points = vec![point(fit.ends()[0])];
        for [from, to] in legs.into_iter().map(leg) {
            if let Some(last) = points.last_mut() {
                (last.leave, last.out) = (from.leave, from.out);
            }
            points.push(to);
        }
    }
    for (n, point) in points.iter_mut().enumerate() {
        point.id = new_point(id, n);
    }
    points
}

/// The `n`th new point that comes from a layer.
#[must_use]
pub fn new_point(id: LayerId, n: usize) -> PointId {
    PointId::parse(&id.nth(n as u64, "pt")).unwrap_or_default()
}

/// Gives two points the handles and the speeds with which it goes on like that at both ends.
fn shape(two: &mut [Point; 2], [a, b]: [i64; 2], at: &dyn Fn(i64) -> [f64; 3]) {
    let mut last = two[0].p;
    let mut long = 0.0;
    for t in between_ends([a, b], LOOK).chain([b]) {
        let p = at(t);
        long += length(subtract(p, last));
        last = p;
    }
    let ends = [(a, b, 1.0), (b, a, -1.0)].map(|(t, other, sign)| {
        let slope = slope(at, t, other).map(|x| x * FLICKS_PER_SECOND as f64);
        let speed = length(slope);
        // What stands still there goes where it is a little later, or comes from there.
        let goes = if speed > long * 1e-3 {
            unit(slope)
        } else {
            unit(subtract(at(t + (other - t) / 50), at(t)).map(|x| x * sign))
        };
        let pace = match speed > long * 1e-9 {
            true => Pace::Speed(speed),
            false => Pace::Word("slow".into()),
        };
        (goes.map(|way| way.map(|x| sign * x * long / 3.0)), pace)
    });
    let [(out, leave), (into, arrive)] = ends;
    (two[0].out, two[0].leave) = (out, leave);
    (two[1].r#in, two[1].arrive) = (into, arrive);
}

/// The keys of each axis with which something is `at` these places. One that is always where
/// `still` has it gets none.
#[must_use]
pub fn bake_axes(fit: &Fit, still: [f64; 3], at: &dyn Fn(i64) -> [f64; 3]) -> Axes {
    let near = near(fit);
    let far = |a: [f64; 3], b: [f64; 3]| length(subtract(a, b)) / near;
    let piece = |(ends, waits): Span| {
        let v = ends.map(|t| at(fit.of(t)));
        if waits || !fit.can_walk(ends) {
            return Piece::waits(ends, v);
        }
        let [a, b] = ends;
        Piece {
            t: ends,
            v,
            slopes: [slope(at, a, b), slope(at, b, a)],
            shape: "free",
        }
    };
    let begins = fit.starts[0];
    let mut seen = fit.starts.iter().chain(fit.seen);
    let (mut first, mut all) = (begins, Vec::new());
    if !seen.all(|t| far(at(*t), at(begins)) < 1e-3) {
        all = fit.spans(&|a, b| far(at(a), at(b)), &mut |ends| {
            let is = piece((ends, false));
            let t = worst(&mut fit.between(ends), &|t| far(is.at(t), at(t)))?;
            fit.goes_on(t, length(at(t)), near)
        });
        first = fit.ends()[0];
    }
    let all: Vec<_> = all.into_iter().map(piece).collect();
    let mut new = Axes::default();
    let from = (first, at(first));
    for (i, axis) in new.all_mut().into_iter().enumerate() {
        axis.keys = one_of(from, &all, i, still[i]);
    }
    if !new.say_something() {
        // One that says nothing at all would let another layer say it.
        new.x.keys = keys_of(from, &[], &|v| v[0]);
    }
    new
}

/// How far from where it was something can be.
fn near(fit: &Fit) -> f64 {
    let part = if fit.reach[0] > 0.0 { 4.0 } else { 2.0 };
    FAR / part * fit.tight
}

/// The angles in this order that turn something as `is` does. That gets what `was` says at a
/// moment, too: angles that say how often it goes around, if somebody knows. `adds` is whether an
/// axis without keys is 0. `None` when it goes around so fast that it takes too many small steps.
#[must_use]
pub fn bake_turn(
    fit: &Fit,
    order: AxisOrder,
    adds: bool,
    was: &dyn Fn(i64) -> [f64; 3],
    is: &dyn Fn(i64, [f64; 3]) -> Quat,
) -> Option<TurnAxes> {
    // What goes along with it is off by more the further away it is.
    let off = (FAR / 4.0 / fit.reach[0]).to_degrees().min(TURN / 2.0) * fit.tight;
    let [first, last] = fit.ends();
    let mut walk = Walk {
        was,
        order,
        is,
        look: LOOK,
        off,
        known: BTreeMap::new(),
        left: 4 * (fit.seen.len() + ((last - first) / LOOK) as usize) + 50_000,
    };
    walk.at(first);
    let far = |a: i64, b: i64| {
        let [e, f] = [a, b].map(was);
        // A whole turn is one, too.
        let turns = (0..3).map(|i| (e[i] - f[i]).abs()).fold(0.0, f64::max);
        between(is(a, e).0, is(b, f).0).max(if turns > 180.0 { turns } else { 0.0 }) / off
    };
    let all = fit.spans(&far, &mut |ends| {
        // There can be days between two moments.
        if !fit.can_walk(ends) {
            return None;
        }
        // From the beginning on, so that all of it is counted in one way.
        for t in between_ends(ends, LOOK) {
            walk.at(t);
        }
        if walk.left == 0 {
            return None;
        }
        let of = ends.map(|t| fit.of(t));
        walk.piece(ends, of, &mut fit.between(ends)).1
    });
    let all: Vec<_> = all
        .into_iter()
        .map(|(ends, waits)| {
            let of = ends.map(|t| fit.of(t));
            match waits {
                true => Piece::waits(ends, of.map(|t| walk.at(t))),
                false => walk.piece(ends, of, &mut std::iter::empty()).0,
            }
        })
        .collect();
    let begins = walk.at(first);
    if walk.left == 0 {
        return None;
    }
    let mut new = TurnAxes {
        order,
        ..TurnAxes::default()
    };
    for (i, axis) in new.all_mut().into_iter().enumerate() {
        let level = |piece: &Piece<3>| {
            let steep = piece.slopes.iter().any(|slope| {
                // One that waits has none.
                slope[i].abs() * (piece.t[1] - piece.t[0]) as f64 > 1e-9
            });
            !steep && piece.v.iter().all(|v| (v[i] - begins[i]).abs() < 1e-9)
        };
        let still = all.iter().all(level);
        // One that says nothing at all would let another layer say it.
        if still && adds && begins[i].abs() < 1e-9 && i > 0 {
            continue;
        }
        let all = if still { &[] } else { &all[..] };
        axis.keys = keys_of((first, begins), all, &|v| v[i]);
    }
    Some(new)
}

/// A value as it is, or the nearest one that it can have when it is only beyond that because
/// numbers are rounded.
#[must_use]
pub fn just_within(field: &str, keyed: Keyed, is: Json) -> Json {
    let can = as_drawn(field, &is);
    let near = |a: Four, b: Four| (0..4).all(|i| (a[i] - b[i]).abs() <= 1e-9);
    match (numbers(keyed, &can), numbers(keyed, &is)) {
        (Some(a), Some(b)) if can != is && near(a, b) => can,
        _ => is,
    }
}

/// The keys of a value of which every number `x` becomes `none + much * x`. It goes between them
/// as it did. `adds` is whether their layer adds, and whether the new one does. `None` when one of
/// them is no such value.
#[must_use]
pub fn mapped(
    keys: &[Key<Json>],
    keyed: Keyed,
    adds: [bool; 2],
    [none, much]: [Four; 2],
) -> Option<Vec<Key<Json>>> {
    let usual = if adds[1] { 0.0 } else { NITS };
    let read = |json: &Json| {
        let mut x = numbers(keyed, json)?;
        if adds[0] && keyed == Keyed::Color && json.get("nits").is_none() {
            x[3] = 0.0;
        }
        Some([0, 1, 2, 3].map(|i| none[i] + much[i] * x[i]))
    };
    let mut all = Vec::new();
    for key in keys {
        all.push(read(&key.v)?);
    }
    let has = |key: &&Key<Json>| key.v.get("nits").is_some();
    let some = keys.iter().filter(has).count();
    if adds[0] && keyed == Keyed::Color && some > 0 && some < keys.len() {
        // Between a key that says how bright it is and one that does not it is something else.
        return None;
    }
    let nits = keyed == Keyed::Color && all.iter().any(|v| (v[3] - usual).abs() > 1e-9);
    let handle = |of: &Option<Handle<Json>>| match of {
        None => Some(None),
        Some(of) => {
            let v = away(keyed, &of.v)?;
            let v = [0, 1, 2, 3].map(|i| much[i] * v[i]);
            Some(Some(Handle {
                v: written(keyed, v, nits),
                ..of.clone()
            }))
        }
    };
    let mut new = keys.to_vec();
    for (key, v) in new.iter_mut().zip(all) {
        key.v = written(keyed, v, nits);
        key.r#in = handle(&key.r#in)?;
        key.out = handle(&key.out)?;
    }
    Some(new)
}

/// The same for the points of a path, of which every place `p` becomes `none + much * p`.
#[must_use]
pub fn mapped_path(points: &[Point], none: [f64; 3], much: f64) -> Vec<Point> {
    let pace = |pace: &Pace| match pace {
        Pace::Speed(speed) => Pace::Speed(speed * much.abs()),
        Pace::Word(_) => pace.clone(),
    };
    let all = points.iter().map(|point| Point {
        p: [0, 1, 2].map(|i| none[i] + much * point.p[i]),
        r#in: point.r#in.map(|by| by.map(|x| much * x)),
        out: point.out.map(|by| by.map(|x| much * x)),
        arrive: pace(&point.arrive),
        leave: pace(&point.leave),
        ..point.clone()
    });
    all.collect()
}

/// The same for the keys of each axis, of which every place `p` becomes `none + much * p`. `still`
/// is where an axis without keys is now, and where it is then.
#[must_use]
pub fn mapped_axes(axes: &Axes, still: [[f64; 3]; 2], none: [f64; 3], much: f64) -> Axes {
    let by = Elsewhere {
        to: &|p| [0, 1, 2].map(|i| none[i] + much * p[i]),
        still,
        off: FAR,
        round: |p| p,
    };
    axes_elsewhere(axes, &by)
}

/// The points of a layer that say where something is at some moment, or none.
#[must_use]
pub fn path_in(layer: &Layer) -> &[Point] {
    let points = points_of(layer);
    match points.iter().any(|point| point.t.is_some()) {
        true => points,
        false => &[],
    }
}
