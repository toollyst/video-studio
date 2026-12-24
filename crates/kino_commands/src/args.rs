use kino_document::{Color, Field, Is, Json};

use crate::envelope::Refusal;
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

/// Whether `json` is a color this version can read. That of a `surface` only says how much of the
/// light it sends back. `name` is what the color is called where it is written.
pub fn check_color(name: &str, json: Option<&Json>, surface: bool) -> Done {
    let Some(color) = json.and_then(Color::of) else {
        let why = format!("\"{name}\" cannot be read");
        let fix =
            r#"{"space":"srgb","v":[0,0.5,1]}, and the spaces are srgb, p3, acescg and linear"#;
        return Err(Refusal::bad(why).fix(fix));
    };
    if color.nits.is_some_and(|nits| surface || nits <= 0.0) {
        let why = "is how bright a color on the screen is, and more than 0";
        return Err(Refusal::bad(format!("\"nits\" in \"{name}\" {why}")));
    }
    let light = color.space.is_light() && !surface;
    if color.v.iter().any(|x| *x < 0.0 || (*x > 1.0 && !light)) {
        let why = format!("each number of \"{name}\" goes from 0 to 1");
        return Err(Refusal::range(why));
    }
    Ok(())
}

pub fn missing(name: &str) -> Refusal {
    Refusal::bad(format!("\"{name}\" is missing"))
}
