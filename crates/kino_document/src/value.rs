use kino_math::{Time, color::Space};

use crate::field::{Field, Inside, Notes, Plain, Read, made, record};
use crate::json::{Is, Json, Problem};
use crate::keyable::{KEYS, Keyed};
use crate::scene_records::Anchor;

/// A value that may change with time. An expression or a rule is not calculated yet.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub enum Value<T> {
    Fixed(T),
    Keys(Keys<T>),
    Formula(Formula),
    Rule(FromRule),
}

record! {
    /// Values at moments, and what is between them follows.
    Keys<T> { keys: Vec<Key<T>>, }
    /// The value `v` at the moment `t`. `in` and `out` are handles, as far from the key as they
    /// say. `kind` is what the key is for: `key`, `between` or `hold`. `shape` is how it goes on
    /// from here to the next one: `auto`, `line`, `step`, `jump` or `free`. `step` waits and is
    /// the next value when its moment comes, `jump` is it right after this moment. With an
    /// `anchor`, `t` is where that was found last.
    Key<T> {
        t: Time, v: T, r#in as "in": Option<Handle<T>> = None, out: Option<Handle<T>> = None,
        kind: String = "key".into() => asleep, shape: String = "auto".into(),
        pose: Option<String> = None => asleep, anchor: Option<Anchor> = None => asleep,
    }
    Handle<T> { t: Time, v: T, }
    /// An expression such as `sin(t*2)*0.3`. Its text is not checked yet.
    Formula { f: String, }
    /// The result of the rule with this id.
    FromRule { from: String, }
}

impl<T> Value<T> {
    /// The value, when it is the same at any time.
    #[must_use]
    pub fn fixed(&self) -> Option<&T> {
        if let Self::Fixed(value) = self {
            Some(value)
        } else {
            None
        }
    }
}

impl<T: Default> Default for Value<T> {
    fn default() -> Self {
        Self::Fixed(T::default())
    }
}

/// Which field says how a value changes, if it does, and notes that this is not calculated yet.
/// Whoever knows whose keys they are takes that back, see [`crate::keyable::calculated`].
fn change(json: &Json, notes: &mut Notes) -> Result<Option<&'static str>, Problem> {
    let kinds = [
        ("keys", KEYS),
        ("f", "is an expression, which is not calculated yet"),
        ("from", "comes from a rule, which is not calculated yet"),
    ];
    let has =
        |kind| matches!(&json.is, Is::Object(all) if all.iter().any(|(name, _)| name == kind));
    let mut found = kinds.into_iter().filter(|(kind, _)| has(*kind));
    let Some((kind, what)) = found.next() else {
        return Ok(None);
    };
    if found.next().is_some() {
        return Err(Problem::new(
            json.line,
            "should have only one of keys, f and from",
        ));
    }
    notes.push(Problem::new(json.line, what));
    Ok(Some(kind))
}

impl<T: Field + Default + 'static> Field for Value<T> {
    fn read(&mut self, json: Json, notes: &mut Notes) -> Read {
        *self = match change(&json, notes)? {
            None => Self::Fixed(made(json, notes)?),
            Some("keys") => Self::Keys(made(json, notes)?),
            Some("f") => Self::Formula(made(json, notes)?),
            Some(_) => Self::Rule(made(json, notes)?),
        };
        Ok(())
    }

    fn write(&self) -> Json {
        match self {
            Self::Fixed(value) => value.write(),
            Self::Keys(keys) => keys.write(),
            Self::Formula(formula) => formula.write(),
            Self::Rule(rule) => rule.write(),
        }
    }

    fn keyed(&self) -> Option<Keyed> {
        T::default().keyed()
    }

    fn inside(&mut self) -> Inside<'_> {
        Inside::Changing(match self {
            Self::Fixed(value) => return value.inside(),
            Self::Keys(keys) => keys,
            Self::Formula(formula) => formula,
            Self::Rule(rule) => rule,
        })
    }

    #[cfg(test)]
    fn shape(to: &mut crate::shape::Shapes) -> String {
        let is = T::shape(to);
        let (keys, formula) = (Keys::<T>::shape(to), Formula::shape(to));
        let or = format!(
            "{is}, keys: {keys}, f: {formula}, from: {}",
            FromRule::shape(to)
        );
        to.by_hand(&format!("Value<{is}>"), &or)
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut crate::tests::Random) {
        *self = match random.below(4) {
            0 => Self::Fixed(random.any()),
            1 => Self::Keys(random.any()),
            2 => Self::Formula(random.any()),
            _ => Self::Rule(random.any()),
        };
    }
}

/// A color such as `{"space":"srgb","v":[0.5,0,0]}`. The spaces are those of [`Space::ALL`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    /// What the numbers mean.
    pub space: Space,
    /// Red, green and blue.
    pub v: [f64; 3],
    /// How bright 1 is on a screen, which is 100 when nobody said.
    pub nits: Option<f64>,
}

/// A [`Color`] as it is written, also when only a newer version knows what it is. It is white when
/// nobody says anything.
#[derive(Clone, Debug, PartialEq)]
pub struct Tone(pub Json);

impl Default for Tone {
    fn default() -> Self {
        let one = || Is::Number("1".into()).into();
        let all = vec![
            ("space".into(), Is::Text("srgb".into()).into()),
            ("v".into(), Is::List(vec![one(), one(), one()]).into()),
        ];
        Self(Is::Object(all).into())
    }
}

impl Field for Tone {
    fn read(&mut self, json: Json, notes: &mut Notes) -> Read {
        self.0.read(json, notes)
    }
    fn write(&self) -> Json {
        self.0.write()
    }
    fn keyed(&self) -> Option<Keyed> {
        Some(Keyed::Color)
    }
    fn inside(&mut self) -> Inside<'_> {
        self.0.inside()
    }
    #[cfg(test)]
    fn shape(_: &mut crate::shape::Shapes) -> String {
        "Color".into()
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut crate::tests::Random) {
        self.0.scramble(random);
    }
}

impl Color {
    /// `None` when it is no color, or one of a space that is not known here.
    #[must_use]
    pub fn of(json: &Json) -> Option<Self> {
        let nits = match json.get("nits") {
            Some(nits) => Some(f64::of(&nits.is)?),
            None => None,
        };
        Some(Self {
            space: Space::named(json.get("space")?.is.text()?)?,
            v: Plain::of(&json.get("v")?.is)?,
            nits,
        })
    }
}
