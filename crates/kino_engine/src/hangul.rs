//! Finds in a text what somebody may still be typing. A consonant alone stands for every syllable
//! that begins with it, and the last syllable can still become another one. Spaces do not count.

use std::ops::Range;

const INITIALS: [char; 19] = [
    'ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ',
    'ㅌ', 'ㅍ', 'ㅎ',
];
/// The letters below a syllable. The first place is for none.
const FINALS: [char; 28] = [
    ' ', 'ㄱ', 'ㄲ', 'ㄳ', 'ㄴ', 'ㄵ', 'ㄶ', 'ㄷ', 'ㄹ', 'ㄺ', 'ㄻ', 'ㄼ', 'ㄽ', 'ㄾ', 'ㄿ', 'ㅀ',
    'ㅁ', 'ㅂ', 'ㅄ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];
/// A keyboard makes one letter of two that are typed one after the other.
const PAIRS: [(char, char, char); 11] = [
    ('ㄳ', 'ㄱ', 'ㅅ'),
    ('ㄵ', 'ㄴ', 'ㅈ'),
    ('ㄶ', 'ㄴ', 'ㅎ'),
    ('ㄺ', 'ㄹ', 'ㄱ'),
    ('ㄻ', 'ㄹ', 'ㅁ'),
    ('ㄼ', 'ㄹ', 'ㅂ'),
    ('ㄽ', 'ㄹ', 'ㅅ'),
    ('ㄾ', 'ㄹ', 'ㅌ'),
    ('ㄿ', 'ㄹ', 'ㅍ'),
    ('ㅀ', 'ㄹ', 'ㅎ'),
    ('ㅄ', 'ㅂ', 'ㅅ'),
];
/// The first syllable, how many there are, how many have the same initial, and how many of these
/// also the same vowel.
const GA: u32 = 0xac00;
const SYLLABLES: u32 = 11_172;
const SAME_INITIAL: u32 = 588;
const SAME_VOWEL: u32 = 28;

/// The place of a syllable among all of them.
fn syllable(letter: char) -> Option<u32> {
    u32::from(letter)
        .checked_sub(GA)
        .filter(|at| *at < SYLLABLES)
}

/// How far this letter is from `first`, when it is one of so many.
fn among(letter: char, first: u32, count: u32) -> Option<u32> {
    u32::from(letter)
        .checked_sub(first)
        .filter(|at| *at < count)
}

/// A text as it is compared: small letters, without spaces, and with whole syllables also where
/// each of their parts was written for itself, as in names of files from a Mac.
#[derive(Default)]
pub struct Plain {
    letters: Vec<char>,
    /// Which letters of the text each of these was.
    at: Vec<Range<usize>>,
    /// Whether a word begins with it.
    begins: Vec<bool>,
}

impl Plain {
    /// Makes it that of another text. Thousands are looked at for every letter that is typed.
    pub fn set(&mut self, text: &str) {
        self.letters.clear();
        self.at.clear();
        self.begins.clear();
        let mut begins = true;
        let mut all = text.chars().enumerate().peekable();
        while let Some((from, letter)) = all.next() {
            if letter.is_whitespace() {
                begins = true;
                continue;
            }
            let mut to = from + 1;
            let mut is = letter;
            if let Some(initial) = among(letter, 0x1100, 19)
                && let Some(vowel) = all.peek().and_then(|(_, next)| among(*next, 0x1161, 21))
            {
                all.next();
                to += 1;
                let last = all
                    .peek()
                    .and_then(|(_, next)| among(*next, 0x11a8, SAME_VOWEL - 1));
                if last.is_some() {
                    all.next();
                    to += 1;
                }
                let below = last.map_or(0, |last| last + 1);
                let at = initial * SAME_INITIAL + vowel * SAME_VOWEL + below;
                is = char::from_u32(GA + at).unwrap_or(letter);
            }
            // One that becomes several small letters is still looked for by the first of them.
            self.letters.push(is.to_lowercase().next().unwrap_or(is));
            self.at.push(from..to);
            self.begins.push(begins);
            begins = false;
        }
    }

    /// The same for one text.
    pub fn of(text: &str) -> Self {
        let mut is = Self::default();
        is.set(text);
        is
    }
}

/// What one letter of a text has to be.
#[derive(Clone, Copy)]
enum Wanted {
    Is(char),
    /// Any syllable with this initial, or the consonant alone.
    Begins(u32, char),
    /// So many syllables from this one on.
    Opens(u32, u32),
    /// This syllable, or the same one with two letters below it of which this is the first.
    Grows(u32, char),
}

impl Wanted {
    fn fits(self, letter: char) -> bool {
        match self {
            Self::Is(is) => is == letter,
            Self::Begins(initial, alone) => {
                alone == letter || syllable(letter).is_some_and(|at| at / SAME_INITIAL == initial)
            }
            Self::Opens(from, count) => among(letter, GA + from, count).is_some(),
            Self::Grows(of, below) => syllable(letter).is_some_and(|at| {
                let is = FINALS[(at % SAME_VOWEL) as usize];
                let pair = PAIRS.iter().find(|(pair, ..)| *pair == is);
                let first = pair.map_or(is, |(_, first, _)| *first);
                at == of || at / SAME_VOWEL == of / SAME_VOWEL && first == below
            }),
        }
    }

    fn of(letter: char) -> Self {
        let initial = INITIALS.iter().position(|is| *is == letter);
        initial.map_or(Self::Is(letter), |at| Self::Begins(at as u32, letter))
    }
}

/// How well something fits, the best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fits {
    /// It is all of the text.
    All,
    /// The text begins with it.
    First,
    /// A word of the text begins with it.
    Word,
    /// The text begins with it, as far as consonants alone can say that.
    Consonants,
    /// It is somewhere else in the text.
    Inside,
}

