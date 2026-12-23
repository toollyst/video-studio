//! Time and the arithmetic every other part shares.
//!
//! Everything here gives the same bits on every system.

mod time;

pub use time::{FLICKS_PER_SECOND, FrameRate, Time};

/// Sine, with the same bits on every system.
#[must_use]
pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

/// Cosine, with the same bits on every system.
#[must_use]
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}
