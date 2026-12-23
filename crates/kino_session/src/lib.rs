//! What goes on around an open project and is never part of it. It is in no file and in no
//! history.

mod drag;
mod play;
#[cfg(test)]
mod play_tests;
#[cfg(test)]
mod tests;

pub use drag::Drag;
pub use play::{Play, Tick};