/// What is looked for.
pub struct Sought {
    /// Each way to go on typing the last syllable. One of them has to be there.
    ways: Vec<Vec<Wanted>>,
    /// Whether a consonant stands alone. Many words have the same ones.
    alone: bool,
}

impl Sought {
    /// `None` when there is nothing to look for.
    pub fn of(typed: &str) -> Option<Self> {
        let typed = Plain::of(typed).letters;
        let letters: Vec<char> = typed
            .into_iter()
            .flat_map(|letter| match PAIRS.iter().find(|(is, ..)| *is == letter) {
                Some((_, first, second)) => vec![*first, *second],
                None => vec![letter],
            })
            .collect();
        let (last, before) = letters.split_last()?;
        let mut whole: Vec<Wanted> = before.iter().map(|letter| Wanted::of(*letter)).collect();
        let mut ways = Vec::new();
        match syllable(*last) {
            None => whole.push(Wanted::of(*last)),
            Some(at) if at % SAME_VOWEL == 0 => {
                // Some vowels become others when one more is typed, and these come right after them.
                let vowels = match at % SAME_INITIAL / SAME_VOWEL {
                    8 | 13 => 4,
                    18 => 2,
                    _ => 1,
                };
                whole.push(Wanted::Opens(at, vowels * SAME_VOWEL));
            }
            Some(at) => {
                // The consonant below can belong to the next syllable, and of two only the second.
                let below = at % SAME_VOWEL;
                let is = FINALS[below as usize];
                let pair = PAIRS.iter().find(|(pair, ..)| *pair == is);
                let (stays, goes) = pair.map_or((' ', is), |(_, stays, goes)| (*stays, *goes));
                let stays = FINALS
                    .iter()
                    .position(|is| *is == stays)
                    .unwrap_or_default();
                let open = char::from_u32(GA + at - below + stays as u32).unwrap_or(*last);
                let mut other = whole.clone();
                other.extend([Wanted::Is(open), Wanted::of(goes)]);
                ways.push(other);
                whole.push(Wanted::Grows(at, is));
            }
        }
        ways.push(whole);
        let alone = letters.iter().any(|letter| INITIALS.contains(letter));
        Some(Self { ways, alone })
    }

    /// How well it fits this text and which letters of it that are, where it fits best.
    pub fn find(&self, text: &Plain) -> Option<(Fits, Range<usize>)> {
        let mut best: Option<(Fits, Range<usize>)> = None;
        for from in 0..text.letters.len() {
            let rest = &text.letters[from..];
            let way = self.ways.iter().find(|way| {
                let mut all = way.iter().zip(rest);
                way.len() <= rest.len() && all.all(|(wanted, letter)| wanted.fits(*letter))
            });
            let Some(way) = way else { continue };
            let how = match (from, text.begins[from]) {
                (0, _) if self.alone => Fits::Consonants,
                (0, _) if way.len() == rest.len() => Fits::All,
                (0, _) => Fits::First,
                (_, true) if !self.alone => Fits::Word,
                _ => Fits::Inside,
            };
            if best.as_ref().is_none_or(|(is, _)| how < *is) {
                let to = text.at[from + way.len() - 1].end;
                best = Some((how, text.at[from].start..to));
            }
            if how <= Fits::First {
                break;
            }
        }
        best
    }
}

#[cfg(test)]
#[path = "hangul_tests.rs"]
mod tests;
