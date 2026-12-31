//! When how much of a path is behind it.

use kino_document::Pace;
use kino_math::{FLICKS_PER_SECOND, Time};

fn seconds(from: Time, to: Time) -> f64 {
    let flicks = i128::from(to.flicks()) - i128::from(from.flicks());
    flicks as f64 / FLICKS_PER_SECOND as f64
}

/// What one knows of a way at a moment: how many metres are behind it then, and that it stands
/// there from `at` until `leaves`.
#[derive(Clone, Debug)]
pub struct Stop {
    pub at: Time,
    pub leaves: Time,
    pub far: f64,
    pub arrive: Pace,
    pub leave: Pace,
}

/// How many metres are behind it at `time`, and how many it makes in a second. There is at least
/// one stop, each is later than when it leaves the one before, and never less far. `way` is the
/// number of the formula in the project. The first one starts and ends gently, and between two
/// stops it never goes back.
pub fn progress(way: i64, stops: &[Stop], time: Time) -> (f64, f64) {
    let after = stops.partition_point(|stop| stop.at <= time);
    let from = &stops[after.saturating_sub(1)];
    if after == 0 || after == stops.len() || time < from.leaves {
        return (from.far, 0.0);
    }
    let to = &stops[after];
    let (start, end) = (from.far, to.far);
    let (whole, x) = (seconds(from.leaves, to.at), seconds(from.leaves, time));
    #[cfg(feature = "trial")]
    if way == 2 {
        let speed = (end - start) / whole;
        return (start + speed * x, speed);
    }
    // A formula that was ever released stays as it is. Another one goes beside it.
    let _ = way;
    let ([m, n], way, x) = (speeds(stops, after), end - start, x / whole);
    // The cubic curve with these places and speeds at both ends (Hermite).
    let s = start
        + way * (x * x * (3.0 - 2.0 * x))
        + whole * (m * (x * (1.0 - x) * (1.0 - x)) - n * (x * x * (1.0 - x)));
    let speed = way / whole * (6.0 * x * (1.0 - x))
        + m * ((1.0 - x) * (1.0 - 3.0 * x))
        + n * (x * (3.0 * x - 2.0));
    let s = if s < start { start } else { s };
    let s = if s > end { end } else { s };
    (s, if speed > 0.0 { speed } else { 0.0 })
}

/// How fast it leaves the stop before this one, and how fast it comes to this one.
pub fn speeds(stops: &[Stop], to: usize) -> [f64; 2] {
    let (from, next) = (&stops[to - 1], &stops[to]);
    let even = (next.far - from.far) / seconds(from.leaves, next.at);
    let speed = |pace: &Pace, at| match pace {
        Pace::Speed(speed) => held(*speed, even),
        Pace::Word(word) if word == "even" => held(even, even),
        Pace::Word(word) if word == "slow" => 0.0,
        Pace::Word(_) => speed_at(stops, at),
    };
    [speed(&from.leave, to - 1), speed(&next.arrive, to)]
}

/// Between 0 and three times as fast as it is on average. Then it never goes back, however fast
/// it is at the other end (De Boor and Swartz).
fn held(speed: f64, even: f64) -> f64 {
    let most = 3.0 * even;
    let speed = if speed > 0.0 { speed } else { 0.0 };
    if speed > most { most } else { speed }
}

/// How fast it passes a stop when nobody says so: between the average speeds before and after
/// it, nearer to the slower one, and never so fast that it would have to go back (Fritsch and
/// Butland). Where it stays, it comes and goes gently.
fn speed_at(stops: &[Stop], at: usize) -> f64 {
    let (Some(before), Some(next)) = (at.checked_sub(1), stops.get(at + 1)) else {
        return 0.0;
    };
    let (last, here) = (&stops[before], &stops[at]);
    if here.leaves > here.at {
        return 0.0;
    }
    let (h, k) = (seconds(last.leaves, here.at), seconds(here.at, next.at));
    let (slow, fast) = ((here.far - last.far) / h, (next.far - here.far) / k);
    if !(slow > 0.0 && fast > 0.0) {
        return 0.0;
    }
    3.0 * (h + k) / ((2.0 * k + h) / slow + (k + 2.0 * h) / fast)
}

