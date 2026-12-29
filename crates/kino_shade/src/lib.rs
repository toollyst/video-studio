//! What a surface is like, and what it does with light.
//!
//! A paint only says the first: it is a text in WGSL with a function `surface`, and with a
//! function `push` when it moves the surface too. It never sees a light, a camera or a shadow,
//! so whoever calculates the light can do that in another way and the paint stays as it is.
//! Nothing here needs a graphics card.

use std::collections::BTreeSet;

mod bare;
#[cfg(test)]
mod by_hand;
#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests;

#[doc(hidden)]
pub use bare::{as_text, bare};

/// The two types that a paint knows.
const WORDS: &str = wgsl!("words.wgsl");

/// What pictures say about a surface.
const MAPS: &str = wgsl!("maps.wgsl");
/// The same for a surface without any. A card without real branches would do all of it.
const NO_MAPS: &str = "
fn kino_pictured(own: Surface, takes: vec2u, place: vec3f, uv: vec2f) -> Surface { return own; }
";

/// Calculates the light as well as this version can. Like [`PLAIN`] and [`CHECKS`] it is a
/// function `kino_ready`, with all that is the same for every light, and `kino_from` for one.
pub const LIGHT: &str = wgsl!("light.wgsl");
/// Calculates it as simply as possible, for as long as the shader of a paint is not ready.
pub const PLAIN: &str = wgsl!("plain.wgsl");
/// Shows that a paint is wrong.
pub const CHECKS: &str = wgsl!("checks.wgsl");

/// How much of the light from all around a rough mirror sends back: 32 rows of 32 pairs of
/// numbers with 16 bits, the low ones first. See [`split`].
const SPLIT: &[u8; 4096] = include_bytes!("split.bin");

/// How many numbers a row and a column of [`split`] have.
pub const SPLIT_SIDE: u32 = 32;

/// The table that [`LIGHT`] looks into: two numbers for the angle (0.01 + 0.99 i / 31)², as a
/// cosine, and the roughness j / 31, with i going first. The first one counts for the light that is sent
/// back straight on, the second one for that at the edge.
pub fn split() -> impl Iterator<Item = [f32; 2]> {
    let numbers = |two: &[u8; 4]| {
        let [a, b, c, d] = *two;
        [[a, b], [c, d]].map(|x| f32::from(u16::from_le_bytes(x)) / 65535.0)
    };
    SPLIT.as_chunks::<4>().0.iter().map(numbers)
}

/// A program that says what a surface is like at each of its points.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paint {
    /// What it is called when something is wrong with it.
    pub name: String,
    /// Has `fn surface(at: Point, own: Surface) -> Surface`, where `own` is what the material
    /// says, and may have `fn push(at: Point) -> vec3f`, in metres in the space of the thing.
    pub text: String,
}

impl Default for Paint {
    /// The surface is what the material says.
    fn default() -> Self {
        Self {
            name: String::new(),
            text: "fn surface(at: Point, own: Surface) -> Surface { return own; }".into(),
        }
    }
}

/// Why a paint cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wrong {
    /// The line in its text. The first one is 1.
    pub line: u32,
    /// What is wrong there, in one line.
    pub why: String,
}

/// A paint as whole programs. It comes first in both, so its lines have the same numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Programs {
    /// The paint and the two types it knows, and nothing else. What is wrong with this is the
    /// fault of the paint: names of lights or cameras are unknown here.
    pub alone: String,
    /// What draws with it.
    pub whole: String,
    /// The last line of the paint, and the one where `surface` is.
    lines: (u32, u32),
}

impl Paint {
    /// Whether it pushes the surface to where the shape has none.
    #[must_use]
    pub fn pushes(&self) -> bool {
        defined(&words(&self.text)).any(|word| word.text == "push")
    }

    /// Whether it can say that nothing is somewhere on the surface.
    #[must_use]
    pub fn cuts(&self) -> bool {
        words(&self.text).iter().any(|word| word.text == "opacity")
    }

    /// Puts the paint in front of `light`, which is one of the constants here, and `rest`, which
    /// draws with both. Only with `pictured` there can be pictures on the surface. Nothing is wrong
    /// with one of the two that is not with the other.
    ///
    /// # Errors
    /// When the paint does what only the rest may do. Whether it is good WGSL shows when a
    /// graphics card reads the programs.
    pub fn programs(&self, light: &str, rest: &str, pictured: bool) -> Result<Programs, Wrong> {
        let words = words(&self.text);
        check(&words, &[WORDS, MAPS, light, rest])?;
        let has = |name| defined(&words).find(|word| word.text == name);
        let line = has("surface").map(|word| word.line).ok_or(Wrong {
            line: 1,
            why: "there is no fn surface".into(),
        })?;
        let push = match has("push") {
            Some(_) => "",
            None => "fn push(at: Point) -> vec3f { return vec3f(); }",
        };
        let before = format!("{}\n{push}\n{WORDS}", self.text);
        // Whether the two functions are what they should be.
        let uses = "fn kino_uses(at: Point, own: Surface) -> Surface {
            var is = surface(at, own);
            is.normal += push(at);
            return is;
        }";
        let maps = if pictured { MAPS } else { NO_MAPS };
        Ok(Programs {
            alone: format!("{before}{uses}"),
            whole: format!("{before}{maps}{light}{rest}"),
            lines: (1 + self.text.matches('\n').count() as u32, line),
        })
    }
}

