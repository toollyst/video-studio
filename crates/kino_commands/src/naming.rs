//! What files are called. Somebody writes a template such as `{scene:3}-{shot:4}`, and every
//! computer has to be able to keep what comes out of it: Windows, where least is allowed, too.

use std::collections::BTreeMap;

use crate::envelope::Refusal;
use crate::names::composed;
use crate::work::Done;

/// What can stand in a template, in English and in Korean.
const WORDS: [[&str; 2]; 10] = [
    ["project", "작품"],
    ["film", "영화"],
    ["scene", "씬"],
    ["shot", "샷"],
    ["name", "이름"],
    ["camera", "카메라"],
    ["version", "판"],
    ["date", "날짜"],
    ["size", "크기"],
    ["part", "부분"],
];
/// Names that are devices in Windows, also with an ending. Those with a number have any of these.
const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
const PORTS: [&str; 2] = ["COM", "LPT"];
const PORT_NUMBERS: &str = "0123456789¹²³";
/// How long a name can be in bytes of UTF-8. All computers keep 255, and the number of a picture
/// and the ending come after it.
const LONGEST: usize = 200;

/// One word of a template.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Word {
    /// What it is called in English.
    pub name: &'static str,
    /// How many digits a number has at least. 0 is as it is.
    pub digits: usize,
    /// Whether it stands in `[ ]`, where it may be left out.
    pub can_go: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Piece {
    Text(String),
    Word(Word),
    /// What stood in `[ ]`. It is only there when each of its words says something.
    Maybe(Vec<Piece>),
}

/// A template that can be filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct Template(Vec<Piece>);

impl Template {
    /// # Errors
    /// Which letter of it is wrong, and why. The first one is 1.
    pub fn read(text: &str) -> Done<Self> {
        let letters: Vec<char> = text.chars().collect();
        let wrong = |at: usize, why: &str| {
            let why = format!("letter {} of \"{text}\" is wrong: {why}", at + 1);
            Refusal::bad(why).fix(format!("try {{shot}}, or any of {}", all_words()))
        };
        let mut all = Vec::new();
        let mut inside: Option<(usize, Vec<Piece>)> = None;
        let mut at = 0;
        while let Some(&letter) = letters.get(at) {
            let is_double = letters.get(at + 1) == Some(&letter);
            let piece = match letter {
                '{' | '}' | '[' | ']' if is_double => {
                    at += 1;
                    Piece::Text(letter.into())
                }
                '{' => {
                    let rest = &letters[at + 1..];
                    let Some(long) = rest.iter().position(|one| *one == '}') else {
                        return Err(wrong(at, "its } is missing"));
                    };
                    let word = word(&rest[..long], inside.is_some())
                        .map_err(|(from, why)| wrong(at + 1 + from, &why))?;
                    at += long + 1;
                    Piece::Word(word)
                }
                '[' if inside.is_some() => return Err(wrong(at, "a [ cannot be in another")),
                '[' => {
                    inside = Some((at, Vec::new()));
                    at += 1;
                    continue;
                }
                ']' => match inside.take() {
                    Some((from, row)) if !row.iter().any(|one| matches!(one, Piece::Word(_))) => {
                        return Err(wrong(
                            from,
                            "there is no word in these [ ] that could be empty",
                        ));
                    }
                    Some((_, row)) => Piece::Maybe(row),
                    None => return Err(wrong(at, "there is no [ before it")),
                },
                '}' => return Err(wrong(at, "there is no { before it")),
                _ if !can_be(letter) => return Err(wrong(at, "no name of a file can have it")),
                _ => Piece::Text(letter.into()),
            };
            inside.as_mut().map_or(&mut all, |(_, row)| row).push(piece);
            at += 1;
        }
        if let Some((from, _)) = inside {
            return Err(wrong(from, "its ] is missing"));
        }
        if !all.iter().any(|one| matches!(one, Piece::Word(_))) {
            let why =
                format!("there is no word in \"{text}\", so all files would be called the same");
            return Err(Refusal::bad(why).fix(format!("put one of {} in it", all_words())));
        }
        Ok(Self(all))
    }

