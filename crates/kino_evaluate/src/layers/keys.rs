//! What a value is between two of its keys.
//!
//! Only adding, multiplying and dividing in a fixed order, so it has the same bits everywhere.

use std::ops::RangeInclusive;

use kino_document::{Color, Field, Handle, Is, Json, Key, Keyed, Keys, Property, Value};
use kino_math::{FLICKS_PER_SECOND, Time};

/// As many numbers as any value has. Those that it does not have are 0.
pub(crate) type Numbers = [f64; 4];

/// A color with nothing said about that is as bright as an ordinary screen.
pub(crate) const NITS: f64 = 100.0;

/// The numbers that go from one key to the next. Of a color that is how much light it is, in
/// ACEScg, and how bright 1 is on a screen. `None` when it is another sort of value.
pub(crate) fn numbers(keyed: Keyed, json: &Json) -> Option<Numbers> {
    let mut all = Numbers::default();
    match keyed {
        Keyed::Number => all[0] = number(json)?,
        Keyed::Numbers(count) => {
            let list = json.is.list().filter(|list| list.len() == count)?;
            for (to, json) in all.iter_mut().zip(list) {
                *to = number(json)?;
            }
        }
        Keyed::Color => {
            let color = Color::of(json)?;
            // Only what counts light can be more than a screen shows.
            let v = match color.space.is_light() {
                true => color.v,
                false => color.v.map(|x| x.clamp(0.0, 1.0)),
            };
            let [r, g, b] = color.space.to_acescg(v);
            all = [r, g, b, color.nits.unwrap_or(NITS)];
        }
        Keyed::Switch => return None,
    }
    Some(all)
}

fn number(json: &Json) -> Option<f64> {
    let mut x = 0.0;
    x.read(json.clone(), &mut Vec::new()).ok()?;
    Some(x)
}

/// How far a handle is from its key. That of a color is a difference of light, which can be
/// below 0.
pub(crate) fn away(keyed: Keyed, json: &Json) -> Option<Numbers> {
    if keyed != Keyed::Color {
        return numbers(keyed, json);
    }
    let color = Color::of(json).filter(|color| color.space.is_light())?;
    let [r, g, b] = color.space.to_acescg(color.v);
    Some([r, g, b, color.nits.unwrap_or(0.0)])
}

/// As a file has it. `nits` is only written when somebody spoke of it.
pub(crate) fn written(keyed: Keyed, all: Numbers, nits: bool) -> Json {
    match keyed {
        Keyed::Number | Keyed::Switch => all[0].write(),
        Keyed::Numbers(count) => {
            let all = all.iter().take(count).map(Field::write);
            Is::List(all.collect()).into()
        }
        Keyed::Color => {
            let mut is = vec![
                ("space".into(), Json::from(Is::Text("acescg".into()))),
                ("v".into(), [all[0], all[1], all[2]].write()),
            ];
            if nits {
                is.push(("nits".into(), all[3].write()));
            }
            Is::Object(is).into()
        }
    }
}

/// A value that lies on another one, so much of it. One that adds says how much more: how many
/// times as large with `sizes`, and else what is added, of a color in light.
pub(crate) fn lay(
    keyed: Keyed,
    sizes: bool,
    below: &Json,
    is: &Json,
    adds: bool,
    w: f64,
) -> Option<Json> {
    let (b, mut x) = (numbers(keyed, below)?, numbers(keyed, is)?);
    if adds && keyed == Keyed::Color && is.get("nits").is_none() {
        x[3] = 0.0;
    }
    let all = [0, 1, 2, 3].map(|i| match adds {
        true if sizes => b[i] * (1.0 + w * (x[i] - 1.0)),
        true => b[i] + w * x[i],
        false => b[i] + w * (x[i] - b[i]),
    });
    let nits = below.get("nits").is_some() || is.get("nits").is_some();
    Some(written(keyed, all, nits))
}

