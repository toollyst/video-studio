//! Which moment of the scene belongs to a moment of a shot.
//!
//! Everything is a whole number of flicks and every speed a fraction, so a shot that is cut in
//! two shows the same moments as before, to the last flick.

use kino_document::{Shot, Span, Speed};
use kino_math::Time;

/// The moment of the scene at `in_shot`, counted from where the shot begins. That can be before
/// the shot and after it: the first and the last speed just go on.
#[must_use]
pub fn scene_time(shot: &Shot, in_shot: Time) -> Time {
    let skip = flicks(shot.skip);
    let end = skip + flicks(shot.length);
    let v = within(skip + flicks(in_shot));

    let usual = Span::default();
    let mut spans = counting(&shot.time);
    if spans.is_empty() {
        spans.push(&usual);
    }
    let mut t = 0;
    for (i, span) in spans.iter().enumerate() {
        let next = spans.get(i + 1).map(|next| flicks(next.u));
        let passed = next.filter(|next| *next <= v);
        let far = run(
            span,
            next.unwrap_or(end),
            passed.unwrap_or(v) - flicks(span.u),
        );
        t = within(span.t.map_or(t, flicks).saturating_add(far));
        if passed.is_none() {
            break;
        }
    }
    Time::from_flicks(t as i64)
}

/// One that does not begin later than the one before it does not count.
fn counting(all: &[Span]) -> Vec<&Span> {
    let mut spans: Vec<&Span> = Vec::new();
    for span in all {
        if spans.last().is_none_or(|last| span.u > last.u) {
            spans.push(span);
        }
    }
    spans
}

/// The speeds of a shot that count, at least one. Each that changes says for how long, so that
/// it matters no more where the next one begins or the shot ends.
#[must_use]
pub fn spans(shot: &Shot) -> Vec<Span> {
    let mut spans: Vec<Span> = counting(&shot.time).into_iter().cloned().collect();
    if spans.is_empty() {
        spans.push(Span::default());
    }
    let mut end = flicks(shot.skip) + flicks(shot.length);
    for span in spans.iter_mut().rev() {
        let begins = flicks(span.u);
        // Without any time to change in, it has the second speed at once.
        if span.to.is_some() && span.len.is_none() && end > begins {
            span.len = Some(Time::from_flicks(within(end - begins) as i64));
        }
        end = begins;
    }
    spans
}

/// How fast the scene runs from this moment of the shot on, or `None` while that changes.
#[must_use]
pub fn speed(shot: &Shot, in_shot: Time) -> Option<Speed> {
    let v = flicks(shot.skip) + flicks(in_shot);
    let spans = spans(shot);
    let after = spans.partition_point(|span| flicks(span.u) <= v);
    let span = &spans[after.saturating_sub(1)];
    let x = v - flicks(span.u);
    match span.to {
        Some(to) if x >= 0 => (x >= span.len.map_or(0, flicks)).then_some(to),
        _ => Some(span.rate),
    }
}

/// How fast the scene runs in all of a shot, or `None` when that changes.
#[must_use]
pub fn speed_of(shot: &Shot) -> Option<Speed> {
    match &spans(shot)[..] {
        [Span { rate, to: None, .. }] => Some(*rate),
        _ => None,
    }
}

/// How far the scene runs in the first `x` flicks of `span`, which ends at `end`. Below zero it
/// runs back from where the span begins, straight on at its first speed.
fn run(span: &Span, end: i128, x: i128) -> i128 {
    let fraction = |speed: Speed| (i128::from(speed.0), i128::from(speed.1));
    let (a, b) = fraction(span.rate);
    let Some((c, d)) = span.to.filter(|_| x >= 0).map(fraction) else {
        return rounded(a * x, b);
    };
    let len = span.len.map_or(end - flicks(span.u), flicks);
    if len <= 0 {
        return rounded(c * x, d);
    }
    // Both speeds with the same number below: p/q in the beginning, r/q after `len`.
    let (p, r, q) = (a * d, c * b, b * d);
    let common = divisor(divisor(p.abs(), r.abs()), q);
    let (p, r, q) = (p / common, r / common, q / common);
    // Only fractions of very large numbers over a long time do not fit. They lose their last
    // bits. The shot is not looked at for that, so that a cut never makes a difference.
    let bits = |n: i128| 128 - n.leading_zeros();
    let largest = p.abs().max(r.abs()).max(q);
    let over = (bits(largest) + 2 * bits(len) + 2).saturating_sub(126);
    let (p, r, q) = (p >> over, r >> over, (q >> over).max(1));
    if x <= len {
        rounded(x.saturating_mul(2 * len * p + (r - p) * x), 2 * len * q)
    } else {
        let beyond = (2 * r).saturating_mul(x - len);
        rounded(len.saturating_mul(p + r).saturating_add(beyond), 2 * q)
    }
}

