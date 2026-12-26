//! JSON that keeps what an ordinary reader forgets: the line of every value, the text of every
//! number, and the order of names nobody here knows.

use std::fmt::{self, Write};

use serde::Deserializer;
use serde::de::{MapAccess, Visitor};
use serde_json::value::RawValue;

use crate::field::{Field, made};

/// A value, and the line of the file it began on.
#[derive(Clone, Debug)]
pub struct Json {
    /// Counted from 1. It is 0 when the value was not read from a file.
    pub line: u32,
    /// The value itself.
    pub is: Is,
}

/// The kinds of value a file can hold.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub enum Is {
    Nothing,
    Bool(bool),
    /// As it stands in the file, so that no digit is lost.
    Number(String),
    Text(String),
    List(Vec<Json>),
    /// In the order of the file.
    Object(Vec<(String, Json)>),
}

impl Is {
    /// The text, when it is one.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        if let Self::Text(text) = self {
            Some(text)
        } else {
            None
        }
    }
    pub(crate) fn number(&self) -> Option<&str> {
        if let Self::Number(text) = self {
            Some(text)
        } else {
            None
        }
    }
    /// The entries, when it is a list.
    #[must_use]
    pub fn list(&self) -> Option<&[Json]> {
        if let Self::List(all) = self {
            Some(all)
        } else {
            None
        }
    }
}

/// Where a value stands is not part of what it is.
impl PartialEq for Json {
    fn eq(&self, other: &Self) -> bool {
        self.is == other.is
    }
}

impl Default for Json {
    fn default() -> Self {
        Is::Nothing.into()
    }
}

impl From<Is> for Json {
    fn from(is: Is) -> Self {
        Self { line: 0, is }
    }
}

/// Why something could not be read, or was read but cannot be used yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// Counted from 1. It is 0 when it is not about a file.
    pub line: u32,
    /// The field it is about.
    pub name: Option<String>,
    /// The end of the sentence that begins with the name.
    pub why: String,
}

impl Problem {
    pub(crate) fn new(line: u32, why: impl Into<String>) -> Self {
        let (name, why) = (None, why.into());
        Self { line, name, why }
    }

    /// Says which field it is about. The innermost one wins.
    #[must_use]
    pub fn named(mut self, name: &str) -> Self {
        self.name.get_or_insert_with(|| name.into());
        self
    }
}

impl From<Box<Self>> for Problem {
    fn from(problem: Box<Self>) -> Self {
        *problem
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.name {
            Some(name) => write!(f, "\"{name}\" {}", self.why),
            None => f.write_str(&self.why),
        }
    }
}

/// Deeper than any project, and far from what would overflow the stack.
const DEEPEST: u32 = 128;

/// So much deeper is a value from a file inside a line of a journal.
const WRAPPED: u32 = 8;

/// Reads one value. `line` is the number of the first line of `text`.
pub fn read(text: &str, line: u32) -> Result<Json, Problem> {
    read_to(text, line, DEEPEST)
}

fn read_to(text: &str, line: u32, deepest: u32) -> Result<Json, Problem> {
    let whole: &RawValue = serde_json::from_str(text).map_err(|e| wrong(&e, line))?;
    Lines { text, line }.read(whole, deepest)
}

fn wrong(error: &serde_json::Error, first: u32) -> Problem {
    let why = error.to_string();
    let why = why.split(" at line ").next().unwrap_or_default();
    Problem::new(first + (error.line() as u32).saturating_sub(1), why)
}

/// What is left of a text, and the line it begins on.
struct Lines<'a> {
    text: &'a str,
    line: u32,
}

impl<'a> Lines<'a> {
    /// `raw` is a later part of the text.
    fn read(&mut self, raw: &'a RawValue, deepest: u32) -> Result<Json, Problem> {
        let raw = raw.get();
        let before = raw.as_ptr() as usize - self.text.as_ptr() as usize;
        let (before, rest) = self.text.split_at(before);
        self.text = rest;
        self.line += before.bytes().filter(|byte| *byte == b'\n').count() as u32;

        let line = self.line;
        let wrong = |e: serde_json::Error| wrong(&e, line);
        let mut inside = Lines { text: raw, line };
        let mut read = |one| match deepest {
            0 => Err(Problem::new(line, "nested too deeply")),
            _ => inside.read(one, deepest - 1),
        };
        let is = match raw.as_bytes() {
            [b'"', ..] => Is::Text(serde_json::from_str(raw).map_err(wrong)?),
            [b'[', ..] => {
                let all: Vec<&RawValue> = serde_json::from_str(raw).map_err(wrong)?;
                Is::List(all.into_iter().map(read).collect::<Result<_, _>>()?)
            }
            [b'{', ..] => {
                let mut reader = serde_json::Deserializer::from_str(raw);
                let all = reader.deserialize_map(Fields).map_err(wrong)?;
                let all = all
                    .into_iter()
                    .map(|(name, one)| Ok::<_, Problem>((name, read(one)?)));
                let all: Vec<(String, Json)> = all.collect::<Result<_, _>>()?;
                let mut names: Vec<_> = all.iter().map(|(name, v)| (name, v.line)).collect();
                kino_math::sort_by(&mut names, Ord::cmp);
                if let Some(two) = names.windows(2).find(|two| two[0].0 == two[1].0) {
                    return Err(Problem::new(two[1].1, "is there twice").named(two[1].0));
                }
                Is::Object(all)
            }
            b"null" => Is::Nothing,
            b"true" => Is::Bool(true),
            b"false" => Is::Bool(false),
            _ => Is::Number(raw.into()),
        };
        Ok(Json { line, is })
    }
}

