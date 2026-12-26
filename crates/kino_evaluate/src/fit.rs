//! Three angles over time: what they are at a moment, and the same turning in other ones.

use std::collections::BTreeMap;

use kino_document::{Handle, Key, Keyed, Keys, Turn, TurnAxes};
use kino_math::{AxisOrder, FLICKS_PER_SECOND, Quat, Time};

use crate::differs::between;
use crate::keys::keys_at;

/// The angles at `time`. An axis without keys is as it is in `still`. `sorted` is as for the keys
/// of any value.
#[must_use]
pub fn angles_at(axes: &TurnAxes, still: &Turn, time: Time, sorted: bool) -> [f64; 3] {
    let mut e = still.angles(axes.order);
    for (e, axis) in e.iter_mut().zip(axes.all()) {
        let is = keys_at(&axis.keys, Keyed::Number, time, sorted);
        *e = is.and_then(|is| is.to().ok()).unwrap_or(*e);
    }
    e
}

/// Pictures of 24, 25, 30, 50 and 60 in a second are all at such moments.
const FINE: i64 = FLICKS_PER_SECOND / 600;
/// How often it is looked at whether the new angles turn it like the old ones.
const LOOK: i64 = FLICKS_PER_SECOND / 120;

/// The same from one moment to another. It is less often than that when it would be more than
/// `most` times, or a key that is years away would take as long.
fn often(from: i64, to: i64, most: i64) -> i64 {
    LOOK.max(to.saturating_sub(from) / most)
}

/// Two keys are not closer to each other than this.
const CLOSE: i64 = FLICKS_PER_SECOND / 1000;
/// How many degrees off it can be in between.
const OFF: f64 = 0.05;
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
struct Walk<'a> {
    was: Turning<'a>,
    order: AxisOrder,
    to: &'a dyn Fn(Quat) -> Quat,
    look: i64,
    known: BTreeMap<i64, [[f64; 3]; 2]>,
}

