//! What a new shot is called. A number is a name that never changes by itself: it says neither
//! where the shot is nor which one it is, so nothing is ever found by it.

use std::collections::BTreeSet;

/// Without I and O, which look like digits.
const LETTERS: &[u8; 24] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";

/// The number of a new shot in the scene with the number `scene`.
///
/// `row` are the numbers of all shots of the film in their order, and `at` is how many of them
/// stand before the new one. `gone` were taken out of the film, and nobody gets them again.
/// Large and small letters are the same here, because files are named by these numbers.
pub fn new_number(
    style: &str,
    scene: &str,
    row: &[&str],
    at: usize,
    gone: &BTreeSet<String>,
) -> String {
    let row: Vec<String> = row.iter().map(small).collect();
    let used: BTreeSet<String> = kino_math::set(row.iter().cloned().chain(gone.iter().map(small)));
    let free = |number: &String| !used.contains(&small(number));
    let with_letters = |start: &str| {
        let mut all = (0..).map(|n| format!("{start}{}", letters(n)));
        // There are more texts than there are shots.
        all.find(|number| free(number)).unwrap_or_default()
    };
    if style == "letters" {
        let first = match scene.trim_start_matches('0') {
            "" => "0".into(),
            scene => scene.to_string(),
        };
        return if free(&first) {
            first
        } else {
            with_letters(&first)
        };
    }

    let start = format!("{scene}-");
    let small_start = small(&start);
    let value = |number: &String| {
        let rest = number.strip_prefix(&small_start)?;
        let digits = rest.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        let is = digits.bytes().all(|digit| digit.is_ascii_digit());
        digits.parse::<u64>().ok().filter(|_| is)
    };
    let (before, after) = row.split_at(at.min(row.len()));
    let here = before.iter().rev().find_map(value).unwrap_or(0);
    let next = used.iter().filter_map(value).filter(|v| *v > here).min();
    let number = match next.filter(|_| after.iter().any(|number| value(number).is_some())) {
        Some(next) if next - here < 2 => None,
        Some(next) => Some(here + (next - here) / 2),
        None => {
            let highest = used.iter().filter_map(value).max().unwrap_or(0);
            (highest / 10 + 1).checked_mul(10)
        }
    };
    let number = number.map(|number| format!("{start}{number:04}"));
    number
        .filter(free)
        .unwrap_or_else(|| with_letters(&format!("{start}{here:04}")))
}

/// The same for all ways to write it.
pub fn small(number: impl AsRef<str>) -> String {
    number.as_ref().to_ascii_lowercase()
}

/// `A` to `Z`, then `AA`, `AB` and so on.
fn letters(mut n: usize) -> String {
    let mut all = Vec::new();
    loop {
        all.push(char::from(LETTERS[n % LETTERS.len()]));
        if n < LETTERS.len() {
            return all.iter().rev().collect();
        }
        n = n / LETTERS.len() - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers in the row with `|` where the new one goes, those that are gone, and what
    /// it is called.
    const TENS: &str = "
        | ;; 012-0010
        012-0010 | ;; 012-0020
        012-0040 | 012-0050 ;; 012-0045
        012-0040 | 012-0045 012-0050 ;; 012-0042
        012-0040 | 012-0042 ;; 012-0041
        012-0040 | 012-0041 ;; 012-0040A
        012-0040 | 012-0040A 012-0041 ;; 012-0040B
        012-0040 012-0040a | 012-0041 ;; 012-0040B
        012-0010 | 012-0030 ; 012-0020 ; 012-0015
        012-0010 | ; 012-0020 ; 012-0030
        | 012-0010 ;; 012-0005
        | 012-0001 ;; 012-0000A
        012-0045 012-0010 | ;; 012-0050
        012-0030 012-0010 | 012-0020 ;; 012-0015
        012-0010 012-0030 | 012-0020 ;; 012-0040
        012-9990 | ;; 012-10000
        012-1000 | 012-1001 ;; 012-1000A
        012-10005 | ;; 012-10010
        hero | 001-0070 012- 012-x 012-0010-2 012-00é ;; 012-0010
        012-0010 hero | 001-0070 012-0020 ;; 012-0015
        012-18446744073709551615 | ;; 012-18446744073709551615A
        012-18446744073709551616 | ;; 012-0010
        012-0010 012-18446744073709551615 | ;; 012-18446744073709551615A
        012-20 | ;; 012-0030
        | 012-0009 ; 012-04 012-0004 ; 012-0002
        012-0010 | 012-0014 ; 012-12 012-0012 ; 012-0011";

    /// The same with the number of the scene in front.
    const LETTERED: &str = "
        012 | ;; 12
        012 12 | ;; 12A
        012 12 12a | ;; 12B
        012 | 12 ;; 12A
        012 12 12A 12B | ; 12C ; 12D
        012 12 12A 12B 12C 12D 12E 12F 12G 12H | ;; 12J
        012 12 12A 12B 12C 12D 12E 12F 12G 12H 12J 12K 12L 12M 12N | ;; 12P
        000 | ;; 0
        12A | ;; 12A
        012A 12A | ;; 12AA";

    fn check(style: &str, scene: &str, line: &str) {
        let [row, gone, expected] = line.split(';').collect::<Vec<_>>()[..] else {
            panic!("{line}")
        };
        let words = |text: &str| {
            text.split_whitespace()
                .map(String::from)
                .collect::<Vec<_>>()
        };
        let mut row = words(row);
        let at = row.iter().position(|word| word == "|").unwrap();
        row.remove(at);
        let row: Vec<&str> = row.iter().map(String::as_str).collect();
        let gone = words(gone).into_iter().collect();
        let is = new_number(style, scene, &row, at, &gone);
        assert_eq!(is, expected.trim(), "{line}");
    }

    #[test]
    fn a_new_number_fits_between_its_neighbors() {
        for line in TENS.trim().lines() {
            check("tens", "012", line);
            check("what a newer version knows", "012", line);
        }
        for line in LETTERED.trim().lines() {
            let (scene, line) = line.trim().split_once(' ').unwrap();
            check("letters", scene, line);
        }
        check("tens", "000", "| ;; 000-0010");
        check("tens", "12A", "12a-0010 | ;; 12A-0020");
    }

    #[test]
    fn after_the_last_letter_come_two() {
        let next = |start: &str, letters_there: usize, last: &str| {
            let all = (0..letters_there).map(|n| format!("{start}{}", letters(n)));
            let row: Vec<String> = all.chain([last.into()]).collect();
            let row: Vec<&str> = row.iter().map(String::as_str).collect();
            let style = if last == "12" { "letters" } else { "tens" };
            new_number(style, "12", &row, letters_there, &BTreeSet::new())
        };
        let tens = [13, 23, 24, 47].map(|n| next("12-0040", n, "12-0041"));
        assert_eq!(tens, ["12-0040P", "12-0040Z", "12-0040AA", "12-0040AZ"]);
        assert_eq!([23, 24].map(|n| next("12", n, "12")), ["12Z", "12AA"]);
    }
}
