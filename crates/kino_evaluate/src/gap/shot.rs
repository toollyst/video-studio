//! What becomes of a shot when its scene gets more time, or less.

use kino_document::{Shot, Span, Speed};
use kino_math::{FrameRate, Time};

use super::{Gap, far, later};
use crate::film::longer::MOST;
use crate::film::time_map::{scene_time, spans};

/// What a shot is then.
#[derive(Clone, Debug)]
pub struct InGap {
    /// Its speeds.
    pub time: Vec<Span>,
    /// How long it is.
    pub length: Time,
    /// All that it shows is taken out.
    pub gone: bool,
    /// It stands still just where more time comes, so it does not get longer by that.
    pub stands: bool,
    /// Where a part of it came or went away: from when until when by its own map, and how much
    /// later all after that is.
    parts: Vec<([Time; 2], i64)>,
}

impl InGap {
    /// Where a moment of its own map comes.
    #[must_use]
    pub fn at(&self, u: Time) -> Time {
        let mut by = 0_i64;
        for ([from, until], more) in &self.parts {
            if u <= *from {
                break;
            }
            if *more < 0 && u < *until {
                return later(*from, by);
            }
            by = by.saturating_add(*more);
        }
        later(u, by)
    }
}

/// How fast it is so long after a span began. Only what changes is not written down as it is.
fn fast(span: &Span, after: i64) -> Speed {
    let share = |speed: Speed| f64::from(speed.0) / f64::from(speed.1.max(1));
    let (Some(to), Some(len)) = (span.to, span.len) else {
        return span.rate;
    };
    if after >= len.flicks() {
        return to;
    }
    let (from, until) = (share(span.rate), share(to));
    let is = from + (until - from) * (after as f64 / len.flicks() as f64);
    let parts = if is.abs() < 1000.0 { 1_000_000 } else { 1 };
    Speed((is * f64::from(parts)).round() as i32, parts)
}

/// The first moment of these two at which that is so, or the last one.
fn first(mut from: i64, mut until: i64, is: impl Fn(i64) -> bool) -> i64 {
    while from < until {
        let middle = from + (until - from) / 2;
        if is(middle) {
            until = middle;
        } else {
            from = middle + 1;
        }
    }
    from
}

/// One span of a shot, as long as it is seen.
struct Seen<'a> {
    span: &'a Span,
    /// Which moment of the scene it shows when it begins.
    t: Time,
    /// The same span without the others around it.
    alone: Shot,
}

impl<'a> Seen<'a> {
    fn new(span: &'a Span, t: Time) -> Self {
        let time = vec![Span {
            t: Some(t),
            ..span.clone()
        }];
        let alone = Shot {
            time,
            ..Shot::default()
        };
        Self { span, t, alone }
    }

    fn at(&self, v: i64) -> Time {
        scene_time(&self.alone, Time::from_flicks(v))
    }

    fn changes(&self) -> bool {
        self.span.to.is_some_and(|to| to != self.span.rate)
    }

    fn fast(&self, v: i64) -> Speed {
        fast(self.span, v.saturating_sub(self.span.u.flicks()))
    }

    /// The same from `v` on, which comes at `u` and shows `t` then.
    fn rest(&self, v: i64, u: i64, t: Time) -> Span {
        let passed = v.saturating_sub(self.span.u.flicks());
        let len = self.span.len.map(|len| later(len, -passed));
        let still = len.filter(|len| len.flicks() > 0);
        Span {
            u: Time::from_flicks(u),
            t: Some(t),
            rate: self.fast(v),
            to: self.span.to.filter(|_| still.is_some()),
            len: still,
            ..self.span.clone()
        }
    }

    /// Where it turns around, so that it only goes one way before and after that.
    fn ways(&self, from: i64, until: i64) -> Vec<[i64; 2]> {
        let (a, b) = (self.fast(from).0, self.fast(until).0);
        if (a < 0) == (b < 0) || a == 0 || b == 0 {
            return vec![[from, until]];
        }
        let turns = first(from, until, |v| (self.fast(v).0 < 0) == (b < 0));
        vec![[from, turns], [turns, until]]
    }
}

