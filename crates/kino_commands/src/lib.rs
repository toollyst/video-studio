//! Every way to change a project: commands with a name, which can all be taken back.
//!
//! Nothing here knows the disk, clocks or chance. Whoever calls brings the ids of new records.

mod args;
mod commands;
mod envelope;
mod history;
#[cfg(test)]
mod history_tests;
mod questions;
#[cfg(test)]
mod random;
mod script;
#[cfg(test)]
mod tests;
mod undo_this;
mod work;

pub use args::Args;
pub use commands::names;
pub use envelope::{Code, Envelope, Refusal};
pub use history::{Entry, History, Turned};
pub use script::{Ran, Wrong, run_file};
