//! What a value looks like. From this one description come the types and the table of
//! `packages/api`, the help of `kino`, and random arguments for the tests.

use std::fmt;

use kino_document::{Field, GoTo, Hold, Id, Json, KeysOf, Pace, Piece, Speed, Stepped, Swap, View};
use kino_math::Time;

use crate::args::{Args, missing};
use crate::envelope::Refusal;
use crate::work::Done;

/// What a value looks like.
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    /// Any text.
    Text,
    /// `true` or `false`.
    Yes,
    /// Any number.
    Number,
    /// A whole number.
    Whole,
    /// A whole number from 1.
    Count,
    /// A whole number of flicks.
    Time,
    /// An id that begins with these letters.
    Id(&'static str),
    /// So many of the same.
    Row(usize, &'static Shape),
    /// Any number of the same.
    List(&'static Shape),
    /// This, or `null`.
    OrNull(&'static Shape),
    /// Fields with names.
    Group(&'static [Part]),
    /// The same, under a name of its own.
    Named(&'static str, &'static Shape),
    /// One of these. No value fits two of them.
    Either(&'static [Shape]),
    /// One of these texts.
    Word(&'static [&'static str]),
    /// Commands with their arguments.
    Commands,
    /// Something too free for this. Its examples say what it can be.
    Any,
}

/// One field of a group, or one argument.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    /// As it is written.
    pub name: &'static str,
    /// What it looks like.
    pub is: Shape,
    /// Whether it is always there.
    pub needed: bool,
    /// Whether it is the id of something that is made.
    pub new: bool,
    /// What it means.
    pub help: &'static str,
    /// Values it can have, as JSON.
    pub examples: &'static [&'static str],
}

impl Part {
    /// What it looks like, for people.
    #[must_use]
    pub fn looks(&self) -> String {
        format!("{}{}", if self.new { "a new " } else { "" }, self.is)
    }
}

/// For people.
impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let joined = |f: &mut fmt::Formatter<'_>, all: &[&dyn fmt::Display]| {
            for (at, one) in all.iter().enumerate() {
                write!(f, "{}{one}", if at == 0 { "" } else { " or " })?;
            }
            Ok(())
        };
        match self {
            Self::Text => f.write_str("a text"),
            Self::Yes => f.write_str("true or false"),
            Self::Number => f.write_str("a number"),
            Self::Whole => f.write_str("a whole number"),
            Self::Count => f.write_str("a whole number from 1"),
            Self::Time => f.write_str("a time in flicks"),
            Self::Id(kind) => write!(f, "{kind}_…"),
            Self::Row(count, of) => write!(f, "a list of {count}, each {of}"),
            Self::List(of) => write!(f, "a list, each {of}"),
            Self::OrNull(of) => write!(f, "{of} or null"),
            Self::Group(parts) => {
                let names = parts.iter().map(|part| part.name);
                write!(f, "{{ {} }}", names.collect::<Vec<_>>().join(", "))
            }
            Self::Named(name, _) => f.write_str(name),
            Self::Either(all) => joined(f, &all.iter().map(|one| one as _).collect::<Vec<_>>()),
            Self::Word(all) => {
                let all: Vec<String> = all.iter().map(|word| format!("\"{word}\"")).collect();
                joined(f, &all.iter().map(|one| one as _).collect::<Vec<_>>())
            }
            Self::Commands => f.write_str("a list, each { name, args }"),
            Self::Any => f.write_str("as in the example"),
        }
    }
}

/// What can be an argument.
pub trait Shaped: Sized {
    /// What it looks like.
    const SHAPE: Shape;
    /// `None` when it is not there.
    ///
    /// # Errors
    /// When it is there and wrong.
    fn read(args: &mut Args, name: &str) -> Done<Option<Self>>;
}

macro_rules! shaped {
    ($($type:ty = $shape:expr;)*) => { $(
        impl Shaped for $type {
            const SHAPE: Shape = $shape;
            fn read(args: &mut Args, name: &str) -> Done<Option<Self>> {
                args.maybe(name)
            }
        }
    )* };
}
shaped! {
    String = Shape::Text;
    bool = Shape::Yes;
    f64 = Shape::Number;
    i64 = Shape::Whole;
    u32 = Shape::Count;
    Time = Shape::Time;
    Pace = Shape::Either(&[Shape::Word(&["auto", "even", "slow"]), Shape::Number]);
    View = Shape::Group(group![
        /// In meters.
        p: POINT,
        /// The direction, turned as a camera is.
        q: TURN => maybe,
        /// In millimeters.
        lens: Shape::Number => maybe,
        /// In millimeters.
        sensor: PAIR => maybe,
        /// So many meters from left to right, wherever something is, as in a plan. Without it
        /// what is farther away is smaller.
        across: Shape::Number => maybe,
        /// What is higher than this is not seen in a plan.
        cut: Shape::Number => maybe,
        /// By how many stops it is brighter than its scene says.
        brighter: Shape::Number => maybe,
    ]);
    Speed = FRACTION;
    GoTo = Shape::Group(group![
        /// Where that is, in meters.
        p: POINT,
        /// How far the middle of the way there is beside the straight one, in meters.
        bend: POINT => maybe,
    ]);
    KeysOf = Shape::Group(group![
        /// The way to the value.
        field: Shape::Text,
        /// When the keys are in its own time, as `value.overTime` lists it.
        at: Shape::List(&Shape::Time),
    ]);
    Hold = Shape::Group(group![
        /// Where in its own time.
        at: Shape::Time,
        /// For how long, in the time of the scene.
        len: Shape::Time,
    ]);
    Stepped = Shape::Group(group![
        /// From when to when in the scene. Without it always.
        range: Shape::Row(2, &Shape::Time) => maybe,
        /// How many frames it stays the same.
        every: Shape::Count,
        /// How many frames a second has, as a fraction. Without it 24.
        fps: Shape::Row(2, &Shape::Count) => maybe,
    ]);
    Piece = PIECE;
    Swap = Shape::Group(group![
        /// Its number, from 0 on.
        index: Shape::Whole,
        /// What is there. Nothing only right behind the last one.
        from: PIECE => maybe,
        /// What will be there. Nothing only for the last one.
        to: PIECE => maybe,
    ]);
}
const PIECE: Shape = named!["Piece":
    /// The SHA-256 of its file.
    hash: Shape::Text,
    /// How many bytes the file has.
    bytes: Shape::Count,
    /// How many come out of it.
    full: Shape::Count,
];

