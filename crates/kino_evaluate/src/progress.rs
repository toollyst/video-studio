//! When how much of a path is behind it.

use kino_math::{FLICKS_PER_SECOND, Time};

fn seconds(from: Time, to: Time) -> f64 {
    let flicks = i128::from(to.flicks()) - i128::from(from.flicks());
    flicks as f64 / FLICKS_PER_SECOND as f64
}

/// How many metres are behind it at `time`, and how many it makes in a second. `stops` says at
/// which moments it has come how far: at least one, each later than the one before and never
/// less far. `way` is the number of the formula in the project. The first one starts and ends
/// gently, and between two stops it never goes back.
pub fn progress(way: i64, stops: &[(Time, f64)], time: Time) -> (f64, f64) {
    let after = stops.partition_point(|(at, _)| *at <= time);
    if after == 0 || after == stops.len() {
        return (stops[after.saturating_sub(1)].1, 0.0);
    }
    let [(from, start), (to, end)] = [stops[after - 1], stops[after]];
    #[cfg(feature = "trial")]
    if way == 2 {
        let speed = (end - start) / seconds(from, to);
        return (start + speed * seconds(from, time), speed);
    }
    // A formula that was ever released stays as it is. Another one goes beside it.
    let _ = way;
    let (whole, way) = (seconds(from, to), end - start);
    let (m, n) = (speed_at(stops, after - 1), speed_at(stops, after));
    let x = seconds(from, time) / whole;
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

/// How fast it passes a stop: between the average speeds before and after it, nearer to the
/// slower one, and never so fast that it would have to go back (Fritsch and Butland).
fn speed_at(stops: &[(Time, f64)], at: usize) -> f64 {
    let (Some(before), Some(next)) = (at.checked_sub(1), stops.get(at + 1)) else {
        return 0.0;
    };
    let (last, here) = (stops[before], stops[at]);
    let (h, k) = (seconds(last.0, here.0), seconds(here.0, next.0));
    let (slow, fast) = ((here.1 - last.1) / h, (next.1 - here.1) / k);
    if !(slow > 0.0 && fast > 0.0) {
        return 0.0;
    }
    3.0 * (h + k) / ((2.0 * k + h) / slow + (k + 2.0 * h) / fast)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Dice;

    #[test]
    fn it_never_goes_back() {
        let mut dice = Dice(8);
        for _ in 0..2000 {
            let mut at = (dice.below(9) as i64 - 4) * FLICKS_PER_SECOND;
            let mut far = 0.0;
            let mut stops = vec![(Time::from_flicks(at), far)];
            for _ in 0..1 + dice.below(7) {
                // A millisecond, or up to 4 seconds; not at all, or up to 30 metres.
                let thousandths = [1, 1 + dice.below(4000)][dice.below(4).min(1) as usize];
                at += thousandths as i64 * (FLICKS_PER_SECOND / 1000);
                far += [0.0, dice.part() * 30.0][dice.below(4).min(1) as usize];
                stops.push((Time::from_flicks(at), far));
            }
            let first = stops[0].0.flicks();
            let mut last = 0.0;
            for i in 0..=400 {
                let time = first + ((at - first) as i128 * i / 400) as i64;
                let (s, speed) = progress(1, &stops, Time::from_flicks(time));
                assert!(s >= last - 1e-9 && speed >= 0.0, "{stops:?} {time}");
                last = s;
            }
            for (time, s) in &stops {
                assert_eq!(progress(1, &stops, *time).0, *s);
            }
            for (time, s) in [(first, 0.0), (at, far), (i64::MIN, 0.0), (i64::MAX, far)] {
                assert_eq!(progress(1, &stops, Time::from_flicks(time)), (s, 0.0));
            }
        }
    }

    #[test]
    fn the_speed_is_that_of_the_way() {
        let stops = [(0, 0.0), (2, 10.0), (3, 11.0), (7, 40.0)]
            .map(|(at, far)| (Time::from_flicks(at * FLICKS_PER_SECOND), far));
        for i in 1..700 {
            let near = |by| Time::from_flicks(i * FLICKS_PER_SECOND / 100 + by);
            let (before, after) = (
                progress(1, &stops, near(-7056)),
                progress(1, &stops, near(7056)),
            );
            let speed = progress(1, &stops, near(0)).1;
            assert!(((after.0 - before.0) / 2e-5 - speed).abs() < 1e-3, "{i}");
        }
    }
}
