//! Every way to change a project: commands with a name, which can all be taken back.
//!
//! Nothing here knows the disk, clocks or chance. Whoever calls brings the ids of new records.

mod about;
mod answers;
mod args;
mod commands;
mod envelope;
mod history;
mod names;
mod naming;
mod new_project;
pub mod others;
mod questions;
mod script;
mod shape;
mod shared;
#[cfg(test)]
mod tests;
mod undo_this;
mod work;

pub use about::{About, Cost, Kind, Permission};
pub use args::Args;
pub use commands::early::early_of;
pub use commands::entity::{part_of, slot_of};
pub use commands::facing::looking_at;
pub use commands::gap::time_effect;
pub use commands::merge::try_as;
pub use commands::part::bodies;
pub use commands::project::other_calc;
pub use commands::set::{Set, calc_differs, set_of};
pub use commands::spin::turning;
pub use commands::turning::{order_named, too_far};
pub use commands::{about, names};
pub use envelope::{Code, Envelope, Refusal, Scope};
pub use history::{Entry, History, Logged, Turned, newer};
#[cfg(target_arch = "wasm32")]
pub use names::COMPOSE;
pub use new_project::new_project;
pub use script::{Ran, Wrong, run_file, run_text};
pub use shape::{Part, Shape};
pub use shared::Shared;
pub use work::{Left, tidy};
