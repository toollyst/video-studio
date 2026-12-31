//! How a value becomes JSON and back, and the one list of fields that makes a record.

use std::any::Any;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::OnceLock;

use kino_math::Time;

use crate::by_name::ByName;
use crate::json::{Is, Json, Problem};
use crate::kept::Kept;
use crate::keyable::Keyed;
#[cfg(test)]
use crate::{shape::Shapes, tests::Random};

/// What a newer version wrote and this one does not know, by name. Kept and written back.
pub type Unknown = BTreeMap<String, Json>;

/// What was read but is not calculated yet.
pub type Notes = Vec<Problem>;

/// Whether something could be read. The problem is behind a pointer because every type passes
/// this on, and most of the time there is none.
pub type Read = Result<(), Box<Problem>>;

/// Something that can be written to a file and read back. Records use it as `dyn Field`, so
/// that a new record costs a list of names and not another copy of the code.
pub trait Field {
    /// Becomes what `json` says. What that does not say stays.
    ///
    /// # Errors
    /// When that is no such value.
    fn read(&mut self, json: Json, notes: &mut Notes) -> Read;
    /// Becomes what `json` says and nothing else: what it does not say has its usual value then.
    ///
    /// # Errors
    /// When that is no such value. Then nothing has changed.
    fn anew(&mut self, json: Json, notes: &mut Notes) -> Read {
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
    List(&'a mut dyn List),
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
    fn read(&mut self, json: Json, _: &mut Notes) -> Read {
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

/// What a record says of one of its fields, whatever is in it.
pub struct Column {
    pub name: &'static str,
    /// Whether it has to be there.
    pub needed: bool,
    /// Whether it is only kept: nothing happens because of it yet.
    pub asleep: bool,
}

/// The fields of a record in the order of the file: the name, whether it has to be there,
/// whether it is only kept, and the value.
pub type FieldsMut<'a> = Vec<(&'static str, bool, bool, &'a mut dyn Field)>;

/// All that a record has of its own. There are many of them, so whatever works for every record
/// is a function that takes a `dyn Record`, and is there once.
pub trait Record {
    fn columns(&self) -> &'static [Column];
    /// Puts the values into `to`, in the order of the columns. Gives what is unknown.
    fn values<'a>(&'a self, to: &mut Vec<&'a dyn Field>) -> &'a Unknown;
    fn values_mut<'a>(&'a mut self, to: &mut Vec<&'a mut dyn Field>) -> &'a mut Unknown;
    /// Another one with nothing in it.
    fn usual(&self) -> Box<dyn Record>;
    /// Which of them it is: where the function is that makes the usual one. Where two are the same,
    /// so is what they make.
    fn kind(&self) -> usize;
}

thread_local! {
    /// What is usual in each kind of record, as it would stand in a file. It never changes, and
    /// every record that is written is held against it. By kind; a map would be larger.
    static USUAL: RefCell<Vec<(usize, Rc<[Json]>)>> = const { RefCell::new(Vec::new()) };
}

fn usual(record: &dyn Record) -> Rc<[Json]> {
    let kind = record.kind();
    let known = |known: &Vec<(usize, Rc<[Json]>)>| {
        let at = known.partition_point(|(one, _)| *one < kind);
        (
            at,
            known
                .get(at)
                .filter(|one| one.0 == kind)
                .map(|one| one.1.clone()),
        )
    };
    if let (_, Some(known)) = USUAL.with_borrow(known) {
        return known;
    }
    // There can be other records in it, which come into the list meanwhile.
    let all: Rc<[Json]> = record
        .usual()
        .all()
        .0
        .iter()
        .map(|one| one.write())
        .collect();
    let new = (kind, all.clone());
    USUAL.with_borrow_mut(|all| all.insert(known(all).0, new));
    all
}

impl dyn Record + '_ {
    pub fn fields_mut(&mut self) -> (FieldsMut<'_>, &mut Unknown) {
        let columns = self.columns();
        let mut all = Vec::with_capacity(columns.len());
        let unknown = self.values_mut(&mut all);
        let both = columns.iter().zip(all);
        let all = both.map(|(is, field)| (is.name, is.needed, is.asleep, field));
        (all.collect(), unknown)
    }

    /// The values alone.
    pub fn all(&self) -> (Vec<&dyn Field>, &Unknown) {
        let mut all = Vec::with_capacity(self.columns().len());
        let unknown = self.values(&mut all);
        (all, unknown)
    }
}

/// Puts one value to the others. A record has many, so this is there once for every type of them.
#[inline(never)]
pub fn give<'a, T: Field>(to: &mut Vec<&'a dyn Field>, one: &'a T) {
    to.push(one);
}

#[inline(never)]
pub fn give_mut<'a, T: Field>(to: &mut Vec<&'a mut dyn Field>, one: &'a mut T) {
    to.push(one);
}

pub fn object(json: Json) -> Result<Vec<(String, Json)>, Problem> {
    match json.is {
        Is::Object(all) => Ok(all),
        _ => Err(Problem::new(json.line, "should be a group in { }")),
    }
}

/// Reads one with a name, and says that name of every note about it.
fn read_named(to: &mut dyn Field, name: &str, json: Json, notes: &mut Notes) -> Read {
    let noted = notes.len();
    to.read(json, notes)?;
    for note in &mut notes[noted..] {
        note.name.get_or_insert_with(|| name.into());
    }
    Ok(())
}

pub fn read_record(to: &mut dyn Record, json: Json, notes: &mut Notes) -> Read {
    let line = json.line;
    let mut from: Unknown = kino_math::map(object(json)?);
    let columns = to.columns();
    let mut fields = Vec::with_capacity(columns.len());
    let unknown = to.values_mut(&mut fields);
    for (Column { name, needed, .. }, field) in columns.iter().zip(fields) {
        match from.remove(*name).filter(|json| json.is != Is::Nothing) {
            Some(json) => read_named(field, name, json, notes).map_err(|p| p.named(name))?,
            None if *needed => return Err(Problem::new(line, "is missing").named(name).into()),
            None => {}
        }
    }
    *unknown = from;
    Ok(())
}

/// See [`Field::anew`].
pub fn renew_record(to: &mut dyn Record, json: Json, notes: &mut Notes) -> Read {
    let mut new = to.usual();
    read_record(&mut *new, json, notes)?;
    // It could be read, so nothing is wrong with any of its fields.
    let (mut fields, mut there) = (Vec::new(), Vec::new());
    let (own, unknown) = (to.values_mut(&mut fields), new.values(&mut there));
    for (field, new) in fields.into_iter().zip(there) {
        field.anew(new.write(), &mut Notes::new())?;
    }
    *own = same(unknown);
    Ok(())
}

/// See [`Field::write`]. What is usual is left out.
pub fn write_record(record: &dyn Record) -> Json {
    let usual = usual(record);
    let (fields, unknown) = record.all();
    let mut to = Vec::with_capacity(fields.len() + unknown.len());
    for ((column, field), usual) in record.columns().iter().zip(fields).zip(&*usual) {
        let json = field.write();
        if column.needed || json != *usual {
            to.push((column.name.into(), json));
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

/// A copy of a value in a record. In the browser it is there once for every type, because all
/// records are copied somewhere, and what is smaller comes sooner.
#[cfg_attr(target_family = "wasm", inline(never))]
pub fn same<T: Clone>(value: &T) -> T {
    value.clone()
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
        #[allow(dead_code)]
        pub const NAMES: &[&str] = &[$($(record!(@name $field $($name)?),)*)*];
        $(
        $(#[$about])*
        #[derive(Debug, PartialEq)]
        #[allow(missing_docs)]
        pub struct $record $(<$t>)? {
            $(pub $field: $type,)*
            pub unknown: $crate::field::Unknown,
        }
        impl $(<$t: Clone>)? Clone for $record $(<$t>)? {
            fn clone(&self) -> Self {
                Self {
                    $($field: $crate::field::same(&self.$field),)*
                    unknown: $crate::field::same(&self.unknown),
                }
            }
        }
        impl $(<$t: Default>)? Default for $record $(<$t>)? {
            // Whoever needs a new one calls this instead of having all of it in itself.
            #[inline(never)]
            fn default() -> Self {
                Self { $($field: record!(@usual $($usual)?),)* unknown: Default::default() }
            }
        }
        impl $(<$t: $crate::field::Field + Default + 'static>)? $crate::field::Record for $record $(<$t>)? {
            fn columns(&self) -> &'static [$crate::field::Column] {
                &[$($crate::field::Column {
                    name: record!(@name $field $($name)?),
                    needed: record!(@needed $($usual)?),
                    asleep: record!(@asleep $($asleep)?),
                },)*]
            }
            fn values<'a>(
                &'a self, to: &mut Vec<&'a dyn $crate::field::Field>,
            ) -> &'a $crate::field::Unknown {
                $($crate::field::give(to, &self.$field);)*
                &self.unknown
            }
            fn values_mut<'a>(
                &'a mut self, to: &mut Vec<&'a mut dyn $crate::field::Field>,
            ) -> &'a mut $crate::field::Unknown {
                $($crate::field::give_mut(to, &mut self.$field);)*
                &mut self.unknown
            }
            fn usual(&self) -> Box<dyn $crate::field::Record> {
                Box::new(Self::default())
            }
            fn kind(&self) -> usize {
                let usual: fn(&Self) -> Box<dyn $crate::field::Record> = Self::usual;
                usual as usize
            }
        }
        impl $(<$t: $crate::field::Field + Default + 'static>)? $crate::field::Field for $record $(<$t>)? {
            fn read(
                &mut self, json: $crate::json::Json, notes: &mut $crate::field::Notes,
            ) -> $crate::field::Read {
                $crate::field::read_record(self, json, notes)
            }
            fn anew(
                &mut self, json: $crate::json::Json, notes: &mut $crate::field::Notes,
            ) -> $crate::field::Read {
                $crate::field::renew_record(self, json, notes)
            }
            fn write(&self) -> $crate::json::Json {
                $crate::field::write_record(self)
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
    fn read(&mut self, json: Json, _: &mut Notes) -> Read {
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
    fn read(&mut self, json: Json, notes: &mut Notes) -> Read {
        if json.is == Is::Nothing {
            *self = None;
            return Ok(());
        }
        let mut new = T::default();
        let is = new.read(json, notes);
        if is.is_ok() {
            *self = Some(new);
        }
        is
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

/// What a list has of its own, whatever is in it.
pub trait List {
    /// A new entry behind the others. `left` are those that still come, with this one.
    fn add(&mut self, left: usize) -> &mut dyn Field;
    fn one(&self, at: usize) -> Option<&dyn Field>;
    fn one_mut(&mut self, at: usize) -> Option<&mut dyn Field>;
}

impl<T: Field + Default> List for Vec<T> {
    fn add(&mut self, left: usize) -> &mut dyn Field {
        // For all of them at once, so that there is no room left in the end.
        self.reserve_exact(left);
        self.push_mut(T::default())
    }
    fn one(&self, at: usize) -> Option<&dyn Field> {
        self.get(at).map(|one| one as _)
    }
    fn one_mut(&mut self, at: usize) -> Option<&mut dyn Field> {
        self.get_mut(at).map(|one| one as _)
    }
}

impl dyn List + '_ {
    pub fn each(&mut self, mut see: impl FnMut(usize, &mut dyn Field)) {
        let mut at = 0;
        while let Some(one) = self.one_mut(at) {
            see(at, one);
            at += 1;
        }
    }
}

fn read_list(to: &mut dyn List, json: Json, notes: &mut Notes) -> Read {
    let Is::List(all) = json.is else {
        return Err(Problem::new(json.line, "should be a list in [ ]").into());
    };
    let mut left = all.len();
    for json in all {
        to.add(left).read(json, notes)?;
        left -= 1;
    }
    Ok(())
}

fn write_list(from: &dyn List) -> Json {
    let all = (0..).map_while(|at| from.one(at));
    Is::List(all.map(Field::write).collect()).into()
}

impl<T: Field + Default> Field for Vec<T> {
    fn read(&mut self, json: Json, notes: &mut Notes) -> Read {
        let mut new = Self::new();
        let is = read_list(&mut new, json, notes);
        if is.is_ok() {
            *self = new;
        }
        is
    }
    fn write(&self) -> Json {
        write_list(self)
    }
    fn inside(&mut self) -> Inside<'_> {
        Inside::List(self)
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

/// What a table with names has of its own.
trait Table {
    /// A new value, in the place of one with this name.
    fn add(&mut self, name: String) -> &mut dyn Field;
}

fn read_table(to: &mut dyn Table, json: Json, notes: &mut Notes) -> Read {
    let mut all = object(json)?.into_iter();
    all.try_for_each(|(name, json)| read_named(to.add(name.clone()), &name, json, notes))
}

fn write_table(all: Vec<(&String, &dyn Field)>) -> Json {
    let all = all
        .into_iter()
        .map(|(name, one)| (name.clone(), one.write()));
    Is::Object(all.collect()).into()
}

impl<T: Field + Default> Table for BTreeMap<String, T> {
    fn add(&mut self, name: String) -> &mut dyn Field {
        self.remove(&name);
        self.entry(name).or_default()
    }
}
impl<T: Field + Default> Table for Kept<String, T> {
    fn add(&mut self, name: String) -> &mut dyn Field {
        self.remove(&name);
        self.entry(name).or_default()
    }
}
impl<T: Field + Default> Table for ByName<T> {
    fn add(&mut self, name: String) -> &mut dyn Field {
        self.remove(&name);
        self.or_insert_with(name, T::default)
    }
}

/// Names that anybody can choose, each with the same type of value. [`Kept`] is for records.
macro_rules! table {
    ($($map:ty)*) => { $(
        impl<T: Field + Default> Field for $map {
            fn read(&mut self, json: Json, notes: &mut Notes) -> Read {
                let mut new = Self::default();
                let is = read_table(&mut new, json, notes);
                if is.is_ok() {
                    *self = new;
                }
                is
            }
            fn write(&self) -> Json {
                write_table(self.iter().map(|(name, one)| (name, one as _)).collect())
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
    )* };
}
table! { BTreeMap<String, T> Kept<String, T> ByName<T> }

/// The same, but a change can go on into each of them, because there can be thousands. All of
/// them are looked at after a change, so they lie side by side and not in a [`Kept`]. It can also
/// hold what somebody worked out from all of them, until one of them can be different.
#[derive(Debug)]
pub struct Names<T> {
    all: ByName<T>,
    worked_out: OnceLock<Box<dyn Any + Send + Sync>>,
}

impl<T> Names<T> {
    /// What `take` makes of what `work_out` gives, which has to come from what is in here and from
    /// nothing else. As long as that stays the same it is asked once. There is room for one
    /// answer, so whoever wants another one asks every time.
    pub fn remember<R: Any + Send + Sync, A>(
        &self,
        work_out: impl Fn() -> R,
        take: impl Fn(&R) -> A,
    ) -> A {
        let is = self.worked_out.get_or_init(|| Box::new(work_out()));
        let is = is.downcast_ref().map(&take);
        is.unwrap_or_else(|| take(&work_out()))
    }

    /// To change it. What was worked out is old then.
    fn open(&mut self) -> &mut ByName<T> {
        self.worked_out.take();
        &mut self.all
    }
}

impl<T> From<BTreeMap<String, T>> for Names<T> {
    fn from(all: BTreeMap<String, T>) -> Self {
        ByName::from(all).into()
    }
}

impl<T> From<ByName<T>> for Names<T> {
    fn from(all: ByName<T>) -> Self {
        let worked_out = OnceLock::new();
        Self { all, worked_out }
    }
}

impl<T> Default for Names<T> {
    fn default() -> Self {
        ByName::default().into()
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
    type Target = ByName<T>;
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
        self.open().or_insert_with(name.into(), T::default)
    }
    fn found(&mut self, name: &str) -> Option<&mut dyn Field> {
        self.open().get_mut(name).map(|one| one as _)
    }
}

impl<T: Field + Default> Field for Names<T> {
    fn read(&mut self, json: Json, notes: &mut Notes) -> Read {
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
        ByName::<T>::shape(to)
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

/// From when until when something is so. Without an end it goes on until something else comes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[allow(missing_docs)]
pub struct During {
    pub from: Time,
    pub end: Option<Time>,
}

impl During {
    /// What begins at the first moment there is and has an end has no beginning. In a time that
    /// runs back that is what goes on.
    pub const NO_BEGINNING: Time = Time::from_flicks(i64::MIN);

    /// Whether it has an end and no beginning.
    #[must_use]
    pub fn never_begins(&self) -> bool {
        self.from == Self::NO_BEGINNING && self.end.is_some()
    }
}

impl Plain for During {
    called!("[Time or null, Time or null]");
    const WANTED: &str =
        "a list of 2, each a whole number of flicks, or null for no end or for no beginning";
    fn of(is: &Is) -> Option<Self> {
        let [from, end] = is.list()? else { return None };
        let (from, end) = match (&from.is, &end.is) {
            (Is::Nothing, end) => (Self::NO_BEGINNING, Some(Time::of(end)?)),
            (from, Is::Nothing) => (Time::of(from)?, None),
            (from, end) => (Time::of(from)?, Some(Time::of(end)?)),
        };
        Some(Self { from, end })
    }
    fn to(&self) -> Is {
        let from = (!self.never_begins()).then_some(self.from);
        let all = [from, self.end].map(|t| t.map_or(Is::Nothing, |t| t.to()).into());
        Is::List(all.into())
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