/// To the nearest whole number, and from the middle between two to the larger one.
fn rounded(above: i128, below: i128) -> i128 {
    let rest = above.rem_euclid(below);
    above.div_euclid(below) + i128::from(rest >= below - rest)
}

fn divisor(a: i128, b: i128) -> i128 {
    if b == 0 { a } else { divisor(b, a % b) }
}

fn flicks(time: Time) -> i128 {
    i128::from(time.flicks())
}

fn within(flicks: i128) -> i128 {
    flicks.clamp(i128::from(i64::MIN), i128::from(i64::MAX))
}

#[cfg(test)]
pub mod tests {
    use kino_math::{FLICKS_PER_SECOND, FrameRate};

    use super::*;
    use crate::tests::Dice;
    use crate::time_in_shot;

    fn time(flicks: i64) -> Time {
        Time::from_flicks(flicks)
    }

    type Row = (
        i64,
        Option<i64>,
        (i32, u32),
        Option<(i32, u32)>,
        Option<i64>,
    );

    fn shot(spans: &[Row], skip: i64, length: i64) -> Shot {
        let span = |(u, len, rate, to, t): &Row| Span {
            u: time(*u),
            len: len.map(time),
            rate: Speed(rate.0, rate.1),
            to: to.map(|to| Speed(to.0, to.1)),
            t: t.map(time),
            ..Span::default()
        };
        Shot {
            length: time(length),
            time: spans.iter().map(span).collect(),
            skip: time(skip),
            ..Shot::default()
        }
    }

    /// A shot of this length whose time runs fast, slow, backwards, not at all, or changes.
    pub fn any_shot(dice: &mut Dice, length: i64) -> Shot {
        const SPEEDS: [(i32, u32); 8] = [
            (1, 1),
            (33, 100),
            (-1, 1),
            (0, 1),
            (2, 1),
            (1, 7),
            (-5, 3),
            (400, 100),
        ];
        let mut row = Vec::new();
        let mut u = dice.below(length as u64) as i64 - length / 2;
        for _ in 0..=dice.below(4) {
            let mut speed = || SPEEDS[dice.below(8) as usize];
            let (rate, to) = (speed(), speed());
            let len = 1 + dice.below(length as u64) as i64;
            let changes = dice.below(2) == 0;
            let t = (dice.below(2) == 0).then(|| dice.below(1 << 40) as i64 - (1 << 39));
            row.push((u, changes.then_some(len), rate, changes.then_some(to), t));
            u += 1 + dice.below(length as u64) as i64;
        }
        shot(&row, dice.below(1 << 30) as i64, length)
    }

    #[test]
    fn a_shot_cut_in_two_shows_the_same_moments() {
        let mut dice = Dice(4);
        let rates = [(24, 1), (30000, 1001), (60, 1)].map(|(a, b)| FrameRate::new(a, b).unwrap());
        for number in 0..10_000 {
            let rate = rates[number % 3];
            let frames = 2 + dice.below(30) as i64;
            let whole = any_shot(&mut dice, rate.start_of(frames).flicks());
            let cut = 1 + dice.below(frames as u64 - 1) as i64;
            let (mut front, mut back) = (whole.clone(), whole.clone());
            front.length = rate.start_of(cut);
            back.length = time(whole.length.flicks() - front.length.flicks());
            back.skip = time(whole.skip.flicks() + front.length.flicks());
            for (k, shutter) in (0..frames).flat_map(|k| [(k, 0.0), (k, 0.37)]) {
                let (part, at) = if k < cut {
                    (&front, k)
                } else {
                    (&back, k - cut)
                };
                assert_eq!(
                    scene_time(part, time_in_shot(rate, at, shutter)),
                    scene_time(&whole, time_in_shot(rate, k, shutter)),
                    "{whole:?}, picture {k}, cut at {cut}"
                );
            }
        }
    }

