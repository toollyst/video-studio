//! How a value becomes JSON and back, and the one list of fields that makes a record.

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use kino_math::Time;

use crate::json::{Is, Json, Problem};
use crate::keyable::Keyed;
#[cfg(test)]
use crate::{shape::Shapes, tests::Random};

/// What a newer version wrote and this one does not know, by name. Kept and written back.
pub type Unknown = BTreeMap<String, Json>;

/// What was read but is not calculated yet.
pub type Notes = Vec<Problem>;

/// Something that can be written to a file and read back. Records use it as `dyn Field`, so
/// that a new record costs a list of names and not another copy of the code.
pub trait Field {
    /// Becomes what `json` says.
    ///
    /// # Errors
    /// When that is no such value.
    fn read(&mut self, json: Json, notes: &mut Notes) -> Result<(), Problem>;
    /// Becomes what `json` says and nothing else: what it does not say has its usual value then.
    ///
    /// # Errors
    /// When that is no such value. Then nothing has changed.
    fn anew(&mut self, json: Json, notes: &mut Notes) -> Result<(), Problem> {
        self.read(json, notes)
    }
    /// As it stands in a file.
    fn write(&self) -> Json;
    /// Whether there is anything. Only an `Option` can be without.
    fn is_there(&self) -> bool {
        true
    }
    /// What is inside. A group that is not there is made for that, so this is for a copy.
    fn inside(&mut self) -> Inside<'_> {
        Inside::Plain
    }
    /// In which languages it is, when it is a text for people and not empty.
    fn said(&self) -> Option<Said> {
        None
    }
    /// What keys can make of it. `None` when it cannot change with time.
    fn keyed(&self) -> Option<Keyed> {
        None
    }
    /// Says what it looks like in a file, and tells of all records in it.
    #[cfg(test)]
    fn shape(to: &mut Shapes) -> String
    where
        Self: Sized;
    /// Makes it any value it can have.
    #[cfg(test)]
    fn scramble(&mut self, random: &mut Random);
}