impl Gap {
    /// What becomes of a shot of this scene. It shows the same as before where nothing came or went
    /// away, and is as many whole frames long as come nearest to that. `None` when nothing of it
    /// changes.
    #[must_use]
    pub fn shot(&self, shot: &Shot, rate: FrameRate) -> Option<InGap> {
        let mut all = spans(shot);
        let begins = shot.skip.flicks();
        if let Some(one) = all.first().filter(|one| one.u > shot.skip).cloned() {
            // Before it begins it is just as fast as then.
            let first = Seen::new(&one, one.t.unwrap_or_default());
            let before = Span {
                u: shot.skip,
                t: Some(first.at(begins)),
                rate: one.rate,
                ..Span::default()
            };
            if one.to.is_some() {
                all.insert(0, before);
            } else {
                all[0] = before;
            }
        }
        let ends = begins.saturating_add(shot.length.flicks());
        let mut is = InGap {
            time: Vec::new(),
            length: shot.length,
            gone: false,
            stands: false,
            parts: Vec::new(),
        };
        let (mut by, mut left, mut changes) = (0_i64, 0_i64, false);
        let mut t = Time::default();
        for (n, span) in all.iter().enumerate() {
            let next = all.get(n + 1).map(|next| next.u.flicks());
            let seen = Seen::new(span, span.t.unwrap_or(t));
            t = next.map_or(t, |next| seen.at(next));
            let from = if n == 0 {
                begins
            } else {
                begins.max(span.u.flicks())
            };
            let until = next.map_or(ends, |next| next.min(ends));
            let is_seen = from < until;
            let shown = if is_seen { seen.at(from) } else { seen.t };
            let since = later(seen.t, far(shown, self.at(shown)));
            changes |= since != seen.t;
            let mut row = vec![Span {
                u: later(span.u, by),
                t: Some(since),
                ..span.clone()
            }];
            for [p, q] in seen.ways(from, until).into_iter().filter(|_| is_seen) {
                let [a, b] = [p, q].map(|v| seen.at(v));
                match self {
                    Self::In { t, long } => {
                        is.stands |= a == b && a == *t;
                        if !(a <= *t && *t < b || b < *t && *t < a) {
                            continue;
                        }
                        let v = match a < b {
                            true => first(p, q, |v| seen.at(v) > *t) - 1,
                            false => first(p, q, |v| seen.at(v) <= *t),
                        };
                        let (speed, here) = (seen.fast(v), seen.at(v));
                        let slow = f64::from(speed.0.unsigned_abs()) / f64::from(speed.1.max(1));
                        let more = long.flicks() as f64 / slow;
                        // Nobody waits for a day until it is there.
                        let waits = more <= MOST as f64;
                        is.stands |= !waits;
                        let more = if waits { more.round() as i64 } else { 0 };
                        if seen.changes() {
                            let after = later(here, long.flicks());
                            let [one, two] = if a < b { [here, after] } else { [after, here] };
                            row.push(Span {
                                u: Time::from_flicks(v + by),
                                rate: speed,
                                t: Some(one),
                                ..Span::default()
                            });
                            row.push(seen.rest(v, v + by + more, two));
                        }
                        let v = Time::from_flicks(v);
                        is.parts.push(([v; 2], more));
                        by += more;
                    }
                    Self::Out { from: x, to: y, .. } => {
                        let inside = |t: Time| *x < t && t < *y;
                        let [near, far_off] = if a <= b { [x, y] } else { [y, x] };
                        let passed = |edge: &Time, v: i64| match a <= b {
                            true => seen.at(v) >= *edge,
                            false => seen.at(v) <= *edge,
                        };
                        let (low, high) = (
                            first(p, q, |v| passed(near, v)),
                            first(p, q, |v| passed(far_off, v)),
                        );
                        let out = if a == b {
                            if inside(a) { q - p } else { 0 }
                        } else {
                            high - low
                        };
                        left += q - p - out;
                        if a == b || out == 0 {
                            continue;
                        }
                        let less = -out;
                        if low == from || seen.changes() {
                            let here = self.at(seen.at(high));
                            row.push(seen.rest(high, low + by, here));
                        }
                        is.parts.push(([low, high].map(Time::from_flicks), less));
                        by += less;
                    }
                }
            }
            for one in row {
                // What begins at the same moment takes the place of the one before.
                while is.time.last().is_some_and(|last| last.u >= one.u) {
                    is.time.pop();
                }
                is.time.push(one);
            }
        }
        is.gone = matches!(self, Self::Out { .. }) && left == 0;
        let long = later(shot.length, by);
        // Half a frame more is a frame more, so half a frame less is a frame less: what came and
        // goes away again leaves nothing behind.
        let frames = match self {
            Self::In { .. } => rate.nearest_frame(long),
            Self::Out { .. } => -rate.nearest_frame(later(Time::default(), -long.flicks())),
        };
        is.length = rate.start_of(frames.max(1));
        (changes || !is.parts.is_empty() || is.stands || is.gone).then_some(is)
    }
}