pub(crate) const FRACTION: Shape = Shape::Row(2, &Shape::Whole);
pub(crate) const PAIR: Shape = Shape::Row(2, &Shape::Number);
pub(crate) const POINT: Shape = Shape::Row(3, &Shape::Number);
pub(crate) const TURN: Shape = Shape::Row(4, &Shape::Number);

impl<const KIND: u16> Shaped for Id<KIND> {
    const SHAPE: Shape = Shape::Id(match str::from_utf8(const { &KIND.to_be_bytes() }) {
        Ok(letters) => letters,
        Err(_) => "",
    });
    fn read(args: &mut Args, name: &str) -> Done<Option<Self>> {
        args.maybe(name)
    }
}

impl<T: Shaped, const N: usize> Shaped for [T; N]
where
    [T; N]: Field + Default,
{
    const SHAPE: Shape = Shape::Row(N, &T::SHAPE);
    fn read(args: &mut Args, name: &str) -> Done<Option<Self>> {
        args.maybe(name)
    }
}

impl<T: Shaped + Field + Default> Shaped for Vec<T> {
    const SHAPE: Shape = Shape::List(&T::SHAPE);
    fn read(args: &mut Args, name: &str) -> Done<Option<Self>> {
        args.maybe(name)
    }
}

impl Shaped for Json {
    const SHAPE: Shape = Shape::Any;
    fn read(args: &mut Args, name: &str) -> Done<Option<Self>> {
        Ok(args.raw(name))
    }
}

/// Where `null` says something else than nothing at all.
pub struct OrNull<T>(pub Option<T>);

impl<T: Shaped> Shaped for OrNull<T> {
    const SHAPE: Shape = Shape::OrNull(&T::SHAPE);
    fn read(args: &mut Args, name: &str) -> Done<Option<Self>> {
        let there = args.has(name);
        let value = T::read(args, name)?;
        Ok(there.then_some(Self(value)))
    }
}

/// Commands that come as an argument.
pub struct Commands(pub Vec<Json>);

impl Shaped for Commands {
    const SHAPE: Shape = Shape::Commands;
    fn read(args: &mut Args, name: &str) -> Done<Option<Self>> {
        use kino_document::Is;
        match args.raw(name).map(|json| json.is) {
            None => Ok(None),
            Some(Is::List(all)) => Ok(Some(Self(all))),
            Some(_) => Err(Refusal::bad(format!("\"{name}\" should be a list in [ ]"))),
        }
    }
}

/// The type of one argument. An `Option` may be left out.
pub trait Arg: Sized {
    /// What it looks like when it is there.
    const SHAPE: Shape;
    /// Whether it has to be there.
    const NEEDED: bool;
    /// # Errors
    /// When it is wrong, or needed and not there.
    fn take(args: &mut Args, name: &str) -> Done<Self>;
}

impl<T: Shaped> Arg for T {
    const SHAPE: Shape = T::SHAPE;
    const NEEDED: bool = true;
    fn take(args: &mut Args, name: &str) -> Done<Self> {
        T::read(args, name)?.ok_or_else(|| match T::SHAPE {
            Shape::OrNull(_) => missing(name).fix("null is allowed here: it means none"),
            _ => missing(name),
        })
    }
}

impl<T: Shaped> Arg for Option<T> {
    const SHAPE: Shape = T::SHAPE;
    const NEEDED: bool = false;
    fn take(args: &mut Args, name: &str) -> Done<Self> {
        T::read(args, name)
    }
}

/// The fields of a group: `name: shape`, or `name: shape => maybe` for one that can be missing.
macro_rules! group {
    ($($(#[doc = $help:literal])* $name:ident: $is:expr $(=> $maybe:ident)?),* $(,)?) => {
        &[$($crate::shape::Part {
            name: stringify!($name),
            is: $is,
            needed: true $(&& { let $maybe = false; $maybe })?,
            new: false,
            help: concat!($($help),*),
            examples: &[],
        }),*]
    };
}
pub(crate) use group;

/// A group with a name of its own: `named!["Where": p: POINT, …]`.
macro_rules! named {
    ($name:literal: $($parts:tt)*) => {
        $crate::shape::Shape::Named(
            $name,
            &$crate::shape::Shape::Group($crate::shape::group![$($parts)*]),
        )
    };
}
pub(crate) use named;
