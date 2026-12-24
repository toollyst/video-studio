//! What a project is and how it is written to files.
//!
//! Nothing here knows about graphics cards, windows, files on disk, clocks or chance.

mod asleep;
mod change;
mod change_json;
mod field;
mod files;
mod id;
mod json;
mod links;
mod order;
mod records;
mod scene_records;
#[cfg(test)]
mod tests;
mod value;

pub use asleep::{Inner, own_ids};
pub use change::{Change, Place, Step};
pub use field::{Field, Notes, Unknown};
pub use files::{Files, Project, Remark};
pub use id::{
    ActId, BeatId, ChangeId, ClipId, ContactId, ContinuityId, CrowdId, EntityId, EventId, FilmId,
    HitId, Id, LayerId, LocationId, PlacementId, PointId, SceneId, SeedId, ShotId, StorySceneId,
    TakeId, is_id,
};
pub use json::{Is, Json, Problem};
pub use order::Order;
pub use records::*;
pub use scene_records::{
    Act, ActStart, Anchor, Axes, Beat, Channel, Clip, Clock, Clouds, Contact, Continuity, Crowd,
    Event, FacingSpan, Fix, Focus, Fog, Follow, Hit, Hold, LookAt, Override, PositionSpan, Raw,
    Release, Rig, RigPart, Row, RowId, Show, Sky, Stepped, StoryAt, StoryScene, Surface, Target,
    Weather, Wind, Words,
};
pub use value::{Color, Formula, FromRule, Handle, Key, Keys, Value};