#[cfg(test)]
mod tests {
    use kino_math::FLICKS_PER_SECOND;

    use super::*;
    use crate::film::time_map::tests::any_shot;
    use crate::tests::Dice;

    const FRAME: i64 = FLICKS_PER_SECOND / 24;

    fn time(flicks: i64) -> Time {
        Time::from_flicks(flicks)
    }

    fn rate() -> FrameRate {
        FrameRate::new(24, 1).unwrap()
    }

    fn shot(rate: Speed, t: i64, frames: i64) -> Shot {
        let span = Span {
            t: Some(time(t * FRAME)),
            rate,
            ..Span::default()
        };
        Shot {
            time: vec![span],
            length: time(frames * FRAME),
            ..Shot::default()
        }
    }

    fn more(t: i64, long: i64) -> Gap {
        let [t, long] = [t, long].map(|n| time(n * FRAME));
        Gap::In { t, long }
    }

    fn less(from: i64, to: i64) -> Gap {
        let [from, to] = [from, to].map(|n| time(n * FRAME));
        Gap::out(from, to)
    }

    fn told(gap: Gap, shot: &Shot) -> Option<(i64, i64)> {
        let is = gap.shot(shot, rate())?;
        let t = is.time[0].t.unwrap().flicks();
        Some((t / FRAME, is.length.flicks() / FRAME))
    }

    #[test]
    fn a_shot_gets_longer_by_as_much_as_its_scene_takes_at_its_speed() {
        let usual = shot(Speed(1, 1), 0, 96);
        assert_eq!(told(more(48, 24), &usual), Some((0, 120)));
        assert_eq!(told(more(0, 24), &usual), Some((0, 120)));
        assert_eq!(told(more(96, 24), &usual), None);
        let slow = shot(Speed(30, 100), 0, 96);
        assert_eq!(told(more(10, 48), &slow), Some((0, 96 + 160)));
        let back = shot(Speed(-2, 1), 96, 48);
        assert_eq!(told(more(50, 48), &back), Some((144, 72)));
        let later = shot(Speed(1, 1), 50, 20);
        assert_eq!(told(more(48, 24), &later), Some((74, 20)));
        let still = shot(Speed(0, 1), 48, 20);
        let is = more(48, 24).shot(&still, rate()).unwrap();
        assert!(is.stands && is.length == still.length);
        assert_eq!(told(more(40, 24), &still), Some((72, 20)));
        assert_eq!(told(more(50, 24), &still), None);
    }

    #[test]
    fn half_a_frame_that_comes_and_goes_leaves_nothing() {
        for (speed, frames) in [(Speed(1, 1), 96), (Speed(2, 1), 24), (Speed(-2, 1), 24)] {
            let mut is = shot(speed, if speed.0 < 0 { 60 } else { 0 }, frames);
            let half = FRAME * i64::from(speed.0.abs()) / 2;
            let [from, to] = [time(20 * FRAME), time(20 * FRAME + half)];
            let more = Gap::In {
                t: from,
                long: time(half),
            };
            for _ in 0..3 {
                for gap in [more, Gap::out(from, to)] {
                    let new = gap.shot(&is, rate()).unwrap();
                    (is.time, is.length) = (new.time, new.length);
                }
                assert_eq!(is.length.flicks() / FRAME, frames, "{speed:?}");
            }
        }
    }

