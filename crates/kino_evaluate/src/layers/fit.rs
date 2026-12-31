//! Three angles over time: what they are at a moment, and the same turning in other ones.

use std::collections::BTreeMap;

use kino_document::{Handle, Key, Keys, Turn, TurnAxes};
use kino_math::{AxisOrder, FLICKS_PER_SECOND, Quat, Time};

use crate::differs::between;
use crate::layers::keys::number_at;

/// The angles at `time`. An axis without keys is as it is in `still`. `sorted` is as for the keys
/// of any value.
#[must_use]
pub fn angles_at(axes: &TurnAxes, still: &Turn, time: Time, sorted: bool) -> [f64; 3] {
    let mut e = still.angles(axes.order);
    for (e, axis) in e.iter_mut().zip(axes.all()) {
        *e = number_at(&axis.keys, time, sorted).unwrap_or(*e);
    }
    e
}

/// Pictures of 24, 25, 30, 50 and 60 in a second are all at such moments.
const FINE: i64 = FLICKS_PER_SECOND / 600;
/// How often it is looked at whether the new angles turn it like the old ones.
pub(crate) const LOOK: i64 = FLICKS_PER_SECOND / 120;

/// The same from one moment to another. It is less often than that when it would be more than
/// `most` times, or a key that is years away would take as long.
pub(crate) fn often(from: i64, to: i64, most: i64) -> i64 {
    LOOK.max(to.saturating_sub(from) / most)
}

/// Two keys are not closer to each other than this.
pub(crate) const CLOSE: i64 = FLICKS_PER_SECOND / 1000;
/// How many degrees off it can be in between.
pub(crate) const OFF: f64 = 0.05;
/// So many are enough to know that it takes another key, without looking any further.
const FAR_OFF: f64 = 20.0;
/// No axis turns further in one step, so that nobody loses count.
const STEP: f64 = 45.0;

/// How something is turned: its three angles, and what it stands like without them.
#[derive(Clone, Copy)]
pub struct Turning<'a> {
    #[allow(missing_docs)]
    pub axes: &'a TurnAxes,
    #[allow(missing_docs)]
    pub still: &'a Turn,
}

impl Turning<'_> {
    fn at(&self, t: i64) -> [f64; 3] {
        angles_at(self.axes, self.still, Time::from_flicks(t), false)
    }
}

/// What is known of the new angles so far, by the moment: the old ones there, and the new ones.
pub(crate) struct Walk<'a> {
    /// Angles that say how often it goes around.
    pub was: &'a dyn Fn(i64) -> [f64; 3],
    pub order: AxisOrder,
    /// How it is turned at a moment at which the old angles are these.
    pub is: &'a dyn Fn(i64, [f64; 3]) -> Quat,
    pub look: i64,
    /// How many degrees off it can be in between.
    pub off: f64,
    pub known: BTreeMap<i64, [[f64; 3]; 2]>,
    /// How many small steps it can still take. After that it only gets to the end.
    pub left: usize,
}