/// Which value makes `seen` say `v`, when every number of what is seen only depends on the same
/// one of the value. `undo` finds a number from what is wanted and from what is seen with 0 and
/// with 1.
pub(crate) fn solved(
    keyed: Keyed,
    v: &Json,
    seen: &dyn Fn(&Json) -> Option<Json>,
    undo: fn(f64, f64, f64) -> Option<f64>,
) -> Option<Json> {
    let nits = v.get("nits").is_some();
    let with = |x: f64| numbers(keyed, &seen(&written(keyed, [x; 4], true))?);
    let (v, none, all) = (numbers(keyed, v)?, with(0.0)?, with(1.0)?);
    let mut x = Numbers::default();
    let count = match keyed {
        Keyed::Numbers(count) => count,
        Keyed::Color => 3 + usize::from(nits),
        _ => 1,
    };
    for i in 0..count {
        x[i] = undo(v[i], none[i], all[i])?;
    }
    Some(written(keyed, x, nits))
}

/// How a key goes on to the next one. Any other word counts as `auto`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Auto,
    Line,
    Step,
    Free,
}

fn seconds(from: Time, to: Time) -> f64 {
    let flicks = i128::from(to.flicks()) - i128::from(from.flicks());
    flicks as f64 / FLICKS_PER_SECOND as f64
}

/// Two keys and what there is between them.
struct Part {
    way: Way,
    /// In flicks.
    long: f64,
    ends: [Numbers; 2],
    /// How much it changes in a second at both ends, when nobody says that.
    slopes: [Numbers; 2],
    /// What somebody said instead: after how many flicks and by how much.
    handles: [Option<(f64, Numbers)>; 2],
    nits: bool,
}

/// How much a value changes in a second where three keys meet: between what it does before and
/// after that, nearer to the smaller, and never so much that it goes beyond any of them (Fritsch
/// and Butland). Where it turns around it stands still.
fn slope([h, k]: [f64; 2], [before, after]: [f64; 2]) -> f64 {
    if !((before > 0.0 && after > 0.0) || (before < 0.0 && after < 0.0)) {
        return 0.0;
    }
    3.0 * (h + k) / ((2.0 * k + h) / before + (k + 2.0 * h) / after)
}

/// How the numbers of a key are read: those of its value, those of a handle, and whether it says
/// how bright it is.
struct Reads<T> {
    value: fn(Keyed, &T) -> Option<Numbers>,
    away: fn(Keyed, &T) -> Option<Numbers>,
    nits: fn(&T) -> bool,
}

impl<T: Field> Reads<T> {
    /// By way of what a file has.
    const ANY: Self = Self {
        value: |keyed, v| numbers(keyed, &v.write()),
        away: |keyed, v| away(keyed, &v.write()),
        nits: |v| v.write().get("nits").is_some(),
    };
}

/// A number is there already. Making a text of it and reading that again, which gives the same,
/// takes most of the time that everything else takes together.
const PLAIN: Reads<f64> = Reads {
    value: |_, v| alone(*v),
    away: |_, v| alone(*v),
    nits: |_| false,
};

fn alone(v: f64) -> Option<Numbers> {
    // Zero has no sign, as in a file.
    v.is_finite().then_some([v + 0.0, 0.0, 0.0, 0.0])
}

impl Part {
    /// From the key `at` to the one after it. `None` when one of them is another sort of value,
    /// or there is none.
    fn of<T: Field>(keys: &[&Key<T>], at: usize, keyed: Keyed) -> Option<Self> {
        Self::read(keys, at, keyed, &Reads::ANY)
    }