/// What a value is made of.
pub enum Inside<'a> {
    /// Fields that are known by name.
    Record(&'a mut dyn Record),
    /// The same, and they say how the value changes with time.
    Changing(&'a mut dyn Record),
    /// A list, each with something inside.
    List(Vec<&'a mut dyn Field>),
    /// Names that anybody can choose, each with fields that are known.
    Named(&'a mut dyn Named),
    /// Names that anybody can choose. A change replaces all of it.
    Free,
    /// Nothing that could be changed alone.
    Plain,
}

/// A text that does not say its language, or the languages in which there is one.
pub enum Said {
    One,
    In(Vec<String>),
}

impl Said {
    pub fn each<'a>(all: impl Iterator<Item = (&'a String, &'a String)>) -> Option<Self> {
        let there = all.filter(|(_, text)| !text.is_empty());
        let there: Vec<String> = there.map(|(language, _)| language.clone()).collect();
        (!there.is_empty()).then_some(Self::In(there))
    }
}

pub fn made<T: Field + Default>(json: Json, notes: &mut Notes) -> Result<T, Problem> {
    let mut value = T::default();
    value.read(json, notes)?;
    Ok(value)
}

fn should_be(wanted: String, line: u32) -> Problem {
    Problem::new(line, format!("should be {wanted}"))
}

/// A value without fields of its own.
pub trait Plain: Sized {
    /// See [`Field::keyed`].
    const KEYED: Option<Keyed> = None;
    /// The end of "should be …".
    const WANTED: &str = "";
    fn wanted() -> String {
        Self::WANTED.into()
    }
    fn of(is: &Is) -> Option<Self>;
    fn to(&self) -> Is;
    /// What it is called where it says what a file looks like.
    #[cfg(test)]
    fn called() -> String;
}

/// The same for a type with a name. After a `+` it also says what is wanted, because not every
/// text or list is one.
macro_rules! called {
    ($name:literal $($also:tt)?) => {
        #[cfg(test)]
        fn called() -> String {
            let name = String::from($name);
            $(let name = name $also &format!(" ({})", Self::wanted());)?
            name
        }
    };
}
pub(crate) use called;

impl<T: Plain> Field for T {
    fn read(&mut self, json: Json, _: &mut Notes) -> Result<(), Problem> {
        *self = T::of(&json.is).ok_or_else(|| should_be(T::wanted(), json.line))?;
        Ok(())
    }
    fn write(&self) -> Json {
        self.to().into()
    }
    fn keyed(&self) -> Option<Keyed> {
        T::KEYED
    }
    #[cfg(test)]
    fn shape(_: &mut Shapes) -> String {
        T::called()
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut Random) {
        *self = random.plain();
    }
}

/// The fields of a record in the order of the file: the name, whether it has to be there, and
/// the value.
pub type Fields<'a> = Vec<(&'static str, bool, &'a dyn Field)>;
/// Before the value, also whether it is only kept: nothing happens because of it yet.
pub type FieldsMut<'a> = Vec<(&'static str, bool, bool, &'a mut dyn Field)>;

pub trait Record {
    fn fields(&self) -> (Fields<'_>, &Unknown);
    fn fields_mut(&mut self) -> (FieldsMut<'_>, &mut Unknown);
}

pub fn object(json: Json) -> Result<Vec<(String, Json)>, Problem> {
    match json.is {
        Is::Object(all) => Ok(all),
        _ => Err(Problem::new(json.line, "should be a group in { }")),
    }
}

pub fn read_record(to: &mut dyn Record, json: Json, notes: &mut Notes) -> Result<(), Problem> {
    let line = json.line;
    let mut from: Unknown = kino_math::map(object(json)?);
    let (fields, unknown) = to.fields_mut();
    for (name, needed, _, field) in fields {
        let noted = notes.len();
        match from.remove(name).filter(|json| json.is != Is::Nothing) {
            Some(json) => field.read(json, notes).map_err(|p| p.named(name))?,
            None if needed => return Err(Problem::new(line, "is missing").named(name)),
            None => {}
        }
        for note in &mut notes[noted..] {
            note.name.get_or_insert_with(|| name.into());
        }
    }
    *unknown = from;
    Ok(())
}

/// `usual` is the same record with nothing in it.
pub fn write_record(record: &dyn Record, usual: &dyn Record) -> Json {
    let (fields, unknown) = record.fields();
    let mut to = Vec::new();
    for ((name, needed, field), (_, _, usual)) in fields.into_iter().zip(usual.fields().0) {
        let json = field.write();
        if needed || json != usual.write() {
            to.push((name.into(), json));
        }
    }
    to.extend(
        unknown
            .iter()
            .map(|(name, json)| (name.clone(), json.clone())),
    );
    to.shrink_to_fit();
    Is::Object(to).into()
}

/// Writes down records once: the fields in the order of the file, each with its usual value.
/// Reading, writing, leaving out what is usual and keeping what is unknown all come from it.
///
/// `name: Type` has to be in the file. `name: Type = usual` is left out when it is `usual`;
/// changing a usual value therefore changes what existing files mean, and needs a new format
/// number. `as "name"` is for names that are written differently in the file. `=> asleep` at the
/// end says that the field is only kept so far. Whoever makes it do something takes that away.
macro_rules! record {
    ($($(#[$about:meta])* $record:ident $(<$t:ident>)? {
        $($field:ident $(as $name:literal)?: $type:ty $(= $usual:expr)? $(=> $asleep:ident)?,)*
    })*) => {
        /// Every name a field has in a file.
        pub const NAMES: &[&str] = &[$($(record!(@name $field $($name)?),)*)*];
        $(
        $(#[$about])*
        #[derive(Clone, Debug, PartialEq)]
        #[allow(missing_docs)]
        pub struct $record $(<$t>)? {
            $(pub $field: $type,)*
            pub unknown: $crate::field::Unknown,
        }
        impl $(<$t: Default>)? Default for $record $(<$t>)? {
            fn default() -> Self {
                Self { $($field: record!(@usual $($usual)?),)* unknown: Default::default() }
            }
        }
        impl $(<$t: $crate::field::Field + Default>)? $crate::field::Record for $record $(<$t>)? {
            fn fields(&self) -> ($crate::field::Fields<'_>, &$crate::field::Unknown) {
                let all: $crate::field::Fields<'_> = vec![$((
                    record!(@name $field $($name)?), record!(@needed $($usual)?), &self.$field,
                ),)*];
                (all, &self.unknown)
            }
            fn fields_mut(&mut self) -> ($crate::field::FieldsMut<'_>, &mut $crate::field::Unknown) {
                let all: $crate::field::FieldsMut<'_> = vec![$((
                    record!(@name $field $($name)?), record!(@needed $($usual)?),
                    record!(@asleep $($asleep)?), &mut self.$field,
                ),)*];
                (all, &mut self.unknown)
            }
        }
        impl $(<$t: $crate::field::Field + Default>)? $crate::field::Field for $record $(<$t>)? {
            fn read(
                &mut self, json: $crate::json::Json, notes: &mut $crate::field::Notes,
            ) -> Result<(), $crate::json::Problem> {
                $crate::field::read_record(self, json, notes)
            }
            fn anew(
                &mut self, json: $crate::json::Json, notes: &mut $crate::field::Notes,
            ) -> Result<(), $crate::json::Problem> {
                *self = $crate::field::made(json, notes)?;
                Ok(())
            }
            fn write(&self) -> $crate::json::Json {
                $crate::field::write_record(self, &Self::default())
            }
            fn inside(&mut self) -> $crate::field::Inside<'_> {
                $crate::field::Inside::Record(self)
            }
            #[cfg(test)]
            fn shape(to: &mut $crate::shape::Shapes) -> String {
                let name = String::from(stringify!($record));
                $(let name = format!("{name}<{}>", <$t as $crate::field::Field>::shape(to));)?
                to.record(name, &Self::default(), |to| {
                    vec![$(<$type as $crate::field::Field>::shape(to),)*]
                })
            }
            #[cfg(test)]
            fn scramble(&mut self, random: &mut $crate::tests::Random) {
                random.record(self);
            }
        }
    )* };
    (@name $field:ident) => { stringify!($field) };
    (@name $field:ident $name:literal) => { $name };
    (@needed) => { true };
    (@needed $usual:expr) => { false };
    (@asleep) => { false };
    (@asleep asleep) => { true };
    (@usual) => { Default::default() };
    (@usual $usual:expr) => { $usual };
}
pub(crate) use record;