impl Walk<'_> {
    /// The new angles at a moment, which go on from those before it.
    pub fn at(&mut self, t: i64) -> [f64; 3] {
        let before = self.known.range(..=t).next_back();
        let (mut from, [mut old, mut new]) = before.map_or_else(
            || {
                let e = (self.was)(t);
                (t, [e, self.order.near((self.is)(t, e), e)])
            },
            |(from, both)| (*from, *both),
        );
        let far = |a: [f64; 3], b: [f64; 3]| -> f64 {
            (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f64::max)
        };
        while from < t {
            // Half the way, and half of that, until it is a small step.
            let mut to = t;
            let (e, next) = loop {
                let e = (self.was)(to);
                let next = self.order.near((self.is)(to, e), new);
                self.left = self.left.saturating_sub(1);
                if self.left == 0 || to - from <= 1 || far(e, old) <= STEP && far(next, new) <= STEP
                {
                    break (e, next);
                }
                to = from + (to - from) / 2;
            };
            let steps = (far(e, old) / STEP).ceil().min(1e5).min(self.left as f64);
            self.left -= steps as usize;
            if steps > 1.0 {
                // What jumps goes there in small steps, too.
                for n in 1..=steps as u32 {
                    let part = f64::from(n) / steps;
                    let e = [0, 1, 2].map(|i| old[i] + (e[i] - old[i]) * part);
                    new = self.order.near((self.is)(to, e), new);
                }
            } else {
                new = next;
            }
            (from, old) = (to, e);
        }
        self.known.insert(t, [old, new]);
        new
    }

    /// How fast the angles change at `t`, looking towards `other`, in degrees for a flick.
    fn slope(&mut self, t: i64, other: i64) -> [f64; 3] {
        let little = ((other - t) / 1000).abs().max(16) * (other - t).signum();
        let [a, b, c] = [0, 1, 2].map(|n| self.at(t + n * little));
        [0, 1, 2].map(|i| (4.0 * b[i] - 3.0 * a[i] - c[i]) / (2 * little) as f64)
    }

    /// From one moment to another as one piece, and at which of these that turns it the furthest
    /// off. `of` are the moments whose angles it has at both ends.
    pub fn piece(
        &mut self,
        [a, b]: [i64; 2],
        of: [i64; 2],
        looks: &mut dyn Iterator<Item = i64>,
    ) -> (Piece<3>, Option<i64>) {
        let is = Piece {
            t: [a, b],
            v: of.map(|t| self.at(t)),
            slopes: [self.slope(a, b), self.slope(b, a)],
            shape: "free",
        };
        let mut worst = (self.off, None);
        for t in looks {
            let turn = self.order.turn(is.at(t));
            let off = between(turn.0, (self.is)(t, (self.was)(t)).0);
            if off > worst.0 {
                worst = (off, Some(t));
            }
            if off > FAR_OFF {
                break;
            }
        }
        (is, worst.1)
    }

    /// The moments between two others that begin a new key, so that it turns alike all the time.
    fn part(&mut self, [a, b]: [i64; 2]) -> Vec<Span> {
        // From the beginning on, so that all of it is counted in one way.
        for t in (a..b).step_by(self.look as usize) {
            self.at(t);
        }
        let look = self.look;
        split(vec![([a, b], false)], &mut |(ends, _)| {
            let [a, b] = ends;
            let (_, worst) = self.piece(ends, ends, &mut between_ends(ends, look));
            let t = fine_between(ends, worst?)?;
            Some(vec![([a, t], false), ([t, b], false)])
        })
    }
}

/// What is between two keys.
pub(crate) enum Part {
    /// It is somewhere else at once, and waits there.
    Jumps([i64; 2]),
    Goes([i64; 2]),
    /// It waits, and jumps at the end.
    Waits([i64; 2]),
}

/// What there is between all of these moments, one after the other. What changes by more than
/// `little` from one flick to the next jumps.
pub(crate) fn parts_of(times: &[i64], little: f64, at: &dyn Fn(i64) -> [f64; 3]) -> Vec<Part> {
    let mut parts = Vec::new();
    // Whether it is somewhere else one flick later.
    let jumps = |t: i64| {
        let [there, after] = [t, t + 1].map(at);
        (0..3).any(|i| (there[i] - after[i]).abs() > little)
    };
    for pair in times.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let [first, last] = [a, b - 1].map(jumps);
        let rest = at(a + i64::from(first));
        let moves = (1..8).any(|n| at(a + (b - a) * n / 8) != rest);
        let long = b - a >= 2 * CLOSE;
        // Where it goes on after a jump, and until when it does before the next one.
        let begin = match first {
            true if long && (moves || last) => a + CLOSE,
            true => b,
            false => a,
        };
        let wait = match last {
            true if long && moves => b - CLOSE,
            true => begin,
            false => b,
        };
        if begin > a {
            parts.push(Part::Jumps([a, begin]));
        }
        if wait > begin {
            parts.push(Part::Goes([begin, wait]));
        }
        if b > wait {
            parts.push(Part::Waits([wait, b]));
        }
    }
    parts
}

/// The moment nearest to `t` at which many pictures are, and that is not too close to either end.
pub(crate) fn fine_between([a, b]: [i64; 2], t: i64) -> Option<i64> {
    let [first, last] = [a + CLOSE + FINE - 1, b - CLOSE].map(|t| t.div_euclid(FINE));
    let near = (t + FINE / 2).div_euclid(FINE).max(first).min(last);
    (first <= last).then_some(near * FINE)
}

