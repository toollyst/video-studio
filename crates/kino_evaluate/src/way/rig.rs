//! What a camera stands on, one level on the other: a dolly, an arm, a head, the hand that holds
//! it, and what somebody put right at the end.
//!
//! A level that says nothing at a moment is not calculated at all, so without it everything is
//! what it was, to the last bit.

use std::f64::consts::TAU;

use kino_document::{During, Focus, Rig, RigPart};
use kino_frame::Camera;
use kino_math::{FLICKS_PER_SECOND, Time, add, atan2, cos, length, sin, sqrt, subtract};

use crate::frame::times;
use crate::layers::keys::value_at;
use crate::layers::stack::{Laid, tells};
use crate::way::facing::{Axes, STEEP};
use crate::way::path::SAME;

/// What a part of a level can do.
#[derive(Debug)]
pub struct RigKind {
    /// Which of [`Rig::LEVELS`] it is for.
    pub level: &'static str,
    /// What `kind` says.
    pub name: &'static str,
    /// The numbers it reads, and what each is when nobody says it.
    pub values: &'static [(&'static str, f64)],
    /// What else it reads: `p`, `at` and `seed`.
    pub reads: &'static [&'static str],
}

const TURNS: &[(&str, f64)] = &[("pan", 0.0), ("tilt", 0.0), ("roll", 0.0)];
const ARM: &[(&str, f64)] = &[("length", 0.0), ("raise", 0.0), ("swing", 0.0)];
const SHAKES: &[(&str, f64)] = &[("size", 0.0), ("roll", 0.0), ("speed", 1.0)];

/// All of them. The first of a level is the usual one.
pub const RIG_KINDS: [RigKind; 7] = [
    kind("base", "path", &[], &[]),
    kind("base", "stay", &[], &["p"]),
    kind("arm", "arm", ARM, &[]),
    kind("head", "turn", TURNS, &[]),
    kind("head", "look", TURNS, &["at"]),
    kind("hand", "shake", SHAKES, &["seed"]),
    kind("fix", "add", TURNS, &["p"]),
];

const fn kind(
    level: &'static str,
    name: &'static str,
    values: &'static [(&'static str, f64)],
    reads: &'static [&'static str],
) -> RigKind {
    RigKind {
        level,
        name,
        values,
        reads,
    }
}

fn known(level: &str, name: &str) -> Option<&'static RigKind> {
    RIG_KINDS
        .iter()
        .find(|kind| (kind.level, kind.name) == (level, name))
}

/// Three numbers of a part, as they are written or as usual.
fn read(level: &str, part: &RigPart) -> [f64; 3] {
    let values = known(level, &part.kind).map_or(&[][..], |kind| kind.values);
    let mut all = [0.0; 3];
    for (is, (name, usual)) in all.iter_mut().zip(values) {
        *is = part.values.get(*name).copied().unwrap_or(*usual);
    }
    all
}

/// From when until when each of these is so, and how long it takes to come in. One without an end
/// goes on for as long as there is time.
fn ranges(all: &[RigPart]) -> Vec<(Option<[Time; 2]>, Time)> {
    let never = Time::from_flicks(i64::MAX);
    let range = |is: During| [is.from, is.end.unwrap_or(never)];
    let all = all.iter();
    all.map(|part| (part.range.map(range), part.blend))
        .collect()
}

/// From 0 to 1, and at both ends neither the speed nor how that changes makes a jump.
fn smooth(u: f64) -> f64 {
    let u = u.clamp(0.0, 1.0);
    u * u * u * (u * (6.0 * u - 15.0) + 10.0)
}

/// How much each of these counts at `time`, from 0 to 1. One that ends while a later one goes
/// on waits until that one covers it.
pub(crate) fn weights(all: &[(Option<[Time; 2]>, Time)], time: Time) -> Vec<f64> {
    let long = |range: Option<[Time; 2]>, blend: Time| {
        let [from, end] = range?.map(Time::flicks);
        let blend = blend.flicks().clamp(0, end.saturating_sub(from).max(0));
        Some((from, end, blend))
    };
    let t = time.flicks();
    let since = |from: i64, blend: i64| match t.saturating_sub(from) {
        past if past < 0 => 0.0,
        past if past >= blend => 1.0,
        past => smooth(past as f64 / blend as f64),
    };
    let each = all.iter().enumerate().map(|(n, (range, blend))| {
        let Some((from, end, blend)) = long(*range, *blend) else {
            return 1.0;
        };
        let later = all[n + 1..]
            .iter()
            .filter_map(|(range, blend)| long(*range, *blend));
        let later = later.filter(|(next, until, _)| *next <= end && end < *until);
        let covered = later.map(|(next, _, blend)| next.saturating_add(blend));
        let leaves = covered.fold(end, i64::max);
        if from >= end {
            0.0
        } else {
            since(from, blend) * (1.0 - since(leaves, blend))
        }
    });
    each.collect()
}

