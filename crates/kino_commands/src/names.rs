//! What people call things.

use std::borrow::Cow;

use crate::args::Args;
use crate::envelope::Refusal;
use crate::shape::{Shape, Shaped};
use crate::work::Done;

/// How many letters a name can have.
pub const LETTERS: usize = 200;

/// A name as it is kept: one line, without anything empty around it, and written in the same way
/// whatever keyboard or file system it came from.
pub struct Called(pub String);

impl Called {
    /// The name of something that is called nothing else, so that it has to have one.
    pub fn some(self) -> Done<String> {
        if self.0.is_empty() {
            let why = "a name has at least one letter";
            return Err(Refusal::bad(why).fix("write what it is called"));
        }
        Ok(self.0)
    }
}

impl Shaped for Called {
    const SHAPE: Shape = Shape::Text;
    fn read(args: &mut Args, name: &str) -> Done<Option<Self>> {
        let Some(given) = args.maybe::<String>(name)? else {
            return Ok(None);
        };
        let breaks = |letter: char| letter.is_control() || "\u{2028}\u{2029}".contains(letter);
        let is = given.replace("\r\n", " ").replace(breaks, " ");
        let mut is = composed(is.trim()).into_owned();
        if is.chars().all(|letter| letter == ' ' || is_unseen(letter)) {
            is.clear();
        }
        let letters = is.chars().count();
        if letters > LETTERS {
            let why = format!("\"{name}\" has {letters} letters");
            return Err(Refusal::range(why).fix(format!("a name has up to {LETTERS} letters")));
        }
        Ok(Some(Self(is)))
    }
}

/// Whether nobody sees anything of this letter alone. Such ones come along from pages, and are
/// needed between others: some join them.
fn is_unseen(letter: char) -> bool {
    matches!(letter,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}'
        | '\u{feff}' | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e0fff}')
}

/// How a browser puts letters together. It has the tables for that already, which would be as
/// large as all commands about entities.
#[cfg(target_arch = "wasm32")]
pub static COMPOSE: std::sync::OnceLock<fn(&str) -> String> = std::sync::OnceLock::new();

/// The normalization form C of Unicode. A file from a Mac often has every part of a syllable for
/// itself, which looks the same and is another text.
pub fn composed(text: &str) -> Cow<'_, str> {
    // Nothing below this is ever put together with what comes before it.
    if text.chars().all(|letter| letter < '\u{300}') {
        return text.into();
    }
    #[cfg(not(target_arch = "wasm32"))]
    let is = Some(unicode_normalization::UnicodeNormalization::nfc(text).collect());
    #[cfg(target_arch = "wasm32")]
    let is = COMPOSE.get().map(|compose| compose(text));
    is.map_or(text.into(), Cow::Owned)
}
