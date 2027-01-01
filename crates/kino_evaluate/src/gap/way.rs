//! Time put into a way, or taken out of it.

use std::ops::Range;

use kino_document::{Calc, Pace, Point, PointId};
use kino_math::{Time, length, split, subtract};

use super::{BRIEF, Comes, Gap, far, later};
use crate::way::legs::legs_of;
use crate::way::progress::progress;
use crate::way::{corner_of, curves_of, handles_of, parts, place_in_path, rests, stops, timed};

/// Gives these points handles made by hand.
fn free(points: &mut [Point], which: Range<usize>, [into, out]: [[f64; 3]; 2]) {
    for point in &mut points[which] {
        point.shape = "free".into();
        (point.r#in, point.out) = (Some(into), Some(out));
    }
}

/// The way through these points is written down as it is now.
fn as_bent(points: &mut [Point], which: impl IntoIterator<Item = usize>) {
    let handles = handles_of(points);
    for at in which {
        free(points, corner_of(points, at), handles[at]);
    }
}

/// How fast it comes to these points and goes on is written down as it is now, so that nothing
/// beside them changes it. What somebody said may be more than it can be. That only counts for
/// `every`.
fn as_fast(calc: &Calc, points: &mut [Point], which: impl IntoIterator<Item = usize>, every: bool) {
    let passed = legs_of(calc, points).points;
    let all = timed(points);
    let ends = [all.first(), all.last()].map(|end| end.map(|(at, _)| *at));
    for at in which {
        let [arrives, leaves] = passed[at].speeds;
        let point = &mut points[at];
        let both = [(&mut point.arrive, arrives), (&mut point.leave, leaves)];
        for ((pace, speed), end) in both.into_iter().zip(ends) {
            // Nobody comes to the first one, and from the last one nobody goes on.
            let is_said = match pace {
                Pace::Speed(_) => !every,
                Pace::Word(word) => word == "slow",
            };
            if end != Some(at) && !is_said {
                *pace = Pace::Speed(speed);
            }
        }
    }
}

/// Puts a point after `at`, so much of the way to the next one. The path keeps its shape.
fn between(points: &mut Vec<Point>, at: usize, u: f64, new: Point) -> usize {
    let (next, handles) = (at + 1, handles_of(points));
    let [[a, ab, abc, middle], [_, bcd, cd, d]] = split(curves_of(points, &handles)[at], u);
    // Several points at one place are one corner, and all of it keeps its shape.
    let before = corner_of(points, at).start..next;
    let behind = next..corner_of(points, next).end;
    free(points, before, [handles[at][0], subtract(ab, a)]);
    free(points, behind, [subtract(cd, d), handles[next][1]]);
    let p = if rests(points, at, next) { a } else { middle };
    points.insert(next, Point { p, ..new });
    let both = [subtract(abc, middle), subtract(bcd, middle)];
    free(points, next..next + 1, both);
    next
}

/// How many times as fast as on average something comes to the end of a part of its way at most,
/// when it never goes back on it.
const MOST: f64 = 3.0;

/// How it goes from one point to the next: how fast it is at `t`, and the moment at which it has
/// to have a point of its own first. That is where it nearly stands still, when it is so much
/// faster at an end that a part of its way alone could not be.
fn goes(calc: &Calc, points: &[Point], [from, to]: [usize; 2], t: Time) -> (f64, Option<Time>) {
    let (all, way) = (timed(points), calc.way("progress"));
    let mut parts = parts(points, &all).into_iter();
    let found = parts.find(|part| part.start <= from && to < part.end);
    let (Some(part), Some(a), Some(b)) = (found, points[from].leaves(), points[to].t) else {
        return (0.0, None);
    };
    let (_, stops) = stops(points, &all, &part);
    let at = |t: Time| progress(way, &stops, t);
    let (here, speed) = at(t);
    let passed = legs_of(calc, points).points;
    let begins = (stops_far(&stops, a), passed[from].speeds[1]);
    let ends = (stops_far(&stops, b), passed[to].speeds[0]);
    let too_fast = |(t, (far_from, v)): (Time, (f64, f64)),
                    (u, (far_to, w)): (Time, (f64, f64))| {
        let seconds = Time::from_flicks(far(t, u)).seconds();
        f64::max(v, w) * seconds > MOST * (far_to - far_from) * (1.0 + 1e-9)
    };
    let here = (t, (here, speed));
    if !too_fast((a, begins), here) && !too_fast(here, (b, ends)) {
        return (speed, None);
    }
    // Its speed is a parabola, and three moments say which one.
    let part_of = |x: f64| later(a, (far(a, b) as f64 * x).round() as i64);
    let [early, middle, late] = [0.25, 0.5, 0.75].map(|x| at(part_of(x)).1);
    let x = 0.5 - 0.125 * (late - early) / (early - 2.0 * middle + late);
    (speed, (x > 0.0 && x < 1.0).then(|| part_of(x)))
}

fn stops_far(stops: &[crate::way::progress::Stop], t: Time) -> f64 {
    let after = stops.partition_point(|stop| stop.at <= t);
    stops[after.saturating_sub(1)].far
}

/// Lets it come somewhere at `t`, without a change of where it is at any moment. Gives the number
/// of that point, and `None` when it is not on its way then.
fn stop_at(
    calc: &Calc,
    points: &mut Vec<Point>,
    t: Time,
    new: &mut dyn FnMut() -> PointId,
) -> Option<usize> {
    for last in [false, true] {
        let all = timed(points);
        let ends = [all.first()?.1[0], all.last()?.1[0]];
        if far(ends[0], t) <= BRIEF {
            return None;
        }
        let is_there = |(_, [comes, goes]): &&(usize, [Time; 2])| {
            far(*comes, t) >= -BRIEF && far(t, *goes) >= -BRIEF
        };
        if let Some((at, _)) = all.iter().find(is_there) {
            return Some(*at);
        }
        if t > ends[1] {
            return None;
        }
        let next = all.partition_point(|(_, [comes, _])| *comes < t);
        let both = [all[next - 1].0, all[next].0];
        let (speed, first) = goes(calc, points, both, t);
        as_fast(calc, points, both, true);
        let first = first.filter(|first| !last && far(*first, t).abs() > BRIEF);
        let (t, speed) = first.map_or((t, speed), |t| (t, goes(calc, points, both, t).0));
        let (to, u) = place_in_path(calc, points, t);
        let stop = Point {
            id: new(),
            t: Some(t),
            arrive: Pace::Speed(speed),
            leave: Pace::Speed(speed),
            ..Point::default()
        };
        let at = between(points, to - 1, u, stop);
        if first.is_none() {
            return Some(at);
        }
    }
    None
}

/// Takes away what lies between two points. What is left goes straight from the one to the other.
fn without(points: &mut Vec<Point>, from: usize, to: usize) {
    let way = subtract(points[to].p, points[from].p);
    let most = length(way) / 3.0;
    let short = |handle: &mut Option<[f64; 3]>| {
        let long = handle.map_or(0.0, length);
        if let Some(handle) = handle.as_mut().filter(|_| long > most) {
            *handle = handle.map(|x| x * (most / long));
        }
    };
    short(&mut points[from].out);
    short(&mut points[to].r#in);
    points.drain(from + 1..to);
}

/// The first point at which it still is at `t`, or comes to later.
fn next_at(points: &[Point], t: Time) -> Option<usize> {
    let mut all = timed(points).into_iter();
    let next = all.find(|(_, [_, goes])| far(t, *goes) >= -BRIEF);
    next.map(|(at, _)| at)
}

impl Gap {
    /// Gives the points of a path other moments. Up to the gap it is at every moment where it was.
    /// Says whether it jumps there, because there is no time left to get from one place to
    /// another.
    pub fn points(
        &self,
        calc: &Calc,
        points: &mut Vec<Point>,
        new: &mut dyn FnMut() -> PointId,
    ) -> bool {
        let was = points.clone();
        let jumps = self.try_points(calc, points, new);
        if jumps {
            *points = was;
            self.that_jumps().try_points(calc, points, new);
        }
        jumps
    }

    fn try_points(
        &self,
        calc: &Calc,
        points: &mut Vec<Point>,
        new: &mut dyn FnMut() -> PointId,
    ) -> bool {
        let stop = stop_at(calc, points, self.begins(), new);
        match self {
            Self::In { t, .. } => {
                let next = next_at(points, later(*t, 2 * BRIEF));
                let both = stop.into_iter().chain(next.filter(|_| stop.is_some()));
                as_fast(calc, points, both, false);
            }
            Self::Out { to, .. } => {
                let all = timed(points);
                let first = all
                    .first()
                    .filter(|(_, [comes, _])| far(self.begins(), *comes) >= -BRIEF);
                let first = first.map(|(at, _)| *at);
                // Where it comes to in the end, it comes in any case.
                let last = all.last().map(|(at, _)| *at);
                if let Some((stop, next)) = stop.or(first).zip(next_at(points, *to).or(last)) {
                    self.take_out(calc, points, [stop, next], new);
                }
            }
        }
        self.moments(points)
    }

    /// Lets it go on from the point `stop` to where it is at the end of what is taken out, and
    /// takes away all between. `next` is the first point that stays.
    fn take_out(
        &self,
        calc: &Calc,
        points: &mut Vec<Point>,
        [stop, next]: [usize; 2],
        new: &mut dyn FnMut() -> PointId,
    ) {
        let Self::Out { to, .. } = *self else {
            return;
        };
        let inside = |(at, _): &(usize, _)| (stop + 1..next).contains(at);
        if !timed(points).iter().any(inside) {
            if stop < next {
                as_fast(calc, points, [stop, next], false);
            }
            return;
        }
        let count = points.len();
        let end = stop_at(calc, points, to, new).unwrap_or(next);
        let is_new = points.len() > count;
        let after = timed(points).into_iter().find(|(at, _)| *at > end);
        let after = after.filter(|_| is_new).map(|(at, _)| at);
        as_fast(calc, points, [stop, after.unwrap_or(end)], false);
        as_bent(points, [stop, end]);
        if is_new {
            // It only says where the way leads.
            points[end] = Point {
                t: None,
                arrive: Pace::default(),
                leave: Pace::default(),
                ..points[end].clone()
            };
        }
        without(points, stop, end);
    }

    /// Nothing is left to do but to give each point its moment.
    fn moments(&self, points: &mut Vec<Point>) -> bool {
        let all = timed(points);
        let comes = self.of_all(&all.iter().map(|(_, two)| *two).collect::<Vec<_>>());
        let (mut jumps, mut last): (bool, Option<(usize, Time)>) = (false, None);
        let mut gone = Vec::new();
        for ((at, _), comes) in all.into_iter().zip(comes) {
            let Comes::There([mut t, mut leaves]) = comes else {
                gone.push(at..at + 1);
                continue;
            };
            let close = last.filter(|(_, left)| far(*left, t) <= BRIEF);
            if let Some((before, left)) = close.filter(|_| matches!(self, Self::Out { .. })) {
                if rests(points, before, at) {
                    // One corner goes out as the last point of it says.
                    let out = handles_of(points)[at][1];
                    let into = handles_of(points)[before][0];
                    free(points, before..before + 1, [into, out]);
                    points[before].leave = points[at].leave.clone();
                    let since = points[before].t.unwrap_or_default();
                    points[before].stay = Time::from_flicks(far(since, leaves.max(left)));
                    gone.push(before + 1..at + 1);
                    last = Some((before, leaves.max(left)));
                    continue;
                }
                t = later(left, BRIEF + 1);
                leaves = leaves.max(t);
                jumps = true;
            }
            points[at].t = Some(t);
            if points[at].stay > Time::default() {
                points[at].stay = Time::from_flicks(far(t, leaves));
            }
            last = Some((at, leaves));
        }
        let mut index = 0..;
        points.retain(|_| {
            let is = index.next().unwrap_or_default();
            !gone.iter().any(|gone: &Range<usize>| gone.contains(&is))
        });
        jumps
    }
}

#[cfg(test)]
mod tests {
    use kino_math::FLICKS_PER_SECOND;

    use super::*;
    use crate::tests::Dice;
    use crate::way::Track;

    const MS: i64 = FLICKS_PER_SECOND / 1000;

    fn time(ms: i64) -> Time {
        Time::from_flicks(ms * MS)
    }

    fn any_way(dice: &mut Dice) -> Vec<Point> {
        let mut t = dice.below(1000) as i64;
        let count = 1 + dice.below(7);
        let mut last = [0.0; 3];
        let all = (0..count).map(|n| {
            let mut point = Point {
                id: PointId::new(n, [0; 10]),
                p: if dice.below(6) == 0 {
                    last
                } else {
                    dice.place(4.0)
                },
                ..Point::default()
            };
            last = point.p;
            if n == 0 || dice.below(3) > 0 {
                t += 100 + dice.below(1500) as i64;
                point.t = Some(time(t));
                if dice.below(4) == 0 {
                    let stay = 50 + dice.below(900) as i64;
                    point.stay = time(stay);
                    t += stay;
                }
            }
            let pace = |dice: &mut Dice| match dice.below(5) {
                0 => Pace::Word("even".into()),
                1 => Pace::Word("slow".into()),
                2 => Pace::Speed(dice.below(80) as f64 / 10.0),
                _ => Pace::default(),
            };
            (point.arrive, point.leave) = (pace(dice), pace(dice));
            match dice.below(5) {
                0 => point.shape = "corner".into(),
                1 => {
                    point.shape = "free".into();
                    (point.r#in, point.out) = (Some(dice.place(0.7)), Some(dice.place(0.7)));
                }
                _ => {}
            }
            point
        });
        all.collect()
    }

    /// How far it is from one place to another: on the one way at a moment, and on the other at
    /// another.
    fn off<'a>(a: &'a [Point], b: &'a [Point]) -> impl Fn(i64, i64) -> f64 + 'a {
        let (calc, a, b) = (Calc::default(), (a, Track::of(a)), (b, Track::of(b)));
        move |t, u| {
            let [a, b] = [(&a, t), (&b, u)].map(|((points, track), t)| {
                let (_, path, (far, _)) = track.walk(points, &calc, time(t)).unwrap();
                path.place(far)
            });
            length(subtract(a, b))
        }
    }

    fn ends(way: &[Point]) -> [i64; 2] {
        let all = timed(way);
        [all[0].1[0], all[all.len() - 1].1[1]].map(|t| t.flicks() / MS)
    }

    /// A tenth of a millimetre.
    const MOST: f64 = 1e-4;

    #[test]
    fn what_goes_on_later_is_as_it_was_and_taken_out_again_all_is() {
        let (calc, mut dice) = (Calc::default(), Dice(61));
        let mut count = 100;
        let mut worst = 0.0_f64;
        for number in 0..3000 {
            let was = any_way(&mut dice);
            let [first, last] = ends(&was);
            let all = timed(&was);
            let t = match dice.below(4) {
                0 => {
                    all[dice.below(all.len() as u64) as usize].1[dice.below(2) as usize].flicks()
                        / MS
                }
                _ => first - 200 + dice.below((last - first + 400) as u64) as i64,
            };
            let long = 2 + dice.below(3000) as i64;
            let gap = Gap::In {
                t: time(t),
                long: time(long),
            };
            let mut new = || {
                count += 1;
                PointId::new(count, [1; 10])
            };
            let mut longer = was.clone();
            assert!(!gap.points(&calc, &mut longer, &mut new));
            let mut again = longer.clone();
            let out = Gap::out(time(t), time(t + long));
            assert!(
                !out.points(&calc, &mut again, &mut new),
                "{number}: {was:#?}"
            );
            let next = all
                .iter()
                .map(|(_, two)| two[0].flicks() / MS)
                .find(|is| *is > t);
            let (off_again, off_longer) = (off(&was, &again), off(&was, &longer));
            for m in (first - 100..last + 100).step_by(13).chain([t]) {
                let is = off_again(m, m);
                worst = worst.max(is);
                assert!(
                    is < MOST,
                    "{number} at {m}, {t} {long}, {is}: {was:#?}\n{again:#?}"
                );
                let comes = match next {
                    _ if m <= t => m,
                    Some(next) if m < next => continue,
                    _ => m + long,
                };
                let is = off_longer(m, comes);
                worst = worst.max(is);
                assert!(
                    is < MOST,
                    "{number} at {m}, {t} {long}, {is}: {was:#?}\n{longer:#?}"
                );
            }
        }
        println!("{worst}");
    }

    #[test]
    fn up_to_what_is_taken_out_and_behind_the_next_point_it_is_where_it_was() {
        let (calc, mut dice) = (Calc::default(), Dice(62));
        let (mut count, mut jumped) = (100, 0);
        for number in 0..3000 {
            let was = any_way(&mut dice);
            let [first, last] = ends(&was);
            let all = timed(&was);
            let mut any = || match dice.below(4) {
                0 => {
                    all[dice.below(all.len() as u64) as usize].1[dice.below(2) as usize].flicks()
                        / MS
                }
                _ => first - 200 + dice.below((last - first + 400) as u64) as i64,
            };
            let (a, b) = (any(), any());
            let (from, to) = (a.min(b), a.max(b) + 2 * i64::from(a == b));
            let gap = Gap::out(time(from), time(to));
            let mut new = || {
                count += 1;
                PointId::new(count, [1; 10])
            };
            let mut is = was.clone();
            let jumps = gap.points(&calc, &mut is, &mut new);
            jumped += usize::from(jumps);
            let next = all.iter().find(|(_, two)| two[1] >= time(to));
            let next = next.map(|(_, two)| (two[0].flicks() / MS).max(to));
            let off_is = off(&was, &is);
            for m in (first - 100..last + 100).step_by(13) {
                let comes = match next {
                    // It takes a millisecond to jump.
                    _ if m < from - i64::from(jumps) => m,
                    Some(next) if m < next => continue,
                    None if m < to => continue,
                    _ => m - (to - from),
                };
                let off = off_is(m, comes);
                assert!(
                    off < MOST,
                    "{number} at {m}, {from} {to}, {off}: {was:#?}\n{is:#?}"
                );
            }
        }
        assert!(jumped > 100, "{jumped}");
    }
}
