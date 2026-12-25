//! A project, a scene and a time in, and what is where at that moment out. A frame of a film
//! is one of its shots at one moment of the scene of that shot.
//!
//! Only the time decides. Nothing here remembers the picture before or looks at a clock, and
//! no scene knows how many pictures a second has. Every number comes from adding, multiplying,
//! dividing and square roots in a fixed order, so it has the same bits on every system.

mod alone;
mod color;
mod differs;
mod facing;
#[cfg(test)]
mod facing_tests;
mod film;
mod keys;
mod layers;
mod legs;
mod path;
#[cfg(test)]
mod path_tests;
mod progress;
mod scene;
mod surface;
#[cfg(test)]
mod tests;
mod time_map;
mod way;

pub use alone::{above, evaluate_entity};
pub use color::{chosen_finish, finish_of, first_film};
pub use differs::{Differs, Where, differs, end_of};
pub use facing::{Looks, turned_aside};
pub use film::{
    FilmFrames, FilmMoment, ShotFrames, evaluate_film, evaluate_shot, scene_of, time_in_shot,
};
pub use keys::{handles_as_now, keys_at, numbers_of};
pub use layers::{LAYERS, Said, TIME, said, stays, wins};
pub use legs::{Leg, Legs, Passed, legs_of};
pub use path::SAME;
pub use scene::{
    SceneMoment, Shape, Through, Whereabouts, camera_at, camera_of, evaluate_scene, shapes_in,
    whereabouts,
};
pub use surface::{Picture, maps_not_drawn, not_drawn, written};
pub use time_map::{scene_time, spans, speed};
pub use way::{
    PIECES, Way, by_hand, corner_of, curves_of, goes_somewhere, handles_of, passes_at,
    place_in_path, rests, way_of,
};
