//! A project, a scene and a time in, and what is where at that moment out. A frame of a film
//! is one of its shots at one moment of the scene of that shot.
//!
//! Only the time decides. Nothing here remembers the picture before or looks at a clock, and
//! no scene knows how many pictures a second has. Every number comes from adding, multiplying,
//! dividing and square roots in a fixed order, so it has the same bits on every system.

mod all_in;
mod alone;
mod differs;
mod few;
mod film;
mod frame;
mod gap;
mod kept;
mod layers;
mod look;
mod moves;
mod order;
mod scene;
mod seen;
mod sky;
mod stand;
mod still;
#[cfg(test)]
mod tests;
mod way;

pub use alone::evaluate_entity;
pub use differs::{Differs, Where, differs, end_of, marks_of, moments_of, says_a_moment};
pub use film::anchors::{Anchors, Found};
pub use film::film_time::{Beside, Shown, Shows, goes_until, seen_at, seen_by};
pub use film::longer::{longer, moves_until};
pub use film::open_for::WholeFrame;
pub use film::parts::Parts;
pub use film::sounds::{FilmSound, Ring, begins, heard_of, sample_at, sounds_of};
pub use film::time_map::{scene_time, spans, speed, speed_of};
pub use film::{
    FilmFrames, FilmMoment, ShotFrames, evaluate_film, evaluate_shot, pictures_at, scene_of,
    time_in_shot,
};
pub use frame::{Frame, apart, leaning, swapped, times, undone, volume};
pub use gap::shot::InGap;
pub use gap::{BRIEF, Gap};
pub use kept::Kept;
pub use layers::bake::{
    About, Fit, Four, Sight, Which, bake_axes, bake_keys, bake_path, bake_turn, just_within,
    mapped, mapped_axes, mapped_path, new_point, path_in,
};
pub use layers::drawn::as_drawn;
pub use layers::fit::{Turning, angles_at, apart_at_most, fit, gimbal};
pub use layers::keys::{ValueLine, cut, handles_as_now, is_read, keys_at, numbers_of, value_at};
pub use layers::place::{Elsewhere, Goes, axes_elsewhere, places_at};
pub use layers::same::{Off, Times, reach};
pub use layers::stack::{
    Angles, LayerNow, Now, adds, angle_hidden, covered, is_alone, laid_at, layers_now, looks,
    order_of, place_for, tells, that_count, that_faces, that_lean, value_for,
};
pub use layers::{LAYERS, Said, TIME, angles_of, said, stays, wins};
pub use look::color::{aspect_of, chosen_finish, finish_in, finish_of, first_film};
pub use look::corners::corners_at;
pub use look::exposed::{Daylight, daylight_of, ev_at, ev_said, exposed, exposed_at};
pub use look::fog::fog_at;
pub use look::shape::{Form, Shape};
pub use look::surface::{Picture, maps_not_drawn, not_drawn, written};
pub use order::{in_order, moved_with};
pub use scene::{
    Overlay, SceneMoment, StillNeeds, Through, Whereabouts, all_across, camera_at, camera_of,
    evaluate_scene, shapes_in, whereabouts,
};
pub use seen::hit::{Foot, Ground, Hit, Ray, boxes, side_of};
pub use seen::landing::{Landing, LetGo};
pub use seen::plan::{DOWN, Marks, Named, Unseen, above, above_seen, above_these, unseen};
pub use seen::snap::{Met, SnapTo, Snapped};
pub use seen::step::{Step, StepTo};
pub use sky::{
    Hour, PhotoSky, Shines, SkyAt, Spot, SunAt, SunLight, SunSeen, hour_at, spot_of, suns_seen,
    world_of,
};
pub use stand::{
    Rests, RigNow, dolly_at, focus_shown, has_no_size, on_rig_at, rig_shown, under_rig,
};
pub use way::facing::{Axes, Looks, apply, looks_back, turned_aside};
pub use way::follow::{
    FollowNow, Heard, SIDES, WHENS, follows, heard, limit_of, offset_for, said_at,
};
pub use way::legs::{Leg, Legs, Passed, legs_of};
pub use way::path::SAME;
pub use way::rig::{LevelNow, RIG_KINDS, RigKind, focus_weights};
pub use way::trace::Trace;
pub use way::trail::{Frames, Trail, Trails};
pub use way::{
    PIECES, Track, Way, by_hand, corner_of, curves_of, goes_somewhere, handles_of, layer_of,
    looks_from, only_follows, passes_at, place_at, place_in_path, rests, way_of,
};
