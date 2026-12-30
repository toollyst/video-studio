//! Every way to change a project: commands with a name, which can all be taken back.
//!
//! Nothing here knows the disk, clocks or chance. Whoever calls brings the ids of new records.

mod about;
#[cfg(test)]
mod again_tests;
#[cfg(test)]
mod aim_tests;
mod answers;
mod args;
#[cfg(test)]
mod arrange_tests;
#[cfg(test)]
mod audio_tests;
#[cfg(test)]
mod axes_tests;
#[cfg(test)]
mod clock_tests;
mod commands;
#[cfg(test)]
mod corners_tests;
#[cfg(test)]
mod cut_tests;
#[cfg(test)]
mod data_tests;
#[cfg(test)]
mod draw_tests;
#[cfg(test)]
mod early_tests;
mod envelope;
#[cfg(test)]
mod facing_tests;
#[cfg(test)]
mod film_tests;
#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod fog_tests;
#[cfg(test)]
mod follow_tests;
#[cfg(test)]
mod format_tests;
#[cfg(test)]
mod ground_tests;
mod history;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod hour_tests;
#[cfg(test)]
mod keys_tests;
#[cfg(test)]
mod layer_tests;
#[cfg(test)]
mod library_tests;
#[cfg(test)]
mod limit_tests;
#[cfg(test)]
mod line_up_tests;
#[cfg(test)]
mod look_tests;
#[cfg(test)]
mod merge_tests;
mod names;
mod new_project;
pub mod others;
#[cfg(test)]
mod pace_tests;
#[cfg(test)]
mod parent_tests;
#[cfg(test)]
mod part_tests;
#[cfg(test)]
mod path_tests;
#[cfg(test)]
mod pin_tests;
mod questions;
#[cfg(test)]
mod random;
#[cfg(test)]
mod rig_tests;
#[cfg(test)]
mod ring_tests;
#[cfg(test)]
mod rule_tests;
mod script;
#[cfg(test)]
mod set_tests;
mod shape;
#[cfg(test)]
mod shape_tests;
mod shared;
#[cfg(test)]
mod shared_tests;
#[cfg(test)]
mod shot_tests;
#[cfg(test)]
mod silent_tests;
#[cfg(test)]
mod sky_photo_tests;
#[cfg(test)]
mod span_tests;
#[cfg(test)]
mod spin_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod trim_tests;
#[cfg(test)]
mod turning_tests;
mod undo_this;
#[cfg(test)]
mod value_tests;
#[cfg(test)]
mod whole_tests;
mod work;
#[cfg(test)]
mod world_sky_tests;

pub use about::{About, Cost, Kind, Permission};
pub use args::Args;
pub use commands::early::early_of;
pub use commands::facing::looking_at;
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
