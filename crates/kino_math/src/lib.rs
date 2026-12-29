//! Time, space and the arithmetic every other part shares.
//!
//! Everything here gives the same bits on every system.

mod amount;
mod angles;
pub mod color;
mod rows;
mod space;
mod time;
mod timecode;
#[cfg(test)]
mod timecode_tests;

pub use amount::Amount;
pub use angles::AxisOrder;
pub use rows::{map, set, sort_by};
pub use space::{Bezier, Mat3, Quat, add, cross, dot, length, on_curve, split, subtract, unit};
pub use time::{FLICKS_PER_SECOND, FrameRate, Time};
pub use timecode::{Sign, Timecode, Typed, Unread};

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

/// Tangent, with the same bits on every system.
#[must_use]
pub fn tan(x: f64) -> f64 {
    libm::tan(x)
}

/// The angle whose tangent is `x`, with the same bits on every system.
#[must_use]
pub fn atan(x: f64) -> f64 {
    libm::atan(x)
}

/// The angle of the direction (`x`, `y`), with the same bits on every system.
#[must_use]
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

/// How far `x` gets towards 1 or -1, with the same bits on every system.
#[must_use]
pub fn tanh(x: f64) -> f64 {
    libm::tanh(x)
}

/// `x` to the power of `y`, with the same bits on every system.
#[must_use]
pub fn pow(x: f64, y: f64) -> f64 {
    libm::pow(x, y)
}

/// e to the power of `x`, with the same bits on every system.
#[must_use]
pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}

/// How often 2 has to be multiplied by itself to become `x`, with the same bits on every system.
#[must_use]
pub fn log2(x: f64) -> f64 {
    libm::log2(x)
}

/// Square root. The standard library's is exact to the last bit everywhere.
#[must_use]
pub fn sqrt(x: f64) -> f64 {
    x.sqrt()
}