/// How much is seen of each when every one covers what is before it, and of what is below all.
fn seen(weights: &[f64]) -> (Vec<f64>, f64) {
    let mut left = 1.0;
    let all = weights.iter().rev().map(|w| {
        let is = w * left;
        left *= 1.0 - w;
        is
    });
    let mut all: Vec<f64> = all.collect();
    all.reverse();
    (all, left)
}

/// The sum of so much of each. All of one is that one, to the last bit.
fn mixed<'a>(all: impl Iterator<Item = (f64, [f64; 3])> + 'a) -> [f64; 3] {
    all.fold([0.0; 3], |sum, (much, is)| add(sum, is.map(|x| x * much)))
}

/// The nearer way around to an angle that is so far away.
fn nearest(angle: f64) -> f64 {
    angle - (angle / TAU).round() * TAU
}

/// A turn of a camera as it is read from its tripod: to the left, up, and around where it looks,
/// in radians. Straight up or down there is no telling the first from the last, and it all counts
/// as the first.
pub(crate) fn angles([x, y, z]: Axes) -> [f64; 3] {
    let level = sqrt(z[0] * z[0] + z[2] * z[2]);
    let tilt = atan2(-z[1], level);
    if level < STEEP {
        return [atan2(-x[2], x[0]), tilt, 0.0];
    }
    [atan2(z[0], z[2]), tilt, atan2(x[1], y[1])]
}

/// The turn that is read like this.
fn turned([pan, tilt, roll]: [f64; 3]) -> Axes {
    let ([sp, cp], [st, ct], [sr, cr]) = (both(pan), both(tilt), both(roll));
    let first = [[cp, 0.0, -sp], [0.0, 1.0, 0.0], [sp, 0.0, cp]];
    let second = [[1.0, 0.0, 0.0], [0.0, ct, st], [0.0, -st, ct]];
    let third = [[cr, sr, 0.0], [-sr, cr, 0.0], [0.0, 0.0, 1.0]];
    times(&first, &times(&second, &third))
}

fn both(angle: f64) -> [f64; 2] {
    [sin(angle), cos(angle)]
}

/// The last step of SplitMix64: numbers next to each other become nothing alike.
fn stir(x: u64) -> u64 {
    let x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Where a hand is around one axis at a moment. On average it is 0, and as far from that as 1. It
/// is made of `waves`, as in a [`RigPart`], and follows from the time alone: random numbers with a curve between them (a uniform cubic
/// B-spline), whose speed and what changes that go on without a jump.
fn hand((seed, axis): (i64, u64), waves: &[[f64; 2]], speed: f64, time: Time) -> f64 {
    let (mut sum, mut much) = (0.0, 0.0);
    for (n, [rate, part]) in waves.iter().enumerate() {
        let step = (FLICKS_PER_SECOND as f64 / (rate * speed)).round();
        let step = (step as i64).max(1);
        let (at, rest) = (
            time.flicks().div_euclid(step),
            time.flicks().rem_euclid(step),
        );
        let (n, more) = (n as u64 % 8, n as u64 / 8);
        let which = stir(stir(seed as u64).wrapping_add(axis * 8 + n + 1));
        let which = if more > 0 { stir(which ^ more) } else { which };
        let random = |by: i64| {
            let is = stir(which.wrapping_add(at.wrapping_add(by) as u64)) >> 11;
            is as f64 / (1_u64 << 52) as f64 - 1.0
        };
        let u = rest as f64 / step as f64;
        let v = 1.0 - u;
        let curve = v * v * v * random(-1)
            + (3.0 * u * u * u - 6.0 * u * u + 4.0) * random(0)
            + (3.0 * v * v * v - 6.0 * v * v + 4.0) * random(1)
            + u * u * u * random(2);
        sum += part * curve / 6.0;
        much += part * part;
    }
    // A random number is 1/3 away, squared, and 151/315 of that is left on the curve.
    sum / sqrt(much * 151.0 / 945.0)
}

/// What a camera stands on, in the uppermost layer that says so.
#[derive(Clone, Copy)]
pub(crate) struct Stand<'a> {
    rig: &'a Rig,
    /// How much of its layer counts.
    w: f64,
    /// How many of the levels are looked at, from below.
    levels: usize,
}