/// The moments between two others at which it is looked at, at least a few.
pub(crate) fn between_ends([a, b]: [i64; 2], look: i64) -> impl Iterator<Item = i64> {
    let step = look.min((b - a) / 8).max(1);
    (a - a.rem_euclid(step) + step..b).step_by(step as usize)
}

/// From one moment to another, and whether it only waits there and jumps.
pub(crate) type Span = ([i64; 2], bool);

/// Goes on taking them apart, until `parts` gives nothing for any of them.
pub(crate) fn split(
    mut todo: Vec<Span>,
    parts: &mut dyn FnMut(Span) -> Option<Vec<Span>>,
) -> Vec<Span> {
    let mut all = Vec::new();
    // The later ones wait, so that they come out in turn.
    todo.reverse();
    while let Some(span) = todo.pop() {
        match parts(span) {
            Some(parts) => todo.extend(parts.into_iter().rev()),
            None => all.push(span),
        }
    }
    all
}

/// From one key to the next.
pub(crate) struct Piece<const N: usize> {
    pub t: [i64; 2],
    pub v: [[f64; N]; 2],
    /// How much it changes with every flick. Nothing when it waits, or is there at once.
    pub slopes: [[f64; N]; 2],
    pub shape: &'static str,
}

impl<const N: usize> Piece<N> {
    /// One that waits and jumps.
    pub fn waits(t: [i64; 2], v: [[f64; N]; 2]) -> Self {
        let slopes = [[f64::NAN; N]; 2];
        let shape = "step";
        Self {
            t,
            v,
            slopes,
            shape,
        }
    }

    /// How far the handles are from their keys.
    fn handles(&self) -> [[f64; N]; 2] {
        let third = (self.t[1] - self.t[0]) as f64 / 3.0;
        [
            self.slopes[0].map(|x| x * third),
            self.slopes[1].map(|x| -x * third),
        ]
    }

    pub fn at(&self, t: i64) -> [f64; N] {
        let u = (t - self.t[0]) as f64 / (self.t[1] - self.t[0]) as f64;
        let ([a, d], [out, into], v) = (self.v, self.handles(), 1.0 - u);
        std::array::from_fn(|i| {
            let (b, c) = (a[i] + out[i], d[i] + into[i]);
            v * v * v * a[i] + 3.0 * v * v * u * b + 3.0 * v * u * u * c + u * u * u * d[i]
        })
    }
}

