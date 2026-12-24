use crate::field::{Plain, called};
use crate::json::Is;

/// Sorted the way their bytes are.
const DIGITS: &[u8; 64] = b"-0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ_abcdefghijklmnopqrstuvwxyz";
const ZERO: u8 = b'-';
const LAST: u8 = b'z';

/// A place in a row, such as `a0`. Between any two there is always room for one more, so
/// putting something in between changes nothing else. Equal ones go by their ids.
///
/// The first letter says how many digits the whole number has: `a` one, `b` two, and down from
/// `Z` for those before `a-`. What follows is a fraction.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Order(String);

impl Default for Order {
    fn default() -> Self {
        Self("a0".into())
    }
}

impl Order {
    /// `None` when the text is not one.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let whole = text.get(..length(*text.as_bytes().first()?)?)?;
        let digits = text.bytes().all(|b| DIGITS.contains(&b));
        let ends = text.len() == whole.len() || !text.ends_with('-');
        (digits && ends).then(|| Self(text.into()))
    }

    /// The text in the file.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A new one after `a` and before `b`; `None` stands for the end of the row. Gives `None`
    /// when `a` is not before `b`, or the row is full at that end (after 64^26 of them).
    #[must_use]
    pub fn between(a: Option<&Self>, b: Option<&Self>) -> Option<Self> {
        let text = match (a.map(Self::split), b.map(Self::split)) {
            (None, None) => "a0".into(),
            (None, Some((whole, ""))) => step(whole, false)?,
            (None, Some((whole, _))) => whole.into(),
            (Some((whole, _)), None) => step(whole, true)?,
            (Some(_), Some(_)) if a >= b => return None,
            (Some((whole, from)), Some((other, to))) if whole == other => {
                whole.to_string() + &middle(from, Some(to))
            }
            (Some((whole, from)), Some((other, to))) => match step(whole, true) {
                Some(more) if more != other || !to.is_empty() => more,
                _ => whole.to_string() + &middle(from, None),
            },
        };
        Some(Self(text))
    }

    /// The whole number and the fraction.
    fn split(&self) -> (&str, &str) {
        self.0.split_at(length(self.0.as_bytes()[0]).unwrap_or(1))
    }
}

/// How long the whole number is, its first letter included.
fn length(first: u8) -> Option<usize> {
    match first {
        b'a'..=b'z' => Some(usize::from(first - b'a') + 2),
        b'A'..=b'Z' => Some(usize::from(b'Z' - first) + 2),
        _ => None,
    }
}

fn value(digit: u8) -> usize {
    DIGITS.iter().position(|d| *d == digit).unwrap_or(0)
}

/// The next whole number up or down. `None` at the very end.
fn step(whole: &str, up: bool) -> Option<String> {
    let (end, start) = if up { (LAST, ZERO) } else { (ZERO, LAST) };
    let (first, digits) = whole.as_bytes().split_first()?;
    let next = |byte: u8| if up { value(byte) + 1 } else { value(byte) - 1 };
    if let Some(at) = digits.iter().rposition(|digit| *digit != end) {
        let kept = whole[..=at].chars();
        let changed = char::from(DIGITS[next(digits[at])]);
        let rest = digits[at + 1..].iter().map(|_| char::from(start));
        return Some(kept.chain([changed]).chain(rest).collect());
    }
    let first = match (first, up) {
        (b'z', true) | (b'A', false) => return None,
        (b'Z', true) => b'a',
        (b'a', false) => b'Z',
        (first, true) => first + 1,
        (first, false) => first - 1,
    };
    let digits = char::from(start).to_string().repeat(length(first)? - 1);
    Some(format!("{}{digits}", char::from(first)))
}

/// A fraction after `a` and before `b`, as short as it can be. `None` stands for one.
fn middle(a: &str, b: Option<&str>) -> String {
    let mut out = String::new();
    let (mut a, mut b) = (a.bytes(), b.map(str::bytes));
    loop {
        let low = value(a.next().unwrap_or(ZERO));
        let high = b
            .as_mut()
            .and_then(Iterator::next)
            .map_or(DIGITS.len(), value);
        let digit = |value: usize| char::from(DIGITS[value]);
        if high > low + 1 {
            out.push(digit((low + high) / 2));
            return out;
        }
        if high > low {
            // Neighbours. `b` cut after this digit is lower than `b` when `b` goes on.
            if b.as_ref().is_some_and(|b| b.len() > 0) {
                out.push(digit(high));
                return out;
            }
            b = None;
        }
        out.push(digit(low));
    }
}

impl Plain for Order {
    called!("Order" +);
    const WANTED: &str = "a place in a row, such as \"a0\"";
    fn of(is: &Is) -> Option<Self> {
        Self::parse(is.text()?)
    }
    fn to(&self) -> Is {
        Is::Text(self.0.clone())
    }
}