/// The parts of a level that count at a moment, by their numbers, and how much.
type Parts<'a> = Vec<(usize, &'a RigPart, f64)>;

/// So much of the way.
fn toward(from: [f64; 3], to: [f64; 3], w: f64) -> [f64; 3] {
    match w {
        1.0 => to,
        _ => [0, 1, 2].map(|i| from[i] + w * (to[i] - from[i])),
    }
}

impl<'a> Stand<'a> {
    pub fn of(stack: &[Laid<'a>], levels: usize) -> Option<Self> {
        let all = stack.iter().rev().filter(|laid| tells(laid.layer, "rig"));
        let mut all = all.filter_map(|laid| Some((laid.layer.rig.as_ref()?, laid.w)));
        all.next().map(|(rig, w)| Self { rig, w, levels })
    }

    /// The parts of this level that somebody here can calculate. Each covers those before it.
    fn all(&self, level: usize, time: Time) -> Parts<'a> {
        let name = Rig::LEVELS[level];
        if level >= self.levels || !self.rig.is_on(name) {
            return Vec::new();
        }
        let all = self.rig.levels().nth(level).map_or(&[][..], |(_, all)| all);
        let all = all.iter().enumerate().zip(weights(&ranges(all), time));
        let all = all.map(|((n, part), w)| (n, part, w));
        all.filter(|(_, part, w)| *w != 0.0 && wrong(name, part).is_none())
            .collect()
    }

