//! What goes on around an open project and is never part of it. It is in no file and in no
//! history.

mod drag;
mod handles;
mod play;
#[cfg(test)]
mod play_tests;
#[cfg(test)]
mod tests;

pub use drag::Drag;
pub use handles::{Grip, Hand, take};
pub use play::{Play, Tick};