    /// The name that comes out of it, and what it would be if every letter could be in a name.
    /// Without an ending.
    pub fn fill(&self, say: &dyn Fn(Word) -> String) -> (String, String) {
        let raw = filled(&self.0, say).0;
        let raw = composed(raw.trim()).into_owned();
        (for_files(&raw), raw)
    }
}

/// The text, and whether each word in it says something.
fn filled(all: &[Piece], say: &dyn Fn(Word) -> String) -> (String, bool) {
    let (mut text, mut is_full) = (String::new(), true);
    for piece in all {
        match piece {
            Piece::Text(is) => text += is,
            Piece::Word(word) => {
                let is = with_digits(&say(*word), word.digits);
                is_full &= !is.is_empty();
                text += &is;
            }
            Piece::Maybe(row) => {
                if let (is, true) = filled(row, say) {
                    text += &is;
                }
            }
        }
    }
    (text, is_full)
}

/// What stands between { and }, or which letter of that is wrong and why.
fn word(letters: &[char], can_go: bool) -> Result<Word, (usize, String)> {
    let text: String = letters.iter().collect();
    let (called, digits) = text.split_once(':').unwrap_or((&text, "0"));
    let is = called.trim();
    let Some([name, _]) = WORDS.into_iter().find(|names| names.contains(&is)) else {
        return Err((0, format!("there is nothing called \"{is}\"")));
    };
    let at = called.chars().count() + 1;
    let digits = match digits.trim().as_bytes() {
        [digit @ b'1'..=b'9'] => usize::from(digit - b'0'),
        b"0" if at > letters.len() => 0,
        _ => return Err((at, "after a : comes how many digits, from 1 to 9".into())),
    };
    Ok(Word {
        name,
        digits,
        can_go,
    })
}

fn all_words() -> String {
    WORDS.map(|[name, _]| format!("{{{name}}}")).join(" ")
}

/// With zeros before the number with which it begins, if it does.
fn with_digits(text: &str, digits: usize) -> String {
    let has = text.bytes().take_while(u8::is_ascii_digit).count();
    let zeros = if has == 0 {
        0
    } else {
        digits.saturating_sub(has)
    };
    "0".repeat(zeros) + text
}

fn can_be(letter: char) -> bool {
    !letter.is_control() && !"<>:\"/\\|?*\u{2028}\u{2029}".contains(letter)
}

/// The nearest name that every computer takes, with nothing after it or an ending.
pub fn for_files(text: &str) -> String {
    let mut is = text.replace(|letter| !can_be(letter), "_");
    if is.len() > LONGEST {
        is.truncate(is.floor_char_boundary(LONGEST));
    }
    // Windows leaves spaces and dots at the end away, so what is there is called otherwise then.
    is.truncate(is.trim_end_matches([' ', '.']).len());
    // With a dot in front nobody sees it on other computers.
    if is.starts_with('.') {
        is.replace_range(..1, "_");
    }
    let first = is.split('.').next().unwrap_or_default();
    let (before, name) = (first.len(), first.trim_end().to_ascii_uppercase());
    let has_number = |port: &&str| {
        let mut rest = name.strip_prefix(*port).unwrap_or_default().chars();
        matches!((rest.next(), rest.next()), (Some(n), None) if PORT_NUMBERS.contains(n))
    };
    if name.is_empty() || DEVICES.contains(&&*name) || PORTS.iter().any(|port| has_number(&port)) {
        is.insert(before, '_');
    }
    is
}