    /// The same with how much is seen of each in the end.
    fn parts(&self, level: usize, time: Time) -> Parts<'a> {
        let all = covering(self.all(level, time)).into_iter();
        all.map(|(n, part, much)| (n, part, much * self.w))
            .collect()
    }

    /// The same if all of its layer counted. What a part says is written like that.
    pub fn whole(self) -> Self {
        Self { w: 1.0, ..self }
    }

    /// How much is left of its path.
    pub fn path(&self) -> f64 {
        if self.rig.is_on("base") {
            1.0
        } else {
            1.0 - self.w
        }
    }

    /// Where it is, before and after it was put right, when it would be at `lies` without this
    /// and at `stands` without its path. `None` when that says nothing about where it is.
    pub fn place(
        &self,
        lies: [f64; 3],
        stands: &dyn Fn() -> Result<[f64; 3], String>,
        time: Time,
    ) -> Result<Option<[[f64; 3]; 2]>, String> {
        let mut says = !self.rig.is_on("base");
        let mut eye = if says { stands()? } else { lies };
        for (_, part, w) in self.all(0, time) {
            says |= part.kind == "stay";
            eye = toward(eye, part.p.unwrap_or(lies), w);
        }
        eye = toward(lies, eye, self.w);
        let arms = self.parts(1, time);
        if !arms.is_empty() {
            says = true;
            // An arm that comes in only grows: it points where it will from the beginning.
            let all: f64 = arms.iter().map(|(.., much)| much).sum();
            let is = mixed(
                arms.iter()
                    .map(|(_, part, much)| (*much, read("arm", part))),
            );
            let ([ss, cs], [sr, cr]) = (
                both((is[2] / all).to_radians()),
                both((is[1] / all).to_radians()),
            );
            eye = add(eye, [-ss * cr, sr, -cs * cr].map(|x| x * is[0]));
        }
        let fixed = self.parts(4, time);
        let fixed: Vec<_> = fixed
            .iter()
            .filter_map(|(_, part, much)| Some((*much, part.p?)))
            .collect();
        if !says && fixed.is_empty() {
            return Ok(None);
        }
        Ok(Some([eye, add(eye, mixed(fixed.into_iter()))]))
    }

    /// How the head turns what would look like `below`. `aim` says for a part where from the
    /// camera its target is.
    pub fn head(
        &self,
        below: Axes,
        time: Time,
        mut aim: impl FnMut(usize, &RigPart) -> Option<[f64; 3]>,
    ) -> Axes {
        let own = angles(below);
        let (mut base, mut more, mut says) = (own, [0.0; 3], false);
        for (n, part, w) in self.all(2, time) {
            let mut to = own;
            if part.kind == "look" {
                let Some(way) = aim(n, part) else { continue };
                let (level, far) = (sqrt(way[0] * way[0] + way[2] * way[2]), length(way));
                if far >= SAME {
                    to = [own[0], atan2(way[1], level), 0.0];
                    if level >= STEEP * far {
                        to[0] = atan2(-way[0], -way[2]);
                    }
                }
            }
            says = true;
            let (off, adds) = (subtract(to, base), read("head", part).map(f64::to_radians));
            if w == 1.0 {
                (base, more) = (to, adds);
                continue;
            }
            // A tripod turns the nearer way and stays level, and what is said in numbers can be
            // several times around.
            let off = [nearest(off[0]), off[1], nearest(off[2])];
            base = add(base, off.map(|x| x * w));
            more = toward(more, adds, w);
        }
        if self.w != 1.0 {
            let off = subtract(base, own);
            base = add(
                own,
                [nearest(off[0]), off[1], nearest(off[2])].map(|x| x * self.w),
            );
            more = more.map(|x| x * self.w);
        }
        if says { turned(add(base, more)) } else { below }
    }

    /// How much the hand turns it, and then what puts that right. What the hand does is said as a
    /// part of the picture, so that every lens shows it as large.
    pub fn hand(&self, turn: Axes, time: Time, lens: impl Fn() -> Option<Camera>) -> Axes {
        let mut turn = turn;
        let hands = self.parts(3, time);
        let lens = (!hands.is_empty()).then(lens).flatten();
        if let Some(lens) = lens {
            let each = hands.iter().map(|(_, part, much)| {
                let [size, roll, speed] = read("hand", part);
                let at = |axis| hand((part.seed, axis), part.hand(), speed, time);
                // From one end of what is seen most of the time to the other it is 4 times as far.
                (much / 4.0, [size * at(0), size * at(1), roll * at(2)])
            });
            let [x, y, roll] = mixed(each);
            let [pan, tilt] = [x, y].map(|part| lens.turn_of(part));
            turn = times(&turn, &turned([pan, tilt, roll.to_radians()]));
        }
        let fixed = self.parts(4, time);
        if !fixed.is_empty() {
            let is = mixed(
                fixed
                    .iter()
                    .map(|(_, part, much)| (*much, read("fix", part))),
            );
            turn = times(&turn, &turned(is.map(f64::to_radians)));
        }
        turn
    }

    /// What of it does nothing, whenever that is.
    pub fn say(&self, say: &mut Vec<String>) {
        for (level, all) in self.rig.levels() {
            for (n, part) in all.iter().enumerate() {
                if let Some(why) = wrong(level, part).or_else(|| unknown(level, part)) {
                    say.push(format!("part {} of its {level}: {why}", n + 1));
                }
            }
        }
        for off in self
            .rig
            .off
            .iter()
            .filter(|off| !Rig::LEVELS.contains(&off.as_str()))
        {
            say.push(format!("\"{off}\" is nothing that it stands on"));
        }
    }
}

fn covering<T>(all: Vec<(usize, T, f64)>) -> Vec<(usize, T, f64)> {
    let much = seen(&all.iter().map(|(.., w)| *w).collect::<Vec<_>>()).0;
    let all = all.into_iter().zip(much);
    all.map(|((n, part, _), much)| (n, part, much))
        .filter(|(.., much)| *much != 0.0)
        .collect()
}

/// Why nothing comes of a part.
fn wrong(level: &str, part: &RigPart) -> Option<String> {
    let kind = &part.kind;
    if known(level, kind).is_none() {
        return Some(match (level, kind.as_str()) {
            ("hand", "lag") => "coming too late is not calculated yet".into(),
            _ => format!("nobody here knows \"{kind}\""),
        });
    }
    let why = match kind.as_str() {
        "stay" if part.p.is_none() => "it does not say where",
        "look" if part.at.is_none() => "it does not say where to look",
        "shake" if read(level, part)[2] <= 0.0 => "its \"speed\" has to be more than 0",
        "shake" if part.waves.iter().flatten().any(|x| *x <= 0.0) => {
            "its \"waves\" have to be more than 0"
        }
        _ => return None,
    };
    Some(why.into())
}

/// A number that nobody reads.
fn unknown(level: &str, part: &RigPart) -> Option<String> {
    let values = known(level, &part.kind)?.values;
    let mut names = part.values.keys();
    let name = names.find(|name| values.iter().all(|(is, _)| is != name))?;
    Some(format!("\"{name}\" is nothing that it reads"))
}

