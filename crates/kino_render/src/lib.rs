//! Drawing pictures.
//!
//! Nothing here knows what a project file looks like.

mod around;
#[cfg(test)]
mod around_tests;
mod blur;
#[cfg(test)]
mod blur_tests;
#[cfg(test)]
#[path = "../../kino_shade/src/by_hand.rs"]
mod by_hand;
mod fog;
#[cfg(test)]
mod fog_tests;
mod hidden;
mod lamps;
mod marks;
mod meshes;
mod needs;
#[cfg(test)]
mod needs_tests;
mod open;
#[cfg(test)]
mod open_tests;
mod paints;
mod photo;
#[cfg(test)]
mod photo_tests;
mod pictures;
mod rows;
#[cfg(test)]
mod rows_tests;
mod scene_pass;
#[cfg(test)]
mod shadow_tests;
mod shadows;
mod sky;
mod streaks;
#[cfg(test)]
mod streaks_tests;
mod test_card;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unseen_tests;

pub use kino_shade::Paint;
pub use marks::{Ghost, MarkLook, Marked, Stroke};
pub use meshes::Meshes;
pub use needs::{Levels, Needs};
pub use paints::WrongPaint;
pub use pictures::Pictures;
pub use scene_pass::{Quality, Report, ScenePass, Skipped};
pub use test_card::TestCard;
