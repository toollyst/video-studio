//! Every way to change a project: commands with a name, which can all be taken back.
//!
//! Nothing here knows the disk, clocks or chance. Whoever calls brings the ids of new records.

mod args;
mod commands;
#[cfg(test)]
mod cut_tests;
mod envelope;
mod history;
#[cfg(test)]
mod history_tests;
mod new_project;
mod questions;
#[cfg(test)]
mod random;
mod script;
#[cfg(test)]
mod set_tests;
#[cfg(test)]
mod shot_tests;
#[cfg(test)]
mod tests;
mod undo_this;
mod work;

pub use args::Args;
pub use commands::names;
pub use commands::set::{Set, set_of};
pub use envelope::{Code, Envelope, Refusal};
pub use history::{Entry, History, Logged, Turned};
pub use new_project::new_project;
pub use script::{Ran, Wrong, run_file, run_text};
