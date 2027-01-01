//! Drawing pictures.
//!
//! Nothing here knows what a project file looks like.

mod around;
mod blur;
#[cfg(test)]
#[path = "../../kino_shade/src/by_hand.rs"]
mod by_hand;
mod fog;
mod hidden;
mod lamps;
mod marks;
mod meshes;
mod needs;
mod open;
mod paints;
mod part;
mod photo;
mod pictures;
mod rows;
mod scene_pass;
mod shadows;
mod sky;
mod streaks;
mod test_card;
#[cfg(test)]
mod tests;

pub use kino_shade::Paint;
pub use marks::{Ghost, MarkLook, Marked, Stroke};
pub use meshes::Meshes;
pub use needs::{Levels, Needs};
pub use paints::WrongPaint;
pub use pictures::Pictures;
pub use scene_pass::{Quality, Report, ScenePass, Skipped};
pub use test_card::TestCard;
