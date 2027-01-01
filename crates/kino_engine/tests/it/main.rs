//! Every test of the engine as a whole lives in this one program. A second file next to this
//! folder would be a second program to link, and the `target` folder grows with each.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod asleep;
#[path = "../../../kino_shade/src/by_hand.rs"]
mod by_hand;
mod colors;
mod facing;
mod frames;
mod made;
mod maps;
mod new_projects;
mod pictures;
mod projects;
mod same_everywhere;
mod scenes;
mod shapes;
mod sky;
mod sky_photo;
mod surfaces;
mod ways;
