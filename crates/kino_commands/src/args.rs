use kino_document::range::Limit;
use kino_document::{Field, Is, Json};

use crate::envelope::{Code, Refusal};
use crate::work::Done;

/// The fields of a group, taken out one after another. What is left at the end is a mistake.
pub struct Args(Vec<(String, Json)>);

impl Args {
    /// # Errors
    /// When it is no group.
    pub fn new(json: Json) -> Done<Self> {
        match json.is {
            Is::Object(all) => Ok(Self(all)),
            _ => Err(Refusal::bad("what a command needs is a group in { }")),
        }
    }

    /// Whether it is there, also as `null`.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.0.iter().any(|(is, _)| is == name)
    }

    /// As it came. `null` is the same as nothing.
    pub fn raw(&mut self, name: &str) -> Option<Json> {
        let at = self.0.iter().position(|(is, _)| is == name)?;
        Some(self.0.remove(at).1).filter(|json| json.is != Is::Nothing)
    }

    /// Makes sure that a text is one of those there are. Otherwise a word that is typed wrong
    /// would be taken as something that nobody said.
    ///
    /// # Errors
    /// When it is another one.
    pub fn one_of(&self, name: &str, all: &[&'static str]) -> Done {
        let is = self.0.iter().find(|(is, _)| is == name);
        let is = is.and_then(|(_, json)| json.is.text());
        match is.filter(|is| !all.contains(is)) {
            Some(is) => {
                let why = format!("\"{name}\" cannot be \"{is}\"");
                Err(Refusal::bad(why).fix(either(all)))
            }
            None => Ok(()),
        }
    }

    /// `None` when it is not there.
    ///
    /// # Errors
    /// When it is there and wrong.
    pub fn maybe<T: Field + Default>(&mut self, name: &str) -> Done<Option<T>> {
        let mut value = T::default();
        Ok(self.read(name, &mut value)?.then_some(value))
    }

    /// Says whether it was there. Written once for all types, which keeps the engine small.
    fn read(&mut self, name: &str, to: &mut dyn Field) -> Result<bool, Refusal> {
        let Some(json) = self.raw(name) else {
            return Ok(false);
        };
        let read = to.read(json, &mut Vec::new());
        read.map_err(|problem| problem.named(name))?;
        Ok(true)
    }

    /// # Errors
    /// When it is wrong or not there.
    pub fn take<T: Field + Default>(&mut self, name: &str) -> Done<T> {
        self.maybe(name)?.ok_or_else(|| missing(name))
    }

    /// # Errors
    /// When something is left that nobody asked for.
    pub fn end(&self) -> Done {
        match self.0.first() {
            Some((name, _)) => Err(Refusal::bad(format!("\"{name}\" is not known here"))),
            None => Ok(()),
        }
    }
}

/// Refuses the first of what goes beyond a limit.
pub fn within(all: Vec<Limit>) -> Done {
    let Some(first) = all.into_iter().next() else {
        return Ok(());
    };
    // What cannot be read, or has another form.
    let code = match first.name {
        "sky.color" | "sky.nits" | "value.color" | "value.nits" | "value.number"
        | "value.switch" | "value.factor" | "value.direction" | "timecode" | "stay.least"
        | "word" | "item" => Code::BadValue,
        _ => Code::OutOfRange,
    };
    Err(Refusal::new(code, first.say).fix(first.fix))
}

/// `x, y or z`.
fn either(all: &[&'static str]) -> String {
    let word = |word: &&'static str| if word.is_empty() { "\"\"" } else { word };
    let all: Vec<_> = all.iter().map(word).collect();
    match &all[..] {
        [all @ .., last] if !all.is_empty() => format!("{} or {last}", all.join(", ")),
        _ => all.concat(),
    }
}

pub fn missing(name: &str) -> Refusal {
    Refusal::bad(format!("\"{name}\" is missing"))
}
