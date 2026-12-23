//! The engine: a project and a time in, a picture out.
//!
//! The half that knows projects and the half that draws meet here and nowhere else.
//! The browser and every other program go through this crate.

mod engine;
mod outline;
mod same_everywhere;

pub use engine::Engine;
pub use kino_document::{Files, Project, Remark};
pub use kino_gpu::{Gpu, GpuError, Picture, wgpu};
pub use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};
pub use same_everywhere::same_everywhere;