/// Kept as it is, not understood.
impl Field for Json {
    fn read(&mut self, json: Json, _: &mut Notes) -> Result<(), Problem> {
        *self = json;
        Ok(())
    }
    fn write(&self) -> Json {
        self.clone()
    }
    fn inside(&mut self) -> Inside<'_> {
        Inside::Free
    }
    #[cfg(test)]
    fn shape(_: &mut Shapes) -> String {
        "Json".into()
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut Random) {
        *self = random.json();
    }
}

impl<T: Field + Default> Field for Option<T> {
    fn read(&mut self, json: Json, notes: &mut Notes) -> Result<(), Problem> {
        self.insert(T::default()).read(json, notes)
    }
    fn anew(&mut self, json: Json, notes: &mut Notes) -> Result<(), Problem> {
        *self = made(json, notes)?;
        Ok(())
    }
    fn is_there(&self) -> bool {
        self.is_some()
    }
    fn write(&self) -> Json {
        self.as_ref().map_or(Is::Nothing.into(), Field::write)
    }
    fn inside(&mut self) -> Inside<'_> {
        self.get_or_insert_with(T::default).inside()
    }
    fn said(&self) -> Option<Said> {
        self.as_ref()?.said()
    }
    fn keyed(&self) -> Option<Keyed> {
        T::default().keyed()
    }
    #[cfg(test)]
    fn shape(to: &mut Shapes) -> String {
        format!("Option<{}>", T::shape(to))
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut Random) {
        self.insert(T::default()).scramble(random);
    }
}

impl<T: Field + Default> Field for Vec<T> {
    fn read(&mut self, json: Json, notes: &mut Notes) -> Result<(), Problem> {
        let Is::List(all) = json.is else {
            return Err(Problem::new(json.line, "should be a list in [ ]"));
        };
        *self = all
            .into_iter()
            .map(|one| made(one, notes))
            .collect::<Result<_, _>>()?;
        Ok(())
    }
    fn write(&self) -> Json {
        Is::List(self.iter().map(Field::write).collect()).into()
    }
    fn inside(&mut self) -> Inside<'_> {
        Inside::List(self.iter_mut().map(|one| one as _).collect())
    }
    #[cfg(test)]
    fn shape(to: &mut Shapes) -> String {
        format!("[{}]", T::shape(to))
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut Random) {
        self.clear();
        for _ in 0..random.below(3) {
            let mut one = T::default();
            one.scramble(random);
            self.push(one);
        }
    }
}

