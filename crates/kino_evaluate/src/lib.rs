//! A project, a scene and a time in, and what is where at that moment out.
//!
//! Only the time decides. Nothing here remembers the picture before, looks at a clock, or knows
//! how many pictures a second has. Every number comes from adding, multiplying, dividing and
//! square roots in a fixed order, so it has the same bits on every system.

mod facing;
mod path;
mod progress;
mod scene;
#[cfg(test)]
mod tests;

pub use scene::{SceneMoment, Shape, Whereabouts, evaluate_scene, whereabouts};