impl Programs {
    /// What the graphics card found, in words for whoever wrote the paint.
    #[must_use]
    pub fn wrong(&self, line: Option<u32>, said: &str) -> Wrong {
        let (last, surface) = self.lines;
        // What is wrong after the last line is that something fits a function of the paint not.
        let line = line.filter(|line| (1..=last).contains(line));
        Wrong {
            line: line.unwrap_or(surface),
            why: one_line(said),
        }
    }
}

/// The part that says why of what can be many lines with pieces of the program in them.
fn one_line(said: &str) -> String {
    let lines = || said.lines().map(str::trim);
    let parsing = lines().find_map(|line| Some(line.split_once("parsing error:")?.1));
    let last = lines()
        .filter_map(|line| line.strip_prefix("= "))
        .next_back();
    let first = lines().find(|line| !line.is_empty());
    let why = parsing.or(last).or(first).unwrap_or("it is not good WGSL");
    why.trim().to_string()
}

/// A name, or one other character.
struct Word<'a> {
    text: &'a str,
    line: u32,
    /// How many brackets are open around it.
    deep: i32,
}

/// Everything in a program but the spaces and the comments.
fn words(program: &str) -> Vec<Word<'_>> {
    let (mut all, mut line, mut deep, mut rest) = (Vec::new(), 1, 0, program);
    while let Some(first) = rest.chars().next() {
        let long = if rest.starts_with("//") {
            rest.find(ends_line).unwrap_or(rest.len())
        } else if rest.starts_with("/*") {
            comment(rest)
        } else {
            let in_name = |c: char| c == '_' || c.is_alphanumeric();
            let name = rest.find(|c| !in_name(c)).unwrap_or(rest.len());
            name.max(first.len_utf8())
        };
        let (text, after) = rest.split_at(long);
        deep -= i32::from(matches!(first, ')' | '}' | ']'));
        if !(first.is_whitespace() || text.starts_with("//") || text.starts_with("/*")) {
            all.push(Word { text, line, deep });
        }
        deep += i32::from(matches!(first, '(' | '{' | '['));
        line += text.matches('\n').count() as u32;
        rest = after;
    }
    all
}

/// All that ends a line in WGSL.
fn ends_line(c: char) -> bool {
    matches!(
        c,
        '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

/// How long the comment is that begins here. There can be others in it.
fn comment(text: &str) -> usize {
    let (mut at, mut open) = (0, 0);
    while let Some(next) = text[at..].find(['/', '*']) {
        at += next;
        let step = match text.get(at..at + 2) {
            Some("/*") => 1,
            Some("*/") => -1,
            _ => 0,
        };
        open += step;
        at += if step == 0 { 1 } else { 2 };
        if open == 0 {
            return at;
        }
    }
    text.len()
}

/// The names that are there for the whole program.
fn defined<'a>(words: &'a [Word<'a>]) -> impl Iterator<Item = &'a Word<'a>> {
    let begins = words.iter().enumerate().filter(|(_, word)| {
        word.deep == 0 && ["fn", "const", "var", "struct", "alias"].contains(&word.text)
    });
    begins.filter_map(|(at, word)| {
        let mut after = words[at + 1..].iter();
        // `var<private> name`
        if word.text == "var" && words.get(at + 1).is_some_and(|word| word.text == "<") {
            after.find(|word| word.text == ">");
        }
        after.next()
    })
}

/// Whether the paint keeps to what it is there for. `ours` are the texts it is put together with.
fn check(words: &[Word], ours: &[&str]) -> Result<(), Wrong> {
    let wrong = |word: &Word, why: &str| {
        let (line, why) = (word.line, format!("\"{}\" {why}", word.text));
        Err(Wrong { line, why })
    };
    for (at, word) in words.iter().enumerate() {
        let next = |n: usize| words.get(at + n).map(|word| word.text);
        match word.text {
            "@" | "enable" | "requires" | "override" | "diagnostic" => {
                return wrong(
                    word,
                    "is not for a paint: it only says what a surface is like",
                );
            }
            "Surface" if next(1) == Some("(") && next(2) != Some(")") => {
                let why = "cannot be listed as a whole: change a copy, as in `var s = own;`";
                return wrong(word, why);
            }
            name if name.starts_with("kino_") => return wrong(word, "is not for a paint"),
            _ => {}
        }
    }
    // What the light is calculated with could be something else otherwise.
    let ours: Vec<_> = ours.iter().map(|text| self::words(text)).collect();
    let mut used = BTreeSet::new();
    for words in &ours {
        for (at, word) in words.iter().enumerate() {
            let calls = words.get(at + 1).is_some_and(|next| next.text == "(");
            let of_type = at > 0 && [":", ">"].contains(&words[at - 1].text);
            if (calls || of_type) && (at == 0 || words[at - 1].text != "@") {
                used.insert(word.text);
            }
        }
    }
    let theirs = ["surface", "push"];
    for word in defined(words) {
        if used.contains(word.text) && !theirs.contains(&word.text) {
            return wrong(word, "is a name that WGSL or the drawing has already");
        }
    }
    Ok(())
}