    #[test]
    fn a_shot_runs_as_its_spans_say_wherever_it_ends() {
        let mut dice = Dice(5);
        let (mut steady, mut changing) = (0, 0);
        for _ in 0..10_000 {
            let mut whole = any_shot(&mut dice, 1 << 30);
            for span in &mut whole.time {
                span.len = span.len.filter(|_| dice.below(2) == 0);
            }
            let mut same = whole.clone();
            same.time = spans(&whole);
            same.length = time(dice.below(1 << 31) as i64);
            let at = dice.below(1 << 30) as i64;
            for at in [at, at + 1, at - (1 << 30)].map(time) {
                assert_eq!(scene_time(&same, at), scene_time(&whole, at), "{whole:?}");
            }
            // As far as a hundred flicks go, no other span begins and rounding is no more than 1.
            let [a, b] = [at, at + 100].map(|at| scene_time(&whole, time(at)).flicks());
            let begins = |span: &Span| {
                (at + 1..=at + 100).contains(&(span.u.flicks() - whole.skip.flicks()))
            };
            let Some(Speed(above, below)) = speed(&whole, time(at)) else {
                changing += 1;
                continue;
            };
            if !whole.time.iter().any(begins) {
                let far = 100.0 * f64::from(above) / f64::from(below);
                assert!(((b - a) as f64 - far).abs() <= 1.0, "{whole:?} {at}");
                steady += 1;
            }
        }
        assert!(steady > 5000 && changing > 1000, "{steady} {changing}");
    }