/// All fields of a group, also those that are there twice.
struct Fields;

impl<'a> Visitor<'a> for Fields {
    type Value = Vec<(String, &'a RawValue)>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a group in { }")
    }

    fn visit_map<A: MapAccess<'a>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut all = Vec::new();
        while let Some(field) = map.next_entry()? {
            all.push(field);
        }
        Ok(all)
    }
}

impl Json {
    /// Reads one value. `line` is the number of the first line of `text`.
    ///
    /// # Errors
    /// When it is not JSON.
    pub fn read(text: &str, line: u32) -> Result<Self, Problem> {
        read(text, line)
    }

    /// What a group has under this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Self> {
        let Is::Object(all) = &self.is else {
            return None;
        };
        all.iter().find(|(is, _)| is == name).map(|(_, one)| one)
    }

    /// Reads a line this program wrote itself, around values that came from files.
    ///
    /// # Errors
    /// When it is not JSON.
    pub fn read_wrapped(text: &str) -> Result<Self, Problem> {
        read_to(text, 1, DEEPEST + WRAPPED)
    }

    /// The value this stands for.
    ///
    /// # Errors
    /// When it is no such value.
    pub fn to<T: Field + Default>(self) -> Result<T, Problem> {
        made(self, &mut Vec::new())
    }

    /// The bytes it holds besides itself.
    #[must_use]
    pub fn heap(&self) -> usize {
        match &self.is {
            Is::Nothing | Is::Bool(_) => 0,
            Is::Number(text) | Is::Text(text) => text.capacity(),
            Is::List(all) => {
                all.capacity() * size_of::<Self>() + all.iter().map(Self::heap).sum::<usize>()
            }
            Is::Object(all) => {
                let inside = all.iter().map(|(name, one)| name.capacity() + one.heap());
                all.capacity() * size_of::<(String, Self)>() + inside.sum::<usize>()
            }
        }
    }

    /// Writes everything on one line, without spaces.
    pub fn write_line(&self, out: &mut String) {
        self.write(out, None);
        out.push('\n');
    }

    /// Writes it over several lines, so that one point or one key is one line.
    pub fn write_file(&self, out: &mut String) {
        self.write(out, Some(0));
        out.push('\n');
    }

    /// `at` is how far it stands to the right in a file, and `None` where all is on one line.
    fn write(&self, out: &mut String, at: Option<usize>) {
        match &self.is {
            Is::Nothing => out.push_str("null"),
            Is::Bool(yes) => out.push_str(if *yes { "true" } else { "false" }),
            // What was calculated from huge numbers can be none, and one of them would make all of
            // it unreadable. Nothing like that gets into a file.
            Is::Number(text) if !is_number(text) => out.push_str("null"),
            Is::Number(text) => out.push_str(text),
            Is::Text(text) => string(text, out),
            Is::List(all) => {
                let at = at.filter(|_| self.levels(2) > 1);
                group(out, ['[', ']'], at, all, |out, one, at| one.write(out, at));
            }
            Is::Object(all) => {
                let at = at.filter(|at| *at == 0 || self.levels(3) > 2);
                group(out, ['{', '}'], at, all, |out, (name, one), at| {
                    string(name, out);
                    out.push_str(if at.is_some() { ": " } else { ":" });
                    one.write(out, at);
                });
            }
        }
    }

    /// How many groups are inside each other, counted no further than `most`.
    fn levels(&self, most: u32) -> u32 {
        let deepest = match &self.is {
            _ if most == 0 => return 0,
            Is::List(all) => all.iter().map(|one| one.levels(most - 1)).max(),
            Is::Object(all) => all.iter().map(|(_, one)| one.levels(most - 1)).max(),
            _ => return 0,
        };
        1 + deepest.unwrap_or(0)
    }
}

fn group<T>(
    out: &mut String,
    [open, close]: [char; 2],
    at: Option<usize>,
    all: &[T],
    one: impl Fn(&mut String, &T, Option<usize>),
) {
    let line = |out: &mut String, at: Option<usize>| {
        if let Some(at) = at {
            out.push('\n');
            out.extend(std::iter::repeat_n("  ", at));
        }
    };
    let inside = at.map(|at| at + 1);
    out.push(open);
    for (i, each) in all.iter().enumerate() {
        out.push_str(if i > 0 { "," } else { "" });
        line(out, inside);
        one(out, each, inside);
    }
    if !all.is_empty() {
        line(out, at);
    }
    out.push(close);
}

/// Whether a file can hold the text of a number: not what stands for none, or for one without end.
pub(crate) fn is_number(text: &str) -> bool {
    text.trim_start_matches('-').starts_with(char::is_numeric)
}

fn string(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            // Writing into a text cannot fail.
            c if c < ' ' => _ = write!(out, "\\u{:04x}", u32::from(c)),
            c => out.push(c),
        }
    }
    out.push('"');
}
