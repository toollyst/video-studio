//! A project, a scene and a time in, and what is where at that moment out. A frame of a film
//! is one of its shots at one moment of the scene of that shot.
//!
//! Only the time decides. Nothing here remembers the picture before or looks at a clock, and
//! no scene knows how many pictures a second has. Every number comes from adding, multiplying,
//! dividing and square roots in a fixed order, so it has the same bits on every system.

#[cfg(test)]
mod adding_tests;
mod alone;
mod bake;
mod bodies;
mod color;
mod corners;
mod differs;
mod drawn;
mod exposed;
mod facing;
#[cfg(test)]
mod facing_tests;
mod few;
mod film;
mod film_time;
#[cfg(test)]
mod film_time_tests;
mod fit;
mod fog;
mod follow;
#[cfg(test)]
mod follow_tests;
mod frame;
mod hit;
#[cfg(test)]
mod hit_tests;
mod in_shot;
#[cfg(test)]
mod in_shot_tests;
mod kept;
mod keys;
mod landing;
mod layers;
mod legs;
mod lit;
mod longer;
mod moves;
mod opened;
#[cfg(test)]
mod opened_tests;
mod order;
#[cfg(test)]
mod parent_tests;
mod parts;
mod path;
#[cfg(test)]
mod path_tests;
mod place;
#[cfg(test)]
mod place_tests;
mod plan;
#[cfg(test)]
mod plan_tests;
mod progress;
mod rig;
#[cfg(test)]
mod rig_tests;
mod same;
mod scene;
mod shape;
#[cfg(test)]
mod shape_tests;
mod sky;
mod snap;
mod sounds;
mod stack;
#[cfg(test)]
mod stack_tests;
mod stand;
mod step;
mod still;
#[cfg(test)]
mod still_tests;
mod surface;
#[cfg(test)]
mod tests;
mod time_map;
mod trace;
#[cfg(test)]
mod trace_tests;
mod trail;
#[cfg(test)]
mod waiting_tests;
mod way;

pub use alone::evaluate_entity;
pub use bake::{
    About, Fit, Four, Sight, Which, bake_axes, bake_keys, bake_path, bake_turn, just_within,
    mapped, mapped_axes, mapped_path, new_point, path_in,
};
pub use color::{aspect_of, chosen_finish, finish_of, first_film};
pub use corners::corners_at;
pub use differs::{Differs, Where, differs, end_of, marks_of, moments_of, says_a_moment};
pub use drawn::as_drawn;
pub use exposed::{Daylight, daylight_of, ev_at, ev_said, exposed, exposed_at};
pub use facing::{Axes, Looks, apply, looks_back, turned_aside};
pub use film::{
    FilmFrames, FilmMoment, ShotFrames, evaluate_film, evaluate_shot, pictures_at, scene_of,
    time_in_shot,
};
pub use film_time::{Beside, Shown, Shows, goes_until, seen_at, seen_by};
pub use fit::{Turning, angles_at, apart_at_most, fit, gimbal};
pub use fog::fog_at;
pub use follow::{FollowNow, Heard, SIDES, WHENS, follows, heard, limit_of, offset_for, said_at};
pub use frame::{Frame, apart, leaning, swapped, times, undone, volume};
pub use hit::{Foot, Ground, Hit, Ray, boxes, side_of};
pub use kept::Kept;
pub use keys::{cut, handles_as_now, is_read, keys_at, numbers_of, value_at};
pub use landing::{Landing, LetGo};
pub use layers::{LAYERS, Said, TIME, angles_of, said, stays, wins};
pub use legs::{Leg, Legs, Passed, legs_of};
pub use longer::{longer, moves_until};
pub use order::{in_order, moved_with};
pub use parts::Parts;
pub use path::SAME;
pub use place::{Elsewhere, Goes, axes_elsewhere, places_at};
pub use plan::{DOWN, Marks, Named, Unseen, above, above_these, unseen};
pub use rig::{LevelNow, RIG_KINDS, RigKind, focus_weights};
pub use same::{Off, Times, reach};
pub use scene::{
    Overlay, SceneMoment, StillNeeds, Through, Whereabouts, all_across, camera_at, camera_of,
    evaluate_scene, shapes_in, whereabouts,
};
pub use shape::{Form, Shape};
pub use sky::{
    Hour, PhotoSky, Shines, SkyAt, Spot, SunAt, SunLight, SunSeen, hour_at, spot_of, suns_seen,
    world_of,
};
pub use snap::{Met, SnapTo, Snapped};
pub use sounds::{FilmSound, begins, heard_of, sample_at, sounds_of};
pub use stack::{
    Angles, LayerNow, Now, adds, angle_hidden, covered, is_alone, laid_at, layers_now, looks,
    order_of, place_for, tells, that_count, that_faces, that_lean, value_for,
};
pub use stand::{
    Rests, RigNow, dolly_at, focus_shown, has_no_size, on_rig_at, rig_shown, under_rig,
};
pub use step::{Step, StepTo};
pub use surface::{Picture, maps_not_drawn, not_drawn, written};
pub use time_map::{scene_time, spans, speed, speed_of};
pub use trace::Trace;
pub use trail::{Frames, Trail, Trails};
pub use way::{
    PIECES, Way, by_hand, corner_of, curves_of, goes_somewhere, handles_of, layer_of, looks_from,
    only_follows, passes_at, place_at, place_in_path, rests, way_of,
};