/// Names that anybody can choose, each with the same type of value.
impl<T: Field + Default> Field for BTreeMap<String, T> {
    fn read(&mut self, json: Json, notes: &mut Notes) -> Result<(), Problem> {
        let mut one = |(name, one): (String, Json)| {
            let noted = notes.len();
            let one = made(one, notes)?;
            for note in &mut notes[noted..] {
                note.name.get_or_insert_with(|| name.clone());
            }
            Ok((name, one))
        };
        let all: Result<Vec<_>, Problem> = object(json)?.into_iter().map(&mut one).collect();
        *self = kino_math::map(all?);
        Ok(())
    }
    fn write(&self) -> Json {
        let all = self.iter().map(|(name, one)| (name.clone(), one.write()));
        Is::Object(all.collect()).into()
    }
    fn inside(&mut self) -> Inside<'_> {
        Inside::Free
    }
    #[cfg(test)]
    fn shape(to: &mut Shapes) -> String {
        format!("{{{}}}", T::shape(to))
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut Random) {
        self.clear();
        for name in 0..=random.below(2) {
            self.insert(format!("n{name}"), random.any());
        }
    }
}

/// The same, but a change can go on into each of them, because there can be thousands. It can
/// also hold what somebody worked out from all of them, until one of them can be different.
#[derive(Debug)]
pub struct Names<T> {
    all: BTreeMap<String, T>,
    worked_out: OnceLock<Box<dyn Any + Send + Sync>>,
}

impl<T> Names<T> {
    /// What `work_out` gives, which has to come from what is in here and from nothing else. As
    /// long as that stays the same it is asked once. There is room for one answer, so whoever
    /// wants another one asks every time.
    pub fn remember<R: Any + Send + Sync + Clone>(&self, work_out: impl Fn() -> R) -> R {
        let is = self.worked_out.get_or_init(|| Box::new(work_out()));
        is.downcast_ref().cloned().unwrap_or_else(work_out)
    }

    /// To change it. What was worked out is old then.
    fn open(&mut self) -> &mut BTreeMap<String, T> {
        self.worked_out.take();
        &mut self.all
    }
}

impl<T> From<BTreeMap<String, T>> for Names<T> {
    fn from(all: BTreeMap<String, T>) -> Self {
        let worked_out = OnceLock::new();
        Self { all, worked_out }
    }
}

impl<T> Default for Names<T> {
    fn default() -> Self {
        BTreeMap::new().into()
    }
}

impl<T: Clone> Clone for Names<T> {
    fn clone(&self) -> Self {
        self.all.clone().into()
    }
}

impl<T: PartialEq> PartialEq for Names<T> {
    fn eq(&self, other: &Self) -> bool {
        self.all == other.all
    }
}

impl<T> std::ops::Deref for Names<T> {
    type Target = BTreeMap<String, T>;
    fn deref(&self) -> &Self::Target {
        &self.all
    }
}

impl<T> std::ops::DerefMut for Names<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.open()
    }
}

/// What [`Names`] are, whatever is behind them.
pub trait Named {
    fn all(&mut self) -> Vec<(&str, &mut dyn Field)>;
    /// One that is not there is made for that.
    fn one(&mut self, name: &str) -> &mut dyn Field;
    fn found(&mut self, name: &str) -> Option<&mut dyn Field>;
}

impl<T: Field + Default> Named for Names<T> {
    fn all(&mut self) -> Vec<(&str, &mut dyn Field)> {
        let all = self.open().iter_mut();
        all.map(|(name, one)| (name.as_str(), one as _)).collect()
    }
    fn one(&mut self, name: &str) -> &mut dyn Field {
        self.open().entry(name.into()).or_default()
    }
    fn found(&mut self, name: &str) -> Option<&mut dyn Field> {
        self.open().get_mut(name).map(|one| one as _)
    }
}

impl<T: Field + Default> Field for Names<T> {
    fn read(&mut self, json: Json, notes: &mut Notes) -> Result<(), Problem> {
        self.open().read(json, notes)
    }
    fn write(&self) -> Json {
        self.all.write()
    }
    fn inside(&mut self) -> Inside<'_> {
        Inside::Named(self)
    }
    #[cfg(test)]
    fn shape(to: &mut Shapes) -> String {
        BTreeMap::<String, T>::shape(to)
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut Random) {
        self.open().scramble(random);
    }
}

