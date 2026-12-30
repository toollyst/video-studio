//! Everything that can be done has a name and is described once: [`define!`].

use crate::shape::{Part, Shape};

/// What a name stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Changes the project, as one step that can be taken back.
    Command,
    /// Goes through the steps.
    History,
    /// A command while a hand moves.
    Drag,
    /// Is answered and changes nothing.
    Question,
    /// Is about the program and not about the project.
    App,
}

/// What somebody has to be allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Permission {
    /// To look.
    See,
    /// To change the project.
    Edit,
    /// To take something out of it.
    Delete,
    /// To use the computer for long.
    Calculate,
    /// To make files for others.
    Export,
    /// To be a person: only somebody at the screen can do it.
    Person,
}

/// How long it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cost {
    /// Less than a frame.
    Quick,
    /// One has to wait.
    Long,
    /// The same, and it can be stopped on its way.
    Stoppable,
}

/// All there is to know about one name.
#[derive(Clone, Copy, Debug)]
pub struct About {
    /// `what.does`. It never changes, and neither does what it means: it stands in journals and
    /// in files of commands. What works in another way gets another name.
    pub name: &'static str,
    /// What it stands for.
    pub kind: Kind,
    /// What it needs to know.
    pub args: &'static [Part],
    /// What the answer looks like.
    pub returns: Shape,
    /// What somebody has to be allowed.
    pub permission: Permission,
    /// How long it takes.
    pub cost: Cost,
    /// In Korean and in English.
    pub title: [&'static str; 2],
    /// A sentence or two.
    pub help: &'static str,
    /// What has to be so before it can be done, in the words of `packages/api`. When nobody
    /// says, it follows from the arguments.
    pub when: Option<&'static [&'static str]>,
}

impl About {
    /// Arguments to begin with, as JSON: what is needed, what is new, and what has an example.
    /// An id is only its first letters, like `sh_…`.
    #[must_use]
    pub fn example(&self) -> String {
        let all = self.args.iter();
        let all = all.filter(|arg| arg.needed || arg.new || !arg.examples.is_empty());
        let all = all.map(|arg| {
            let value = arg.examples.first().map(ToString::to_string);
            format!(
                "\"{}\":{}",
                arg.name,
                value.unwrap_or_else(|| example(&arg.is))
            )
        });
        format!("{{{}}}", all.collect::<Vec<_>>().join(","))
    }
}

fn example(shape: &Shape) -> String {
    match shape {
        Shape::Text => "\"A\"".into(),
        Shape::Yes => "true".into(),
        Shape::Number | Shape::Whole | Shape::Count => "1".into(),
        Shape::Time => kino_math::FLICKS_PER_SECOND.to_string(),
        Shape::Id(kind) => format!("\"{kind}_…\""),
        Shape::Row(count, of) => format!("[{}]", vec![example(of); *count].join(",")),
        Shape::List(of) => format!("[{}]", example(of)),
        Shape::OrNull(of) | Shape::Named(_, of) => example(of),
        Shape::Group(parts) => {
            let all = parts.iter().filter(|part| part.needed);
            let all = all.map(|part| format!("\"{}\":{}", part.name, example(&part.is)));
            format!("{{{}}}", all.collect::<Vec<_>>().join(","))
        }
        Shape::Either(all) => all.first().map(example).unwrap_or_default(),
        Shape::Word(all) => format!("\"{}\"", all.first().copied().unwrap_or_default()),
        Shape::Any => "{}".into(),
        Shape::Commands => r#"[{"name":"project.rename","args":{"name":"A"}}]"#.into(),
    }
}

/// Stops the build when two things have the same name.
pub(crate) const fn all_different(files: &[&[About]]) {
    let (mut a, mut b) = ((0, 0), (0, 1));
    while a.0 < files.len() {
        if b.0 == files.len() {
            a = if a.1 + 1 < files[a.0].len() {
                (a.0, a.1 + 1)
            } else {
                (a.0 + 1, 0)
            };
            b = (a.0, a.1 + 1);
        } else if b.1 >= files[b.0].len() {
            b = (b.0 + 1, 0);
        } else {
            let (one, other) = (files[a.0][a.1].name, files[b.0][b.1].name);
            assert!(
                !same(one.as_bytes(), other.as_bytes()),
                "two things have the same name"
            );
            b.1 += 1;
        }
    }
}

const fn same(a: &[u8], b: &[u8]) -> bool {
    let mut at = 0;
    while at < a.len() && at < b.len() && a[at] == b[at] {
        at += 1;
    }
    at == a.len() && at == b.len()
}

