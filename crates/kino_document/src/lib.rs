//! What a project is and how it is written to a file.
//!
//! Nothing here knows about graphics cards, windows, files on disk or clocks.

mod project;

pub use project::{OpenError, Project};