    /// The spans, `skip` and `length`, and for moments of the shot the moments of the scene. They
    /// were calculated by another program with fractions of any size, and rounded as here.
    #[test]
    #[rustfmt::skip]
    fn the_moments_are_what_the_formula_says() {
        type Case<'a> = (&'a str, &'a [Row], (i64, i64), &'a [(i64, i64)]);
        let cases: &[Case] = &[
            ("the usual one", &[(0, None, (1, 1), None, Some(0))], (0, 2_822_400_000), &[(0, 0), (117_717_600, 117_717_600), (-705_600_000, -705_600_000), (6_350_400_000, 6_350_400_000)]),
            ("none at all", &[], (0, 2_822_400_000), &[(7, 7)]),
            ("a third", &[(0, None, (33, 100), None, Some(3_528_000_000))], (0, 2_822_400_000), &[(23_543_520, 3_535_769_362), (400_239_840, 3_660_079_147), (-23_543_520, 3_520_230_638)]),
            ("a third, cut", &[(0, None, (33, 100), None, Some(3_528_000_000))], (400_239_840, 2_822_400_000), &[(0, 3_660_079_147), (70_630_560, 3_683_387_232)]),
            ("standing", &[(0, None, (0, 1), None, Some(705_600_000))], (0, 2_822_400_000), &[(0, 705_600_000), (2_116_800_000, 705_600_000)]),
            ("backwards", &[(0, None, (-2, 3), None, Some(2_822_400_000))], (0, 2_822_400_000), &[(29_400_000, 2_802_800_000), (29_400_001, 2_802_799_999), (2_116_800_001, 1_411_199_999)]),
            ("slower and slower", &[(0, Some(1_411_200_000), (1, 1), Some((1, 5)), Some(0))], (0, 2_822_400_000), &[(0, 0), (29_400_000, 29_155_000), (705_600_001, 564_480_001), (1_411_200_000, 846_720_000), (1_411_200_001, 846_720_000), (2_116_800_007, 987_840_001)]),
            ("before it", &[(705_600_000, Some(1_411_200_000), (1, 3), Some((3, 1)), Some(0))], (0, 2_822_400_000), &[(0, -235_200_000), (1, -235_200_000), (-1_411_200_000, -705_600_000), (705_599_999, 0)]),
            ("without len up to the next", &[(0, None, (1, 1), Some((0, 1)), Some(0)), (1_411_200_000, None, (2, 1), None, None)], (0, 2_822_400_000), &[(705_600_000, 529_200_000), (1_411_199_999, 705_600_000), (1_411_200_000, 705_600_000), (2_116_800_001, 2_116_800_002)]),
            ("without len up to the end", &[(0, None, (1, 1), Some((-1, 7)), Some(0))], (705_600_000, 2_116_800_000), &[(0, 604_800_000), (705_600_005, 1_008_000_002), (2_116_800_000, 1_209_600_000), (2_822_400_000, 1_108_800_000)]),
            ("a second without t", &[(0, None, (1, 7), None, Some(3)), (705_600_001, None, (5, 7), None, None), (1_411_200_003, Some(29_400_000), (1, 1), Some((1, 2)), None)], (0, 2_822_400_000), &[(705_600_000, 100_800_003), (705_600_001, 100_800_003), (705_600_002, 100_800_004), (1_411_200_003, 604_800_004), (1_411_200_004, 604_800_005), (2_116_800_000, 964_950_003)]),
            ("t jumps back", &[(0, None, (1, 1), None, Some(0)), (705_600_000, None, (1, 1), None, Some(0))], (0, 2_822_400_000), &[(705_599_999, 705_599_999), (705_600_000, 0), (705_600_001, 1)]),
            ("one that is not later", &[(0, None, (1, 1), None, Some(0)), (705_600_000, None, (2, 1), None, None), (705_600_000, None, (9, 1), None, Some(7)), (352_800_000, None, (9, 1), None, Some(7)), (2_116_800_000, None, (0, 1), None, None)], (0, 2_822_400_000), &[(352_800_000, 352_800_000), (1_411_200_000, 2_116_800_000), (2_116_800_009, 3_528_000_000)]),
            ("no len", &[(0, Some(0), (1, 1), Some((1, 3)), Some(5))], (0, 2_822_400_000), &[(-1_000, -995), (0, 5), (1_000, 338)]),
            ("two hours", &[(0, Some(5_080_320_000_000), (400, 100), Some((-400, 100)), Some(0))], (0, 5_080_320_000_000), &[(0, 0), (23_543_520, 94_173_644), (2_540_157_459_840, 5_080_319_999_995), (2_540_181_003_360, 5_080_319_999_653), (5_080_291_376_160, 114_494_715), (5_080_320_000_000, 0), (7_620_480_000_000, -10_160_640_000_000)]),
        ];
        for (name, spans, (skip, length), moments) in cases {
            let shot = shot(spans, *skip, *length);
            for (in_shot, t) in *moments {
                assert_eq!(scene_time(&shot, time(*in_shot)), time(*t), "{name}, {in_shot}");
            }
        }
    }

    #[test]
    fn no_number_is_too_large() {
        let mut dice = Dice(6);
        let second = FLICKS_PER_SECOND;
        for _ in 0..200_000 {
            let ends = [
                i64::MIN,
                i64::MIN + 1,
                -1,
                0,
                1,
                second,
                i64::MAX - 1,
                i64::MAX,
            ];
            let mut any = || ends[dice.below(8) as usize];
            let mut row: Vec<Row> = Vec::new();
            for _ in 0..3 {
                let (u, len, t, choose) = (any(), any(), any(), any());
                let mut speed = || {
                    let above = [i32::MIN, -1, 0, 1, i32::MAX][(any() as u64 % 5) as usize];
                    (above, [1, 3, u32::MAX][(any() as u64 % 3) as usize])
                };
                let (rate, to) = (speed(), speed());
                let some = (choose != 0, choose != 1, choose < 0);
                row.push((
                    u,
                    some.0.then_some(len),
                    rate,
                    some.1.then_some(to),
                    some.2.then_some(t),
                ));
            }
            let _ = scene_time(&shot(&row, any(), any()), time(any()));
        }
        // Two hours at speeds that lose their last bits. Right to a microsecond.
        let hour = 3600 * second;
        let speeds = [
            (2_147_483_647, 4_294_967_291),
            (-2_147_483_629, 4_294_967_279),
        ];
        let long = shot(
            &[(0, Some(2 * hour), speeds[0], Some(speeds[1]), Some(0))],
            0,
            2 * hour,
        );
        for (hours, t) in [(1, 635_040_002_218), (2, 7097), (3, -1_270_079_986_693)] {
            let is = scene_time(&long, time(hours * hour)).flicks();
            assert!((is - t).abs() < second / 1_000_000, "{is} {t}");
        }
    }
}
