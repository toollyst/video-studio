//! Days of a calendar.

/// The day of a date like `2026-06-21`, counted from the first of January 2000. `None` when there
/// is no such date.
#[must_use]
pub fn day_of(date: &str) -> Option<i64> {
    let bytes = date.as_bytes();
    let is_date = bytes.len() == 10 && bytes[4] == b'-' && bytes[7] == b'-';
    let part = |from: usize, to: usize| {
        let digits = date.get(from..to)?;
        let all = digits.bytes().all(|x| x.is_ascii_digit());
        all.then(|| digits.parse::<i64>().ok()).flatten()
    };
    let [year, month, day] = [part(0, 4)?, part(5, 7)?, part(8, 10)?];
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let long = match month {
        2 => 28 + i64::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    if !is_date || !(1..=long).contains(&day) {
        return None;
    }
    // A year begins in March here, so that the day that is not always there is the last one.
    let (year, month) = match month {
        ..=2 => (year - 1, month + 9),
        _ => (year, month - 3),
    };
    let days = 365 * year + year.div_euclid(4) - year.div_euclid(100) + year.div_euclid(400);
    // With 0 for the first of March of the year 0.
    Some(days + (153 * month + 2) / 5 + day - 1 - 730_425)
}