/// The keys of all pieces in a row. `to` writes a value, or how far a handle is from one.
pub(crate) fn keys_of<const N: usize, T: Default>(
    first: (i64, [f64; N]),
    pieces: &[Piece<N>],
    to: &dyn Fn([f64; N]) -> T,
) -> Vec<Key<T>> {
    let key = |t: i64, v| Key {
        t: Time::from_flicks(t),
        v: to(v),
        ..Key::default()
    };
    let handle = |t, v| {
        Some(Handle {
            t: Time::from_flicks(t),
            v: to(v),
            ..Handle::default()
        })
    };
    let (mut keys, mut last) = (Vec::new(), key(first.0, first.1));
    for piece in pieces {
        let mut next = key(piece.t[1], piece.v[1]);
        last.shape = piece.shape.into();
        if piece.shape == "free" {
            let third = (piece.t[1] - piece.t[0]) / 3;
            let [out, into] = piece.handles();
            (last.out, next.r#in) = (handle(third, out), handle(-third, into));
        }
        keys.push(std::mem::replace(&mut last, next));
    }
    keys.push(last);
    keys
}

/// Angles in another order, or as seen from somewhere else, that turn something alike. `to` says
/// how it is turned then, and `still` how it stands without keys. An axis that never changes, and
/// is always what `still` says, has none. `None` when it goes around more often than anybody can
/// count: following that would never end.
pub fn fit(
    was: Turning,
    order: AxisOrder,
    still: &Turn,
    to: &dyn Fn(Quat) -> Quat,
) -> Option<TurnAxes> {
    let mut keys = was.axes.all().into_iter().flat_map(|axis| &axis.keys);
    if !keys.all(TurnAxes::can_be_counted) {
        return None;
    }
    let mut times: Vec<i64> = was.axes.moments().map(Time::flicks).collect();
    kino_math::sort_by(&mut times, |a, b| a.cmp(b));
    times.dedup_by(|a, b| *a - *b < CLOSE);
    let mut walk = Walk {
        was: &|t| was.at(t),
        order,
        is: &|_, e| to(was.axes.order.turn(e)),
        off: OFF,
        look: match times[..] {
            [first, .., last] => often(first, last, 500_000),
            _ => LOOK,
        },
        known: BTreeMap::new(),
        left: usize::MAX,
    };
    let mut parts: Vec<Piece<3>> = Vec::new();
    for part in parts_of(&times, 1e-3, &|t| was.at(t)) {
        match part {
            Part::Jumps(ends) => parts.push(Piece {
                shape: "jump",
                ..Piece::waits(ends, ends.map(|t| walk.at(t)))
            }),
            Part::Goes(ends) => {
                for (ends, _) in walk.part(ends) {
                    parts.push(walk.piece(ends, ends, &mut std::iter::empty()).0);
                }
            }
            Part::Waits(ends) => {
                parts.push(Piece::waits(ends, ends.map(|t| walk.at(t))));
            }
        }
    }
    let base = still.angles(order);
    let mut new = TurnAxes {
        order,
        x: Keys::default(),
        y: Keys::default(),
        z: Keys::default(),
        ..was.axes.clone()
    };
    let Some(first) = times.first() else {
        return Some(new);
    };
    let first = walk.at(*first);
    let stays = [0, 1, 2].map(|i| {
        let same = |e: [f64; 3]| (e[i] - base[i]).abs() < 1e-6;
        let level = |slope: &[f64; 3]| slope[i].abs() * FLICKS_PER_SECOND as f64 <= 1e-3;
        let flat = |part: &Piece<3>| part.v.into_iter().all(same) && part.slopes.iter().all(level);
        same(first) && parts.iter().all(flat)
    });
    // One that says nothing at all would let another layer say it.
    let keeps = if stays == [true; 3] {
        [true, false, false]
    } else {
        stays.map(|stays| !stays)
    };
    for (i, axis) in new
        .all_mut()
        .into_iter()
        .enumerate()
        .filter(|(i, _)| keeps[*i])
    {
        axis.keys = keys_of((times[0], first), &parts, &|v| v[i]);
    }
    Some(new)
}

/// How much two axes lie on each other: now, the most, and when that is first, if they change.
pub fn gimbal(is: Turning, now: Time) -> (f64, f64, Option<Time>) {
    let at = |t: Time| is.axes.order.overlap(is.at(t.flicks()));
    let mut most = (at(now), None);
    if is.axes.say_something() {
        most = (-1.0, None);
        for t in looked_at(&[is.axes]) {
            let much = at(t);
            if much > most.0 {
                most = (much, Some(t));
            }
        }
    }
    (at(now), most.0, most.1)
}

/// How many degrees two of them are apart at most.
#[must_use]
pub fn apart_at_most(a: Turning, b: Turning) -> f64 {
    let is = |of: Turning, t: Time| of.axes.order.turn(of.at(t.flicks())).0;
    let mut all = looked_at(&[a.axes, b.axes]);
    // Between two keys that are close it can be further off than at any picture.
    let middle = |pair: &[Time]| (pair[1].flicks() - pair[0].flicks()) / 2 + pair[0].flicks();
    let between_keys: Vec<_> = all.windows(2).map(middle).map(Time::from_flicks).collect();
    all.extend(between_keys);
    all.into_iter()
        .map(|t| between(is(a, t), is(b, t)))
        .fold(0.0, f64::max)
}

/// The moments of all keys, and as a rule 120 in every second from the first to the last one.
fn looked_at(all: &[&TurnAxes]) -> Vec<Time> {
    let keys: Vec<_> = all.iter().flat_map(|axes| axes.moments()).collect();
    let (first, last) = (keys.iter().min(), keys.iter().max());
    let (Some(first), Some(last)) = (first, last) else {
        return vec![Time::default()];
    };
    let [first, last] = [first, last].map(|t| t.flicks());
    let step = often(first, last, 100_000);
    let every = first.div_euclid(step) + 1..=last.div_euclid(step);
    let times = every.map(|n| Time::from_flicks(n * step)).chain(keys);
    kino_math::set(times).into_iter().collect()
}
