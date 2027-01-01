//! The engine: a project and a time in, a picture out.
//!
//! The half that knows projects and the half that draws meet here and nowhere else.
//! The browser and every other program go through this crate.

mod answer;
mod ask;
mod clock;
mod curves;
mod differ;
mod engine;
mod film;
mod follow;
mod hangul;
mod info;
mod keys;
mod landing;
mod legs;
mod lens;
mod live;
mod markers;
mod material;
mod mesh;
mod outline;
mod pace;
mod pick;
mod picture_file;
mod problems;
mod rig;
mod rows;
mod same_everywhere;
mod sample;
mod seek;
mod set;
mod sky;
mod sounds;
#[cfg(test)]
mod tests;
mod whole;

pub use answer::files_as_text;
pub use ask::{LeftOut, where_is};
pub use engine::{
    Engine, Onion, Small,
    export::{Export, Part},
    photo::{Photo, Piece, Wanted},
};
pub use film::{camera_of_shot, film_table, frame_of, placement_name, tape_of, timecode_of, view};
pub use info::{info, seconds};
pub use kino_assets::{Found as FoundPicture, Levels, prepare};
pub use kino_audio::{Depth, is_sound};
#[cfg(target_arch = "wasm32")]
pub use kino_commands::COMPOSE;
pub use kino_commands::{
    About, Cost, History, Ran, Refusal, Set, Wrong, about, new_project, run_file, run_text,
};
pub use kino_document::{
    EntityId, Field, Files, FilmId, Given, Is, Json, LayerId, OPENPBR, PlacementId, Project,
    Property, Remark, SceneId, ShotId, Usual, View,
};
pub use kino_evaluate::{FilmFrames, FilmMoment, Parts, Through, first_film};
pub use kino_frame::{
    Behind, Camera, Exposure, Finish, Light, Maps, MeshKey, Moment, PaintKey, PictureKey, Place,
    Surface, Thing, Transform,
};
pub use kino_gpu::{Gpu, GpuError, Picture, wgpu};
pub use kino_math::{FLICKS_PER_SECOND, FrameRate, Mat3, Quat, Time, Timecode};
pub use kino_mesh::{Mesh, Model, Unreadable, ball, block, plane};
pub use kino_render::Skipped;
pub use kino_store::{
    Disk, Folder, Found, Kind, Memory, Store, Sum, Trouble, Write, look, look_as, sum,
};
pub use live::LiveSounds;
pub use mesh::mesh_info;
pub use pace::Pace;
pub use picture_file::picture_file;
pub use problems::check;
pub use same_everywhere::same_everywhere;
pub use sample::{sample, sample_meshes};
pub use set::set_of;
pub use sounds::{FilmSound, Packing, SoundFile, sound_file, sound_paths};