impl Plain for String {
    called!("text");
    const WANTED: &str = "a text";
    fn of(is: &Is) -> Option<Self> {
        is.text().map(Into::into)
    }
    fn to(&self) -> Is {
        Is::Text(self.clone())
    }
}

impl Plain for bool {
    called!("bool");
    const KEYED: Option<Keyed> = Some(Keyed::Switch);
    const WANTED: &str = "true or false";
    fn of(is: &Is) -> Option<Self> {
        if let Is::Bool(yes) = is {
            Some(*yes)
        } else {
            None
        }
    }
    fn to(&self) -> Is {
        Is::Bool(*self)
    }
}

impl Plain for f64 {
    called!("f64");
    const KEYED: Option<Keyed> = Some(Keyed::Number);
    const WANTED: &str = "a number below 1.8e308";
    fn of(is: &Is) -> Option<Self> {
        let value: f64 = is.number()?.parse().ok()?;
        // Zero has no sign, in memory as in the file.
        value.is_finite().then_some(value + 0.0)
    }
    /// The shortest text that reads back as the same number.
    fn to(&self) -> Is {
        // Most are whole micrometers, and these take a third of the time this way. Of up to 15
        // digits no others would read back as the same number.
        let small = (self * 1e6).round();
        if (100.0..1e15).contains(&small.abs()) && small / 1e6 == *self {
            let (mut text, first) = ((small as i64).to_string(), usize::from(small < 0.0));
            while text.len() < first + 7 {
                text.insert(first, '0');
            }
            text.insert(text.len() - 6, '.');
            let end = text.trim_end_matches('0').trim_end_matches('.').len();
            text.truncate(end);
            return Is::Number(text);
        }
        let text = format!("{:?}", self + 0.0);
        Is::Number(text.strip_suffix(".0").unwrap_or(&text).into())
    }
}

impl Plain for i64 {
    called!("i64");
    const WANTED: &str = "a whole number";
    /// Takes `3.0` and `3e9` too, as far as such a number is exact.
    fn of(is: &Is) -> Option<Self> {
        let text = is.number()?;
        text.parse().ok().or_else(|| {
            let value: f64 = text.parse().ok()?;
            let exact = value.fract() == 0.0 && value.abs() <= 9_007_199_254_740_992.0;
            exact.then_some(value as i64)
        })
    }
    fn to(&self) -> Is {
        Is::Number(self.to_string())
    }
}

/// Counts start at 1: a picture without width or a film without frames is none.
impl Plain for u32 {
    called!("u32");
    const WANTED: &str = "a whole number from 1 to 4294967295";
    fn of(is: &Is) -> Option<Self> {
        u32::try_from(i64::of(is)?).ok().filter(|v| *v > 0)
    }
    fn to(&self) -> Is {
        Is::Number(self.to_string())
    }
}

impl Plain for Time {
    called!("Time");
    const WANTED: &str = "a whole number of flicks";
    fn of(is: &Is) -> Option<Self> {
        i64::of(is).map(Time::from_flicks)
    }
    fn to(&self) -> Is {
        self.flicks().to()
    }
}

impl<T: Plain, const N: usize> Plain for [T; N] {
    const KEYED: Option<Keyed> = match T::KEYED {
        Some(Keyed::Number) => Some(Keyed::Numbers(N)),
        _ => None,
    };
    #[cfg(test)]
    fn called() -> String {
        format!("[{}; {N}]", T::called())
    }
    fn wanted() -> String {
        format!("a list of {N}, each {}", T::wanted())
    }
    fn of(is: &Is) -> Option<Self> {
        let all = is.list()?.iter().map(|one| T::of(&one.is));
        all.collect::<Option<Vec<T>>>()?.try_into().ok()
    }
    fn to(&self) -> Is {
        Is::List(self.iter().map(|one| one.to().into()).collect())
    }
}

impl Plain for BTreeSet<String> {
    called!("set of text");
    const WANTED: &str = "a list of texts";
    fn of(is: &Is) -> Option<Self> {
        let all: Option<Vec<String>> = is.list()?.iter().map(|one| Plain::of(&one.is)).collect();
        Some(kino_math::set(all?))
    }
    fn to(&self) -> Is {
        Is::List(self.iter().map(Field::write).collect())
    }
}
