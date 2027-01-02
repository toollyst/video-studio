//! Every command there is. One more is described in one of these files, right above the function
//! that does it. Only a new file needs a line here.

mod again;
mod aim;
mod arrange;
mod audio;
mod batch;
pub(crate) mod camera;
mod clock;
mod copy;
mod corners;
mod cut;
mod data;
mod draw;
pub(crate) mod early;
pub mod entity;
mod expose;
pub(crate) mod facing;
mod film;
mod focus;
mod fog;
pub mod follow;
pub(crate) mod gap;
mod ground;
mod group;
mod hour;
mod insert;
mod keys;
mod layer;
mod line_up;
mod look;
pub(crate) mod marker;
pub(crate) mod merge;
mod motion;
mod move_keys;
mod pace;
mod parent;
pub(crate) mod part;
mod pin;
mod placement;
mod plain_day;
mod points;
pub(crate) mod project;
mod rig;
mod scene;
pub(crate) mod set;
mod shot;
mod shot_number;
pub(crate) mod sky;
mod sky_photo;
mod slip;
pub(crate) mod spin;
mod trim;
pub(crate) mod turning;
mod value;
mod whole;

use kino_document::Json;

use crate::about::{About, all_different};
use crate::args::Args;
use crate::envelope::Refusal;
use crate::others;
use crate::work::{Done, Work};

macro_rules! files {
    ($($file:ident)*) => {
        const ALL: &[&[Command]] = &[$($file::COMMANDS),*];
        /// The engine only names the commands. What is said about them stays out of the program
        /// that visitors download.
        const ABOUT: &[&[About]] = &[$($file::ABOUT,)* others::ABOUT];
    };
}
files! {
    film project entity camera aim expose focus hour fog gap corners look sky sky_photo plain_day scene set placement parent part ground line_up pin arrange copy group motion facing turning spin keys move_keys layer merge rig follow clock pace points draw whole shot cut trim slip insert again audio marker data batch value
}

const _: () = all_different(ABOUT);

/// What runs a command.
pub struct Command {
    pub name: &'static str,
    /// The arguments that are ids of new records, and the letters these begin with.
    pub new: &'static [Option<(&'static str, &'static str)>],
    pub run: fn(&mut Work, Args) -> Done,
}

/// Everything that can be done, and all there is to know about it.
pub fn about() -> impl Iterator<Item = &'static About> {
    ABOUT.iter().copied().flatten()
}

/// The names of all commands that can be run on a project.
pub fn names() -> impl Iterator<Item = &'static str> {
    ALL.iter().copied().flatten().map(|command| command.name)
}

pub fn find(name: &str) -> Done<&'static Command> {
    let mut all = ALL.iter().copied().flatten();
    all.find(|command| command.name == name).ok_or_else(|| {
        let names: Vec<_> = names().collect();
        Refusal::bad(format!("there is no command \"{name}\""))
            .fix(format!("the commands are {}", names.join(", ")))
    })
}

pub(crate) use set::put_ids;
pub use trim::last_shots;

pub fn run(work: &mut Work, name: &str, args: Json) -> Done {
    (find(name)?.run)(work, Args::new(args)?)
}
