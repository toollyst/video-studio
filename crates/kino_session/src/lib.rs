//! What goes on around an open project and is never part of it. It is in no file and in no
//! history.

mod clock;
#[cfg(test)]
mod clock_tests;
mod drag;
mod handles;
mod play;
#[cfg(test)]
mod play_tests;
#[cfg(test)]
mod tests;

pub use clock::Clock;
pub use drag::Drag;
pub use handles::{Grip, Hand, take};
pub use play::{Course, Play, Range, Tick};