/// One level at a moment.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub struct LevelNow {
    pub level: &'static str,
    pub on: bool,
    /// Whether it does something now.
    pub counts: bool,
    /// Why it does not.
    pub why: Option<String>,
    /// How much of each of its parts counts, from 0 to 1.
    pub weights: Vec<f64>,
    /// Where the camera is with this level and all below it.
    pub p: [f64; 3],
    /// How far it is turned to the left, up, and around where it looks, in degrees.
    pub turn: [f64; 3],
}

/// The levels of a rig at a moment. `held` is why none of them counts.
pub(crate) fn levels_now(rig: &Rig, time: Time, held: Option<&str>) -> Vec<LevelNow> {
    let each = rig.levels().map(|(level, all)| {
        let (weights, on) = (weights(&ranges(all), time), rig.is_on(level));
        let now = || {
            all.iter()
                .zip(&weights)
                .filter(|(_, w)| **w != 0.0)
                .map(|(part, _)| part)
        };
        let why = match held {
            _ if !on => Some("it is off".into()),
            Some(why) if !all.is_empty() => Some(why.into()),
            // Without a part it goes where its path does.
            _ if all.is_empty() && level == "base" => None,
            _ if all.is_empty() => Some("nothing is said about it".into()),
            _ if now().next().is_none() && level != "base" => Some("nothing of it is now".into()),
            _ if now().all(|part| wrong(level, part).is_some()) => {
                now().find_map(|part| wrong(level, part))
            }
            _ => None,
        };
        let (counts, p, turn) = (why.is_none(), [0.0; 3], [0.0; 3]);
        LevelNow {
            level,
            on,
            counts,
            why,
            weights,
            p,
            turn,
        }
    });
    each.collect()
}

/// How much each of them counts at a moment of its own time. It is always sharp somewhere: before
/// the first part as in that, and between two as in the one before.
#[must_use]
pub fn focus_weights(all: &[Focus], time: Time) -> Vec<f64> {
    let never = Time::from_flicks(i64::MAX);
    let range = |part: &Focus| [part.range.from, part.range.end.unwrap_or(never)];
    let ranges = all.iter().map(|part| (Some(range(part)), part.blend));
    let mut weights = weights(&ranges.collect::<Vec<_>>(), time);
    if weights.iter().all(|w| *w == 0.0) {
        let began = |n: &usize| all[*n].range.from <= time;
        let last = (0..all.len()).filter(began);
        let last = last.max_by_key(|n| (all[*n].range.end.unwrap_or(never), *n));
        let first = (0..all.len()).min_by_key(|n| (all[*n].range.from, *n));
        if let Some(n) = last.or(first) {
            weights[n] = 1.0;
        }
    }
    weights
}

/// How far away it is sharp, in metres. `on` says where a target is, seen along the way that the
/// camera looks, or why nobody knows. From one to another it goes evenly in 1 / distance, which is
/// how a lens turns and how wide the circles are that it makes: in metres nearly all of the way to
/// something far away would be over at once. `nearest` is as close as this lens gets.
pub(crate) fn focus(
    all: &[Focus],
    time: Time,
    nearest: f64,
    on: impl Fn(&Focus) -> (Option<f64>, Option<String>),
    say: &mut Vec<String>,
) -> Option<f64> {
    let mut found = Vec::new();
    for (n, (part, w)) in all.iter().zip(focus_weights(all, time)).enumerate() {
        if w == 0.0 {
            continue;
        }
        let far = part.distance.as_ref().and_then(|far| value_at(far, time));
        let (far, why) = match (&part.target, far) {
            (Some(_), _) => on(part),
            (None, None) => (
                None,
                Some("it says neither on what nor how far away".into()),
            ),
            (None, far) => (far, None),
        };
        say.extend(why.map(|why| format!("part {} of its focus: {why}", n + 1)));
        let far = far.filter(|far| far.is_finite());
        found.extend(far.map(|far| (n, far, w)));
    }
    let first = found.first().map(|(_, far, _)| *far);
    let mut all = covering(found);
    all.retain(|(.., much)| *much != 0.0);
    if all.len() < 2 {
        return all.first().map(|(_, far, _)| *far).or(first);
    }
    let much: f64 = all.iter().map(|(.., much)| much).sum();
    let near = |(_, far, much): &(usize, f64, f64)| much / f64::max(*far, nearest);
    Some(much / all.iter().map(near).sum::<f64>())
}