/// The first moment from `early` to `late` at which so many metres are behind it, and how fast it
/// is then. `late` is when that is so.
pub fn reaches(way: i64, stops: &[Stop], far: f64, [early, late]: [Time; 2]) -> (Time, f64) {
    // It never goes back, so this can be found by halving.
    let (mut early, mut late) = (early.flicks(), late.flicks());
    while early < late {
        // Never `late`, also before 0, or this would not end.
        let middle = early.saturating_add_unsigned(late.abs_diff(early) / 2);
        if progress(way, stops, Time::from_flicks(middle)).0 >= far {
            late = middle;
        } else {
            early = middle + 1;
        }
    }
    let time = Time::from_flicks(late);
    (time, progress(way, stops, time).1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Dice;

    fn stop(at: i64, far: f64) -> Stop {
        let (at, usual) = (Time::from_flicks(at), Pace::default());
        let (leaves, arrive, leave) = (at, usual.clone(), usual);
        Stop {
            at,
            leaves,
            far,
            arrive,
            leave,
        }
    }

    /// Whatever somebody can write.
    fn pace(dice: &mut Dice) -> Pace {
        let word = |word: &str| Pace::Word(word.into());
        match dice.below(8) {
            0 => word("even"),
            1 => word("slow"),
            2 => word("quickly"),
            3 => Pace::Speed(-5.0),
            4 => Pace::Speed(1e9),
            5 | 6 => Pace::Speed(dice.part() * 1000.0),
            _ => Pace::default(),
        }
    }

    #[test]
    fn it_never_goes_back() {
        let mut dice = Dice(8);
        for round in 0..4000 {
            let mut at = (dice.below(9) as i64 - 4) * FLICKS_PER_SECOND;
            let mut far = 0.0;
            let mut stops = vec![stop(at, far)];
            for _ in 0..1 + dice.below(7) {
                // A millisecond, or up to 4 seconds; not at all, or up to 30 metres.
                let thousandths = [1, 1 + dice.below(4000)][dice.below(4).min(1) as usize];
                at += thousandths as i64 * (FLICKS_PER_SECOND / 1000);
                far += [0.0, dice.part() * 30.0][dice.below(4).min(1) as usize];
                let mut stop = stop(at, far);
                if round % 2 == 1 {
                    at += [0, dice.below(FLICKS_PER_SECOND as u64) as i64][dice.below(2) as usize];
                    stop.leaves = Time::from_flicks(at);
                    (stop.arrive, stop.leave) = (pace(&mut dice), pace(&mut dice));
                }
                stops.push(stop);
            }
            if round % 2 == 1 {
                stops[0].leave = pace(&mut dice);
            }
            let first = stops[0].at.flicks();
            let mut last = 0.0;
            for two in stops.windows(2) {
                for i in 0..=400 {
                    let [from, to] = [two[0].at.flicks(), two[1].at.flicks()];
                    let time = Time::from_flicks(from + ((to - from) as i128 * i / 400) as i64);
                    let (s, speed) = progress(1, &stops, time);
                    assert!(s >= last - 1e-9 && speed >= 0.0, "{stops:?} {time:?}");
                    last = s;
                }
            }
            for stop in &stops {
                assert_eq!(progress(1, &stops, stop.at).0, stop.far);
                let middle = stop.at.flicks().midpoint(stop.leaves.flicks());
                assert_eq!(progress(1, &stops, Time::from_flicks(middle)).0, stop.far);
            }
            for (time, s) in [(first, 0.0), (at, far), (i64::MIN, 0.0), (i64::MAX, far)] {
                let (is, speed) = progress(1, &stops, Time::from_flicks(time));
                assert!(is == s && (speed == 0.0 || time == first), "{stops:?}");
            }
        }
    }

    #[test]
    fn it_reaches_every_place_before_and_after_the_beginning() {
        let mut dice = Dice(9);
        let mut places = vec![(i64::MIN, i64::MAX), (-3, -2), (-1, 1), (-2, 0)];
        let half = FLICKS_PER_SECOND / 2;
        places.extend((-8..8).map(|at| (at * half, (at + 3) * half)));
        for (from, to) in places {
            let stops = [stop(from, 0.0), stop(to, 10.0)];
            let between = stops.each_ref().map(|stop| stop.at);
            for far in (0..100).map(|_| dice.part() * 10.0).chain([0.0, 10.0]) {
                let at = reaches(1, &stops, far, between).0.flicks();
                let is = |at| progress(1, &stops, Time::from_flicks(at)).0;
                assert!(is(at) >= far, "{from} {to} {far} {at}");
                assert!(at == from || is(at - 1) < far, "{from} {to} {far} {at}");
            }
        }
    }

    #[test]
    fn the_speed_is_that_of_the_way() {
        let mut stops = [(0, 0.0), (2, 10.0), (3, 11.0), (7, 40.0)]
            .map(|(at, far)| stop(at * FLICKS_PER_SECOND, far));
        for said in [false, true] {
            if said {
                (stops[0].leave, stops[1].arrive) = (Pace::Speed(3.0), Pace::Speed(1e9));
                (stops[2].leave, stops[3].arrive) = (Pace::Word("even".into()), Pace::Speed(2.0));
                assert_eq!(speeds(&stops, 1), [3.0, 15.0]);
                assert_eq!(speeds(&stops, 3), [7.25, 2.0]);
            }
            for i in (1..700).filter(|i| i % 100 != 0) {
                let near = |by| Time::from_flicks(i * FLICKS_PER_SECOND / 100 + by);
                let far = |by| progress(1, &stops, near(by)).0;
                let speed = progress(1, &stops, near(0)).1;
                assert!(
                    ((far(7056) - far(-7056)) / 2e-5 - speed).abs() < 1e-3,
                    "{i}"
                );
            }
        }
    }
}