impl Walk<'_> {
    fn is(&self, e: [f64; 3]) -> Quat {
        (self.to)(self.was.axes.order.turn(e))
    }

    /// The new angles at a moment, which go on from those before it.
    fn at(&mut self, t: i64) -> [f64; 3] {
        let before = self.known.range(..=t).next_back();
        let (mut from, [mut old, mut new]) = before.map_or_else(
            || {
                let e = self.was.at(t);
                (t, [e, self.order.near(self.is(e), e)])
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
                let e = self.was.at(to);
                let next = self.order.near(self.is(e), new);
                if to - from <= 1 || far(e, old) <= STEP && far(next, new) <= STEP {
                    break (e, next);
                }
                to = from + (to - from) / 2;
            };
            let steps = (far(e, old) / STEP).ceil().min(1e5);
            if steps > 1.0 {
                // What jumps goes there in small steps, too.
                for n in 1..=steps as u32 {
                    let part = f64::from(n) / steps;
                    let e = [0, 1, 2].map(|i| old[i] + (e[i] - old[i]) * part);
                    new = self.order.near(self.is(e), new);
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

    /// The moments between two others that begin a new key, so that it turns alike all the time.
    fn part(&mut self, a: i64, b: i64, out: &mut Vec<Part>) {
        // From the beginning on, so that all of it is counted in one way.
        for t in (a..b).step_by(self.look as usize) {
            self.at(t);
        }
        let mut todo = vec![(a, b)];
        while let Some((a, b)) = todo.pop() {
            let is = Part {
                t: [a, b],
                e: [a, b].map(|t| self.at(t)),
                slopes: [self.slope(a, b), self.slope(b, a)],
                shape: "free",
            };
            let step = self.look.min((b - a) / 8).max(1);
            let first = a - a.rem_euclid(step) + step;
            let mut worst = (OFF, None);
            for t in (first..b).step_by(step as usize) {
                let is = self.order.turn(is.at(t));
                let off = between(is.0, self.is(self.was.at(t)).0);
                if off > worst.0 {
                    worst = (off, Some(t));
                }
                if off > FAR_OFF {
                    break;
                }
            }
            // The nearest such moment that is not too close to either end.
            let [first, last] = [a + CLOSE + FINE - 1, b - CLOSE].map(|t| t.div_euclid(FINE));
            let near = |t: i64| (t + FINE / 2).div_euclid(FINE).max(first).min(last);
            match worst.1.filter(|_| first <= last).map(|t| near(t) * FINE) {
                // The later one waits, so that they come out in turn.
                Some(t) => todo.extend([(t, b), (a, t)]),
                None => out.push(is),
            }
        }
    }
}

/// From one key to the next.
struct Part {
    t: [i64; 2],
    e: [[f64; 3]; 2],
    /// Nothing when it waits, or is there at once.
    slopes: [[f64; 3]; 2],
    shape: &'static str,
}

impl Part {
    /// How far the handles are from their keys.
    fn handles(&self) -> [[f64; 3]; 2] {
        let third = (self.t[1] - self.t[0]) as f64 / 3.0;
        [
            self.slopes[0].map(|x| x * third),
            self.slopes[1].map(|x| -x * third),
        ]
    }

    fn at(&self, t: i64) -> [f64; 3] {
        let u = (t - self.t[0]) as f64 / (self.t[1] - self.t[0]) as f64;
        let ([a, d], [out, into]) = (self.e, self.handles());
        let [b, c] = [(a, out), (d, into)].map(|(e, by)| [0, 1, 2].map(|i| e[i] + by[i]));
        kino_math::on_curve(&[a, b, c, d], u)
    }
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
        was,
        order,
        to,
        look: match times[..] {
            [first, .., last] => often(first, last, 500_000),
            _ => LOOK,
        },
        known: BTreeMap::new(),
    };
    let mut parts: Vec<Part> = Vec::new();
    // Whether it is somewhere else one flick later.
    let jumps = |walk: &Walk, t: i64| {
        let [there, after] = [t, t + 1].map(|t| walk.was.at(t));
        (0..3).any(|i| (there[i] - after[i]).abs() > 1e-3)
    };
    for pair in times.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let [first, last] = [a, b - 1].map(|t| jumps(&walk, t));
        let rest = walk.was.at(a + i64::from(first));
        let moves = (1..8).any(|n| walk.was.at(a + (b - a) * n / 8) != rest);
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
        let jump = |walk: &mut Walk, shape, t: [i64; 2]| Part {
            t,
            e: t.map(|t| walk.at(t)),
            slopes: [[f64::NAN; 3]; 2],
            shape,
        };
        if begin > a {
            parts.push(jump(&mut walk, "jump", [a, begin]));
        }
        if wait > begin {
            walk.part(begin, wait, &mut parts);
        }
        if b > wait {
            parts.push(jump(&mut walk, "step", [wait, b]));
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
        let flat = |part: &Part| part.e.into_iter().all(same) && part.slopes.iter().all(level);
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
        let key = |t: i64, v: f64| Key {
            t: Time::from_flicks(t),
            v,
            ..Key::default()
        };
        axis.keys = vec![key(times[0], first[i])];
        for part in &parts {
            let mut next = key(part.t[1], part.e[1][i]);
            let Some(last) = axis.keys.last_mut() else {
                continue;
            };
            last.shape = part.shape.into();
            if part.shape == "free" {
                let third = Time::from_flicks((part.t[1] - part.t[0]) / 3);
                let back = Time::from_flicks(-third.flicks());
                let [out, into] = part.handles().map(|by| by[i]);
                let handle = |t, v| {
                    Some(Handle {
                        t,
                        v,
                        ..Handle::default()
                    })
                };
                (last.out, next.r#in) = (handle(third, out), handle(back, into));
            }
            axis.keys.push(next);
        }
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