    #[test]
    fn a_shot_gets_shorter_by_what_it_showed_of_that() {
        let usual = shot(Speed(1, 1), 24, 48);
        assert_eq!(told(less(30, 40), &usual), Some((24, 38)));
        assert_eq!(told(less(10, 30), &usual), Some((10, 42)));
        assert_eq!(told(less(60, 90), &usual), Some((24, 36)));
        assert_eq!(told(less(0, 10), &usual), Some((14, 48)));
        assert_eq!(told(less(72, 90), &usual), None);
        for gap in [less(24, 72), less(20, 80)] {
            assert!(gap.shot(&usual, rate()).unwrap().gone);
        }
        assert!(!less(24, 71).shot(&usual, rate()).unwrap().gone);
        let back = shot(Speed(-1, 1), 72, 48);
        assert_eq!(told(less(30, 40), &back), Some((62, 38)));
        let still = shot(Speed(0, 1), 48, 20);
        assert!(less(40, 50).shot(&still, rate()).unwrap().gone);
        assert!(less(48, 50).shot(&still, rate()).is_none());
    }

    /// Whatever its speeds are, each picture that stays shows what it did, at the moment to which
    /// that came.
    #[test]
    fn every_picture_shows_what_it_did() {
        let mut dice = Dice(41);
        let (mut longer, mut shorter, mut gone) = (0, 0, 0);
        for number in 0..4000 {
            let long = (4 + dice.below(60) as i64) * FRAME;
            let mut shot = any_shot(&mut dice, long);
            shot.skip = time(dice.below(4) as i64 * FRAME);
            let ends = [0, shot.length.flicks()].map(|v| scene_time(&shot, time(v)).flicks());
            let (low, high) = (ends[0].min(ends[1]), ends[0].max(ends[1]));
            let wide = (high - low).max(FRAME) as u64;
            let mut any = || low - FRAME + dice.below(wide + 2 * FRAME as u64) as i64;
            let (a, b) = (any(), any());
            let gap = if number % 2 == 0 {
                let long = FRAME * (1 + b.rem_euclid(40));
                let (t, long) = (time(a), time(long));
                Gap::In { t, long }
            } else {
                let (from, to) = (time(a.min(b)), time(a.max(b) + 1));
                Gap::out(from, to)
            };
            let Some(is) = gap.shot(&shot, rate()) else {
                continue;
            };
            gone += usize::from(is.gone);
            longer += usize::from(is.length > shot.length);
            shorter += usize::from(is.length < shot.length);
            if is.gone || is.stands {
                continue;
            }
            let new = Shot {
                time: is.time.clone(),
                length: is.length,
                ..shot.clone()
            };
            let inside = |v: i64| {
                is.parts
                    .iter()
                    .any(|([from, until], _)| (from.flicks()..=until.flicks()).contains(&v))
            };
            let before = is
                .parts
                .first()
                .map_or(i64::MAX, |([from, _], _)| from.flicks());
            for n in 0..shot.length.flicks() / FRAME {
                let v = shot.skip.flicks() + n * FRAME;
                if inside(v) {
                    continue;
                }
                let was = gap.at(scene_time(&shot, time(n * FRAME))).flicks();
                let comes = is.at(time(v)).flicks() - shot.skip.flicks();
                if comes >= is.length.flicks() {
                    continue;
                }
                let now = scene_time(&new, time(comes)).flicks();
                let most = if v < before { 1 } else { FRAME / 10_000 };
                assert!(
                    (now - was).abs() <= most,
                    "{number}: {gap:?} {shot:?}\n{is:?}\npicture {n}: {was}, {now}, {most}"
                );
            }
        }
        assert!(
            longer > 500 && shorter > 500 && gone > 20,
            "{longer} {shorter} {gone}"
        );
    }
}