/// Says so when two would be called the same. Some computers do not tell large letters from
/// small ones. Each is its name and what is called so.
pub fn all_differ<'a>(names: impl Iterator<Item = (&'a str, String)>) -> Done {
    let mut all: BTreeMap<String, String> = BTreeMap::new();
    for (name, of) in names {
        if let Some(other) = all.insert(name.to_lowercase(), of.clone()) {
            let why = format!("the files of {other} and {of} would both be called \"{name}\"");
            return Err(Refusal::bad(why).fix("put {shot} into the template, or change a number"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(word: Word) -> String {
        let is = match word.name {
            "project" => "Two: shots",
            "film" if !word.can_go => "Film",
            "scene" => "12A",
            "shot" => "0040",
            "version" => "7",
            _ => "",
        };
        is.into()
    }

    #[test]
    fn a_template_is_filled_in() {
        for (template, name) in [
            ("{scene:3}-{shot:4}", "012A-0040"),
            ("{씬:3}-{샷:4}", "012A-0040"),
            ("{shot:9}", "000000040"),
            ("{ shot : 2 }", "0040"),
            ("{project}", "Two_ shots"),
            ("{project}[ {film}][ {part}]", "Two_ shots"),
            ("{project} {film}", "Two_ shots Film"),
            ("{shot}[ v{version:3}]", "0040 v007"),
            ("{{a}} [[b]] {shot}", "{a} [b] 0040"),
            ("{name}", "_"),
            ("{film}.", "Film"),
        ] {
            let is = Template::read(template).unwrap().fill(&said);
            assert_eq!(is.0, name, "{template}");
        }
    }

    /// Which letter is wrong.
    #[test]
    fn what_is_wrong_in_a_template_is_found() {
        for (template, at, why) in [
            ("{shot", 1, "missing"),
            ("a {shop}", 4, "\"shop\""),
            ("한{샷:0}", 5, "digits"),
            ("{shot:}", 7, "digits"),
            ("{shot:12}", 7, "digits"),
            ("{shot}/{name}", 7, "no name"),
            ("{shot}}", 7, "no {"),
            ("{shot}]", 7, "no ["),
            ("[{shot}[{name}]]", 8, "in another"),
            ("{shot}[ {name}", 7, "its ]"),
            ("{shot}[ a]", 7, "no word"),
        ] {
            let said = Template::read(template).unwrap_err().say;
            let starts = format!("letter {at} of \"{template}\" is wrong: ");
            assert!(said.starts_with(&starts) && said.contains(why), "{said}");
        }
        assert!(Template::read("").is_err());
        assert!(Template::read("film").unwrap_err().say.contains("no word"));
    }

    /// The rules of Windows, which has the most.
    fn is_fine(name: &str) -> bool {
        let first = name.split('.').next().unwrap().trim_end().to_uppercase();
        let is_port = |port: &str| {
            let rest = first.strip_prefix(port);
            rest.is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
        };
        !name.is_empty()
            && name.len() <= 200
            && !name.starts_with('.')
            && !name.ends_with(['.', ' '])
            && !name.contains(|x: char| x < ' ' || "<>:\"/\\|?*".contains(x))
            && !["CON", "PRN", "AUX", "NUL"].contains(&&*first)
            && !is_port("COM")
            && !is_port("LPT")
    }

    #[test]
    fn every_computer_takes_the_names() {
        for (text, name) in [
            ("012-0040", "012-0040"),
            ("샷 하나", "샷 하나"),
            ("con", "con_"),
            ("Aux.wav", "Aux_.wav"),
            ("nul .x", "nul _.x"),
            ("COM¹", "COM¹_"),
            ("COM10", "COM10"),
            ("LPT0", "LPT0_"),
            ("a/b:c", "a_b_c"),
            ("end. . ", "end"),
            (".hidden", "_hidden"),
            ("...", "_"),
            ("", "_"),
            ("a\tb\u{7f}", "a_b_"),
        ] {
            assert_eq!(for_files(text), name, "{text:?}");
            assert!(is_fine(name), "{name}");
        }
        let long = for_files(&"긴".repeat(300));
        assert!(long.len() > 190 && is_fine(&long));
        // Whatever somebody writes, and doing it again changes nothing.
        let mut dice = crate::tests::random::Dice(102);
        let letters: Vec<char> = "conmlptaux019¹.. _-/\\:*?\"<>|\t\u{85}é한"
            .chars()
            .collect();
        for _ in 0..200_000 {
            let long = dice.below(9);
            let text: String = (0..long)
                .map(|_| letters[dice.below(letters.len())])
                .collect();
            let name = for_files(&text);
            assert!(is_fine(&name), "{text:?} became {name:?}");
            assert_eq!(for_files(&name), name, "{text:?}");
        }
    }

    #[test]
    fn two_files_with_one_name_are_told() {
        let all = |names: [&'static str; 2]| all_differ(names.into_iter().map(|n| (n, n.into())));
        assert!(all(["a", "b"]).is_ok());
        assert!(all(["12A", "12a"]).unwrap_err().say.contains("12A and 12a"));
    }
}