    fn read<T>(keys: &[&Key<T>], at: usize, keyed: Keyed, reads: &Reads<T>) -> Option<Self> {
        let read = |at: usize| (reads.value)(keyed, &keys.get(at)?.v);
        let (from, to) = (keys.get(at)?, keys.get(at + 1)?);
        let ends = [read(at)?, read(at + 1)?];
        let way = match from.shape.as_str() {
            "line" => Way::Line,
            "step" | "jump" => Way::Step,
            "free" => Way::Free,
            _ => Way::Auto,
        };
        let mut slopes = [Numbers::default(); 2];
        if way != Way::Line {
            let long = seconds(from.t, to.t);
            let even = |i: usize| (ends[1][i] - ends[0][i]) / long;
            if let Some((before, last)) =
                at.checked_sub(1).and_then(|at| Some((keys[at], read(at)?)))
            {
                let h = seconds(before.t, from.t);
                slopes[0] =
                    [0, 1, 2, 3].map(|i| slope([h, long], [(ends[0][i] - last[i]) / h, even(i)]));
            }
            if let Some((after, next)) = keys.get(at + 2).and_then(|key| Some((key, read(at + 2)?)))
            {
                let k = seconds(to.t, after.t);
                slopes[1] =
                    [0, 1, 2, 3].map(|i| slope([long, k], [even(i), (next[i] - ends[1][i]) / k]));
            }
        }
        let handle = |handle: &Option<Handle<T>>| {
            let handle = handle.as_ref()?;
            Some((handle.t.flicks() as f64, (reads.away)(keyed, &handle.v)?))
        };
        Some(Self {
            way,
            long: seconds(from.t, to.t) * FLICKS_PER_SECOND as f64,
            ends,
            slopes,
            handles: [handle(&from.out), handle(&to.r#in)],
            nits: (reads.nits)(&from.v) || (reads.nits)(&to.v),
        })
    }

    /// Between both ends, so many flicks after the first one.
    fn at(&self, after: f64) -> Numbers {
        let ([a, b], x) = (self.ends, after / self.long);
        let whole = self.long / FLICKS_PER_SECOND as f64;
        let free = (self.way == Way::Free).then(|| self.free(after));
        [0, 1, 2, 3].map(|i| {
            let (a, b) = (a[i], b[i]);
            let is = match (self.way, &free) {
                (_, Some(free)) => return if free[i].is_finite() { free[i] } else { a },
                (Way::Line, _) => a + (b - a) * x,
                // The cubic curve with these values and slopes at both ends (Hermite).
                _ => {
                    let [m, n] = self.slopes.map(|slope| slope[i]);
                    a + (b - a) * (x * x * (3.0 - 2.0 * x))
                        + whole * (m * (x * (1.0 - x) * (1.0 - x)) - n * (x * x * (1.0 - x)))
                }
            };
            // Only rounding goes beyond, and what no number can hold.
            if is.is_nan() {
                a
            } else {
                is.max(a.min(b)).min(a.max(b))
            }
        })
    }

    /// Where the two handles are, in flicks after the first key and as values. One that nobody
    /// made is a third of the way, where `auto` goes.
    fn corners(&self) -> [(f64, Numbers); 2] {
        let third = self.long / 3.0;
        [0, 1].map(|end| {
            let to = if end == 0 { 1.0 } else { -1.0 };
            let step = third / FLICKS_PER_SECOND as f64 * to;
            let (t, v) = self.handles[end]
                .unwrap_or_else(|| (third * to, self.slopes[end].map(|slope| slope * step)));
            // Flicks are whole, and a third of them not always. The nearest stands for it, so
            // that nothing moves when `auto` gets handles.
            let t = if (t * to - third).abs() < 1.0 {
                third
            } else {
                (t * to).clamp(0.0, self.long)
            };
            let t = if end == 0 { t } else { self.long - t };
            (t, [0, 1, 2, 3].map(|i| self.ends[end][i] + v[i]))
        })
    }

    /// The four handles of the two curves that are the same as this one together and meet after so
    /// many flicks (de Casteljau). Each is as far from its key as in a file.
    fn halves(&self, after: f64) -> [(f64, Numbers); 4] {
        let [(t1, v1), (t2, v2)] = self.corners();
        let u = found(t1, t2, self.long, after);
        let handles = |[a, b, c, d]: Numbers| {
            let mix = |x: f64, y: f64| x + (y - x) * u;
            let [ab, bc, cd] = [mix(a, b), mix(b, c), mix(c, d)];
            let [abc, bcd] = [mix(ab, bc), mix(bc, cd)];
            let middle = mix(abc, bcd);
            [ab - a, abc - middle, bcd - middle, cd - d]
        };
        let t = handles([0.0, t1, t2, self.long]);
        let v = [0, 1, 2, 3].map(|i| handles([self.ends[0][i], v1[i], v2[i], self.ends[1][i]]));
        [0, 1, 2, 3].map(|end| (t[end], v.map(|all| all[end])))
    }

    /// On a Bezier curve through time and value.
    fn free(&self, after: f64) -> Numbers {
        let [(t1, v1), (t2, v2)] = self.corners();
        let u = found(t1, t2, self.long, after);
        // From the first value on, so that what stays the same does so to the last bit.
        [0, 1, 2, 3].map(|i| {
            let a = self.ends[0][i];
            a + curve([0.0, v1[i] - a, v2[i] - a, self.ends[1][i] - a], u)
        })
    }
}

fn curve([a, b, c, d]: Numbers, u: f64) -> f64 {
    let v = 1.0 - u;
    a * (v * v * v) + b * (3.0 * u * v * v) + c * (3.0 * u * u * v) + d * (u * u * u)
}

/// How far on the curve a moment is. Both handles are between the ends, so time never goes
/// back on it, and this can be found by halving.
fn found(t1: f64, t2: f64, long: f64, after: f64) -> f64 {
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..60 {
        let middle = (low + high) / 2.0;
        if curve([0.0, t1, t2, long], middle) < after {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

/// The keys that count: each comes later than the one before.
pub(crate) fn in_turn<T>(keys: &[Key<T>]) -> Vec<&Key<T>> {
    let mut all: Vec<&Key<T>> = Vec::new();
    for key in keys {
        if all.last().is_none_or(|last| key.t > last.t) {
            all.push(key);
        }
    }
    all
}

/// The few keys around `time` that decide what is there, and the number of the last one of them
/// that is not later. `None` when all are.
fn near<T>(keys: &[Key<T>], time: Time, sorted: bool) -> (Vec<&Key<T>>, Option<usize>) {
    let mut all = Vec::new();
    if !sorted {
        all = in_turn(keys);
        let after = all.partition_point(|key| key.t <= time);
        return (all, after.checked_sub(1));
    }
    let after = keys.partition_point(|key| key.t <= time);
    let first = after.saturating_sub(2);
    all.extend(keys[first..keys.len().min(after + 2)].iter());
    (all, after.checked_sub(1).map(|at| at - first))
}

/// What a value with these keys is at `time`, as a file has it. Before the first key it is as
/// there, and after the last one too. `sorted` is whether each key is known to come later than the
/// one before. Otherwise those that do not are left out. `None` when there are no keys.
#[must_use]
pub fn keys_at<T: Field>(keys: &[Key<T>], keyed: Keyed, time: Time, sorted: bool) -> Option<Json> {
    Some(match goes(keys, keyed, time, sorted, &Reads::ANY)? {
        Goes::Stays(v) => v.write(),
        Goes::On(all, nits) => written(keyed, all, nits),
    })
}

/// The same for keys that are numbers.
#[must_use]
pub(crate) fn number_at(keys: &[Key<f64>], time: Time, sorted: bool) -> Option<f64> {
    let is = match goes(keys, Keyed::Number, time, sorted, &PLAIN)? {
        Goes::Stays(v) => *v,
        Goes::On(all, _) => all[0],
    };
    Some(alone(is)?[0])
}

/// What it is at a moment: what a key says, or something between two of them, and whether that
/// says how bright it is.
enum Goes<'a, T> {
    Stays(&'a T),
    On(Numbers, bool),
}

fn goes<'a, T>(
    keys: &'a [Key<T>],
    keyed: Keyed,
    time: Time,
    sorted: bool,
    reads: &Reads<T>,
) -> Option<Goes<'a, T>> {
    let (keys, at) = near(keys, time, sorted);
    let at = at.unwrap_or_default();
    let from = *keys.get(at)?;
    if time <= from.t || at + 1 == keys.len() || from.shape == "step" {
        return Some(Goes::Stays(&from.v));
    }
    if from.shape == "jump" {
        return Some(Goes::Stays(&keys[at + 1].v));
    }
    let Some(part) = Part::read(&keys, at, keyed, reads) else {
        return Some(Goes::Stays(&from.v));
    };
    let after = seconds(from.t, time) * FLICKS_PER_SECOND as f64;
    Some(Goes::On(part.at(after), part.nits))
}

/// A value with keys for whoever asks for many of its moments: they are read only once.
pub struct ValueLine {
    keyed: Keyed,
    keys: Vec<Key<Numbers>>,
}

/// They are numbers already.
const READ: Reads<Numbers> = Reads {
    value: |_, v| Some(*v),
    away: |_, v| Some(*v),
    nits: |_| false,
};

impl ValueLine {
    /// `None` when one of them is another sort of value.
    #[must_use]
    pub fn of(keys: &[Key<Json>], keyed: Keyed) -> Option<Self> {
        let read = |json: &Json| match (keyed, &json.is) {
            (Keyed::Switch, Is::Bool(on)) => Some([f64::from(u8::from(*on)), 0.0, 0.0, 0.0]),
            _ => numbers(keyed, json),
        };
        let handle = |handle: &Option<Handle<Json>>| {
            let handle = handle.as_ref()?;
            Some(Handle {
                t: handle.t,
                v: away(keyed, &handle.v)?,
                ..Handle::default()
            })
        };
        let keys = in_turn(keys).into_iter().map(|key| {
            Some(Key {
                t: key.t,
                v: read(&key.v)?,
                shape: key.shape.clone(),
                r#in: handle(&key.r#in),
                out: handle(&key.out),
                ..Key::default()
            })
        });
        let keys = keys
            .collect::<Option<Vec<_>>>()
            .filter(|is| !is.is_empty())?;
        Some(Self { keyed, keys })
    }

    /// The numbers of the value at a moment, and 0 for those that it does not have. A color is in
    /// ACEScg, and yes is 1.
    #[must_use]
    pub fn at(&self, time: Time) -> [f64; 4] {
        match goes(&self.keys, self.keyed, time, true, &READ) {
            Some(Goes::Stays(v)) => *v,
            Some(Goes::On(all, _)) => all,
            None => Numbers::default(),
        }
    }
}

/// The handles between a key and the next one with which `free` goes where these keys go now: the
/// one out of the key `at` and the one into the next. After `step` and `jump` they go where `auto` does.
#[must_use]
pub fn handles_as_now(keys: &[Key<Json>], keyed: Keyed, at: usize) -> Option<[Handle<Json>; 2]> {
    let all = in_turn(keys);
    let at = all
        .iter()
        .position(|key| std::ptr::eq(*key, &raw const keys[at]))?;
    let mut part = Part::of(&all, at, keyed)?;
    let whole = part.long / FLICKS_PER_SECOND as f64;
    if part.way == Way::Line {
        let even = [0, 1, 2, 3].map(|i| (part.ends[1][i] - part.ends[0][i]) / whole);
        part.slopes = [even; 2];
    }
    if part.way != Way::Free {
        part.handles = [None, None];
    }
    let corners = part.corners();
    Some([0, 1].map(|end| {
        let (t, v) = corners[end];
        let t = if end == 0 { t } else { t - part.long };
        let away = [0, 1, 2, 3].map(|i| v[i] - part.ends[end][i]);
        Handle {
            t: Time::from_flicks(t.round() as i64),
            v: written(keyed, away, part.nits),
            ..Handle::default()
        }
    }))
}

/// What goes by itself looks at the keys around it. From these keys on it gets handles that say the
/// same.
pub(crate) fn as_they_go(keys: &mut [Key<Json>], keyed: Keyed, which: RangeInclusive<usize>) {
    for at in which {
        let goes_on =
            |shape: &str| at + 1 < keys.len() && !["line", "step", "jump"].contains(&shape);
        if !keys.get(at).is_some_and(|key| goes_on(&key.shape)) {
            continue;
        }
        if let Some([out, into]) = handles_as_now(keys, keyed, at) {
            keys[at].shape = "free".into();
            (keys[at].out, keys[at + 1].r#in) = (Some(out), Some(into));
        }
    }
}

/// Puts a key at `t`, unless there is one no more than `near` flicks away, and gives its number.
/// The value stays what it is at every moment, also when all before or all after this key goes away
/// then.
pub fn cut(keys: &mut Vec<Key<Json>>, keyed: Keyed, t: Time, near: u64) -> usize {
    *keys = in_turn(keys).into_iter().cloned().collect();
    let there = |key: &Key<Json>| key.t.flicks().abs_diff(t.flicks()) <= near;
    let there = keys.iter().position(there);
    let after = there.unwrap_or_else(|| keys.partition_point(|key| key.t < t));
    let ends = after + usize::from(there.is_none());
    as_they_go(keys, keyed, after.saturating_sub(2)..=ends);
    if there.is_some() {
        return after;
    }
    let mut new = Key {
        t,
        v: keys_at(keys, keyed, t, true).unwrap_or_default(),
        shape: "line".into(),
        ..Key::default()
    };
    if after == keys.len() {
        // Behind the last one it stays the same.
        if let Some(last) = keys.last_mut() {
            last.shape = "line".into();
        }
    } else if after > 0 {
        let before = after - 1;
        new.shape.clone_from(&keys[before].shape);
        let part = Part::of(&keys.iter().collect::<Vec<_>>(), before, keyed);
        if let Some(part) = part.filter(|part| part.way == Way::Free) {
            let halves = part.halves(seconds(keys[before].t, t) * FLICKS_PER_SECOND as f64);
            let [out, to, from, into] = halves.map(|(t, v)| {
                Some(Handle {
                    t: Time::from_flicks(t.round() as i64),
                    v: written(keyed, v, part.nits),
                    ..Handle::default()
                })
            });
            (keys[before].out, new.r#in) = (out, to);
            (new.out, keys[after].r#in) = (from, into);
        }
    }
    keys.insert(after, new);
    after
}

/// The same as [`value_at`] for a number.
pub(crate) fn amount_at(value: &Value<f64>, time: Time) -> Option<f64> {
    match value {
        Value::Fixed(value) => Some(*value),
        Value::Keys(Keys { keys, .. }) => number_at(keys, time, false),
        _ => None,
    }
}

/// The value at `time`, when it is written down or made of keys.
#[inline]
#[must_use]
pub fn value_at<T: Field + Default + Clone>(value: &Value<T>, time: Time) -> Option<T> {
    match value {
        Value::Fixed(value) => Some(value.clone()),
        Value::Keys(Keys { keys, .. }) => {
            let keyed = T::default().keyed()?;
            keys_at(keys, keyed, time, false)?.to().ok()
        }
        _ => None,
    }
}

/// The same for a value of a surface.
pub(crate) fn surface_value(known: &Property, value: &Value<Json>, time: Time) -> Option<Json> {
    match value {
        Value::Fixed(value) => Some(value.clone()),
        Value::Keys(Keys { keys, .. }) => keys_at(keys, known.keyed()?, time, false),
        _ => None,
    }
}

/// The numbers in a value of this sort, or in how far a `handle` is from its key. `None` when it
/// is another sort of value, and for yes and no.
#[must_use]
pub fn numbers_of(keyed: Keyed, json: &Json, handle: bool) -> Option<Vec<f64>> {
    let read = if handle { away } else { numbers };
    let count = match keyed {
        Keyed::Numbers(count) => count,
        Keyed::Color => 4,
        _ => 1,
    };
    Some(read(keyed, json)?[..count].to_vec())
}

/// Whether everything that a key says can be read here, also how far its handles are.
#[must_use]
pub fn is_read(keyed: Keyed, key: &Key<Json>) -> bool {
    let read = |json: &Json, handle| match keyed {
        Keyed::Switch => matches!(json.is, Is::Bool(_)),
        _ => numbers_of(keyed, json, handle).is_some(),
    };
    let mut handles = [&key.r#in, &key.out].into_iter().flatten();
    read(&key.v, false) && handles.all(|handle| read(&handle.v, true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Dice;

    const MS: i64 = FLICKS_PER_SECOND / 1000;

    /// From two to eight keys, up to ten seconds apart, and some with the same value.
    fn some_keys(dice: &mut Dice, shape: &str) -> Vec<Key<Json>> {
        let (mut t, mut v) = (dice.below(9) as i64 * MS, 0.0);
        let keys = (0..2 + dice.below(7)).map(|_| {
            t += MS + dice.below((10_000 * MS) as u64) as i64;
            if dice.below(4) > 0 {
                v = (dice.part() * 2.0 - 1.0) * 1e6;
            }
            Key {
                t: Time::from_flicks(t),
                v: v.write(),
                shape: shape.into(),
                ..Key::default()
            }
        });
        keys.collect()
    }

    fn part(keys: &[Key<Json>], at: usize) -> Part {
        Part::of(&in_turn(keys), at, Keyed::Number).unwrap()
    }

    fn widest(keys: &[Key<Json>]) -> f64 {
        let all = keys.iter().map(|key| number(&key.v).unwrap());
        let [low, high] = all.fold([f64::MAX, f64::MIN], |[a, b], x| [a.min(x), b.max(x)]);
        high - low
    }

    #[test]
    fn what_goes_by_itself_never_goes_too_far() {
        let (mut dice, mut turns) = (Dice(1), 0);
        for _ in 0..10_000 {
            let keys = some_keys(&mut dice, "auto");
            for at in 0..keys.len() - 1 {
                let part = part(&keys, at);
                let [a, b] = part.ends.map(|end| end[0]);
                turns += i32::from(part.slopes[0][0] != 0.0);
                for n in 0..50 {
                    let is = part.at(part.long * f64::from(n) / 49.0)[0];
                    assert!((a.min(b)..=a.max(b)).contains(&is), "{a} {is} {b}");
                }
            }
        }
        assert!(turns > 5_000, "{turns}");
    }

    #[test]
    fn a_hand_never_sends_time_back_and_begins_where_the_curve_is() {
        let mut dice = Dice(2);
        for n in 0..10_000 {
            // Time is what it should be on the curve, wherever the handles are.
            let [t1, t2, long] = [0; 3].map(|_| dice.part());
            let (t1, t2) = (t1 * long, t2 * long);
            let x = |u| curve([0.0, t1, t2, long], u);
            let after = dice.part() * long;
            assert!((x(found(t1, t2, long, after)) - after).abs() < 1e-9);
            let row: Vec<_> = (0..20).map(|n| x(f64::from(n) / 19.0)).collect();
            assert!(
                row.windows(2).all(|two| two[1] - two[0] >= -1e-15),
                "{row:?}"
            );

            // Nothing moves when what went by itself or straight gets handles.
            let shape = if n % 2 == 0 { "auto" } else { "line" };
            let mut keys = some_keys(&mut dice, shape);
            let (at, width) = (dice.below(keys.len() as u64 - 1) as usize, widest(&keys));
            let before = part(&keys, at);
            let [out, into] = handles_as_now(&keys, Keyed::Number, at).unwrap();
            keys[at].shape = "free".into();
            if shape == "auto" {
                let after = before.long * dice.part();
                let far = part(&keys, at).at(after)[0] - before.at(after)[0];
                assert!(
                    far.abs() <= width * 1e-9,
                    "without handles: {far} of {width}"
                );
            }
            (keys[at].out, keys[at + 1].r#in) = (Some(out), Some(into));
            let now = part(&keys, at);
            for n in 0..10 {
                let after = now.long * f64::from(n) / 9.0;
                let far = now.at(after)[0] - before.at(after)[0];
                assert!(far.abs() <= width * 1e-9, "{shape}: {far} of {width}");
            }
        }
    }

    #[test]
    fn a_number_is_the_same_to_the_last_bit_with_and_without_a_text_of_it() {
        let (mut dice, mut same) = (Dice(3), 0);
        for _ in 0..3_000 {
            let mut keys = Vec::new();
            for key in some_keys(&mut dice, "auto") {
                let shapes = ["auto", "line", "step", "jump", "free", "free", "free"];
                let mut handle = || {
                    let t = Time::from_flicks(dice.below((9_000 * MS) as u64) as i64);
                    let v = [dice.part() * 1e3, -0.0, f64::INFINITY, 0.1][dice.below(4) as usize];
                    let handle = Handle {
                        t,
                        v,
                        ..Handle::default()
                    };
                    (dice.below(2) == 0).then_some(handle)
                };
                let [into, out] = [handle(), handle()];
                let all = [number(&key.v).unwrap(), -0.0, 1.0 / 3.0, f64::NAN];
                keys.push(Key {
                    t: key.t,
                    v: all[dice.below(8).saturating_sub(4) as usize],
                    r#in: into,
                    out,
                    shape: shapes[dice.below(7) as usize].into(),
                    ..Key::default()
                });
            }
            for _ in 0..20 {
                let t = Time::from_flicks(dice.below((80_000 * MS) as u64) as i64);
                let sorted = dice.below(2) == 0;
                let text = keys_at(&keys, Keyed::Number, t, sorted).unwrap();
                let (text, is) = (number(&text), number_at(&keys, t, sorted));
                assert_eq!(
                    text.map(f64::to_bits),
                    is.map(f64::to_bits),
                    "{keys:?} at {t:?}"
                );
                same += usize::from(is.is_some());
            }
        }
        assert!(same > 30_000, "{same}");
    }

    #[test]
    fn what_jumps_is_the_next_one_right_after_its_own_moment() {
        let key = |t, v: Json, shape: &str| Key {
            t: Time::from_flicks(t),
            v,
            shape: shape.into(),
            ..Key::default()
        };
        let numbers = [
            (0, 1.0, "jump"),
            (10, 3.0, "jump"),
            (20, 5.0, "step"),
            (30, 7.0, "jump"),
        ];
        let numbers = numbers.map(|(t, v, shape)| key(t, v.write(), shape));
        let switch = [
            (0, true, "jump"),
            (10, false, "jump"),
            (20, true, "step"),
            (30, false, "auto"),
        ];
        let switch = switch.map(|(t, v, shape)| key(t, v.write(), shape));
        for (t, v, on) in [
            (-5, 1.0, true),
            (0, 1.0, true),
            (1, 3.0, false),
            (9, 3.0, false),
            (10, 3.0, false),
            (11, 5.0, true),
            (20, 5.0, true),
            (25, 5.0, true),
            (30, 7.0, false),
            (31, 7.0, false),
        ] {
            let time = Time::from_flicks(t);
            for sorted in [false, true] {
                let is = keys_at(&numbers, Keyed::Number, time, sorted).unwrap();
                assert_eq!(is, v.write(), "{t}");
                let is = keys_at(&switch, Keyed::Switch, time, sorted).unwrap();
                assert_eq!(is, on.write(), "{t}");
            }
        }
        // Wherever it is cut, it is the same, also when all before that or all after it is gone.
        for (keys, keyed) in [(numbers, Keyed::Number), (switch, Keyed::Switch)] {
            let is = |keys: &[Key<Json>], t| keys_at(keys, keyed, Time::from_flicks(t), true);
            for at in -2..34 {
                let mut new = keys.to_vec();
                let n = cut(&mut new, keyed, Time::from_flicks(at), 0);
                for t in -5..40 {
                    let was = is(&keys, t);
                    assert_eq!(is(&new, t), was, "{at} {t}");
                    if t <= at {
                        assert_eq!(is(&new[..=n], t), was, "until {at}: {t}");
                    }
                    if t >= at {
                        assert_eq!(is(&new[n..], t), was, "from {at}: {t}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_key_says_exactly_what_it_is_and_one_that_comes_too_early_nothing() {
        let color = |space: &str, v: &str| {
            Json::read(&format!(r#"{{"space":"{space}","v":{v}}}"#), 1).unwrap()
        };
        let key = |t, v: &Json| Key {
            t: Time::from_flicks(t),
            v: v.clone(),
            shape: "line".into(),
            ..Key::default()
        };
        let (black, white) = (color("srgb", "[0,0,0]"), color("p3", "[1,1,1]"));
        let keys = [key(10, &black), key(5, &white), key(110, &white)];
        let at = |t, sorted| keys_at(&keys, Keyed::Color, Time::from_flicks(t), sorted).unwrap();
        for (t, is) in [(-9, &black), (10, &black), (110, &white), (900, &white)] {
            assert_eq!(at(t, false), *is);
        }
        // Light is mixed, so the middle is brighter than a half of the numbers of a screen.
        let middle = Color::of(&at(60, false)).unwrap();
        assert_eq!(middle.space, kino_math::color::Space::Acescg);
        let far = middle.v.map(|x| (x - 0.5).abs());
        assert!(far.iter().all(|x| *x < 1e-6), "{:?}", middle.v);
        // Another sort of value waits, and so does yes.
        let odd = [key(0, &true.write()), key(10, &0.5.write())];
        for keyed in [Keyed::Switch, Keyed::Number] {
            let is = keys_at(&odd, keyed, Time::from_flicks(9), true);
            assert_eq!(is, Some(true.write()));
        }
        assert_eq!(
            keys_at::<Json>(&[], Keyed::Number, Time::default(), true),
            None
        );
    }
}