/// Describes things that can be done, once and for everybody:
///
/// ```text
/// define! {
///     /// Gives an entity another name.
///     Command "entity.rename" => rename, Edit, Quick, ["이름 바꾸기", "Rename an entity"],
///     Rename {
///         /// The entity.
///         entity: EntityId,
///         /// What it is called from now on.
///         name: String,
///     }
/// }
/// ```
///
/// This makes `struct Rename`, reads it from what somebody sent, and calls
/// `rename(work, Rename { … })`. An `Option` may be left out. After the type there can be
/// `where ["a", "b"]` for the only texts it can be, which is made sure of, `= new` for the id of something that is
/// made, and `=> ["{}"]` for examples. `-> SHAPE` after the name is what the answer looks like,
/// and `when ["joint"]` after the titles is what has to be so before it can be done.
macro_rules! define {
    ($(
        $(#[doc = $help:literal])+
        $kind:ident $name:literal $(-> $returns:expr)? $(=> $run:path)?,
        $may:ident, $cost:ident, [$ko:literal, $en:literal] $(when [$($when:literal),*])?,
        $args:ident { $(
            $(#[doc = $about:literal])+
            $field:ident $(as $written:literal)?: $type:ty
                $(where [$($word:literal),+])? $(= $new:ident)? $(=> [$($example:literal),+ $(,)?])?
        ),* $(,)? }
    )*) => {
        $(
            $(#[doc = $help])+
            pub struct $args { $($(#[doc = $about])+ pub $field: $type,)* }

            impl $args {
                /// Reads them. What is left over is a mistake.
                ///
                /// # Errors
                /// When something is wrong, missing or not known.
                #[allow(unused_mut)]
                pub fn read(mut args: $crate::args::Args) -> $crate::work::Done<Self> {
                    $($crate::about::define!(
                        @one_of args, $crate::about::define!(@name $field $($written)?),
                        $($($word)+)?
                    );)*
                    let all = Self { $($field: <$type as $crate::shape::Arg>::take(
                        &mut args,
                        $crate::about::define!(@name $field $($written)?),
                    )?,)* };
                    args.end()?;
                    Ok(all)
                }

                #[allow(dead_code)]
                const NEW: &[Option<(&'static str, &'static str)>] = &[$(
                    $crate::about::define!(
                        @new $type, $crate::about::define!(@name $field $($written)?) $(, $new)?
                    ),
                )*];
            }
        )*

        #[allow(dead_code)]
        pub(crate) const COMMANDS: &[$crate::commands::Command] = &[$($(
            $crate::commands::Command {
                name: $name,
                new: $args::NEW,
                run: |work, args| $run(work, $args::read(args)?),
            },
        )?)*];

        pub(crate) const ABOUT: &[$crate::about::About] = &[$(
            $crate::about::About {
                name: $name,
                kind: $crate::about::Kind::$kind,
                args: &[$($crate::shape::Part {
                    name: $crate::about::define!(@name $field $($written)?),
                    is: $crate::about::define!(@is $type $(, $($word)+)?),
                    needed: <$type as $crate::shape::Arg>::NEEDED,
                    new: $crate::about::define!(@is_new $($new)?),
                    help: concat!($($about),+),
                    examples: &[$($($example),+)?],
                },)*],
                returns: $crate::about::define!(@returns $($returns)?),
                permission: $crate::about::Permission::$may,
                cost: $crate::about::Cost::$cost,
                title: [$ko, $en],
                help: concat!($($help),+),
                when: $crate::about::define!(@when $([$($when),*])?),
            },
        )*];
    };
    (@name $field:ident) => { stringify!($field) };
    (@name $field:ident $written:literal) => { $written };
    (@one_of $args:ident, $name:expr,) => {};
    (@one_of $args:ident, $name:expr, $($word:literal)+) => {
        $args.one_of($name, &[$($word),+])?
    };
    (@is $type:ty) => { <$type as $crate::shape::Arg>::SHAPE };
    (@is $type:ty, $($word:literal)+) => { $crate::shape::Shape::Word(&[$($word),+]) };
    (@new $type:ty, $name:expr) => { None };
    (@new $type:ty, $name:expr, new) => {
        match <$type as $crate::shape::Arg>::SHAPE {
            $crate::shape::Shape::Id(letters) => Some(($name, letters)),
            _ => panic!("only an id can be new"),
        }
    };
    (@is_new) => { false };
    (@is_new new) => { true };
    (@when) => { None };
    (@when [$($word:literal),*]) => { Some(&[$($word),*]) };
    (@returns) => { $crate::answers::DONE };
    (@returns $returns:expr) => { $returns };
}
pub(crate) use define;
