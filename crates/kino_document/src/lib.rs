//! What a project is and how it is written to files.
//!
//! Nothing here knows about graphics cards, windows, files on disk, clocks or chance.

// The tests that all crates share call it by its name.
#[cfg(test)]
extern crate self as kino_document;

mod asleep;
mod bound;
mod by_name;
mod calc;
mod change;
mod change_json;
mod clock;
#[cfg(test)]
mod clock_tests;
mod data;
mod date;
mod ends;
mod entity_records;
#[cfg(test)]
mod entity_tests;
mod field;
mod files;
mod film_records;
mod has;
mod id;
mod in_shot;
mod json;
mod kept;
mod keyable;
mod links;
mod marks;
mod old;
mod openpbr;
mod order;
mod quick;
mod records;
mod rules;
mod scene_records;
#[cfg(test)]
mod shape;
#[cfg(test)]
mod tests;
mod unfold;
mod usual;
mod value;
mod world;

pub use asleep::{Inner, Missing, idle, own_ids};
pub use bound::{Bound, Lost, Root};
pub use by_name::ByName;
pub use calc::{Calc, WAYS, Way};
pub use change::{Change, Place, Step};
pub use data::{Data, Hash, Piece, Swap};
pub use date::day_of;
pub use entity_records::{
    Axis, Calculated, CameFrom, Code, CodeText, Dot, Drawing, DrawingBody, DrawnLine, DrawnLook,
    Edit, Exposed, Input, Knob, LONGEST_CODE, LayerMask, Lines, Map, Mark, Material, MaterialLayer,
    Part, PartAt, Physics, Pick, Plate, PlateLens, SLOTS, Scope, Shade, Spot, Standin, Stroke,
    Tile, VariantSet, Variants, Wearing, too_long,
};
pub use field::{During, Field, Names, Notes, Unknown};
pub use files::{Files, Formats, Newer, Project, Remark, formats, kind_at, number_of, version_of};
pub use film_records::{
    Alternate, Approval, Audio, BasedOn, Bus, Cdl, Edition, Fade, Framing, GradeStep, LayerRow,
    Line, Lock, Look, Marker, Mask, Note, OwnCalc, Panel, Parked, Performed, Pin, Print, Reply,
    Says, Score, Section, ShotLayer, Sound, Source, Spoken, StoryPart, Task, Timed, Title, Track,
    Transition, Voice,
};
pub use id::*;
pub use json::{Is, Json, Problem};
pub use kept::Kept;
pub use keyable::{Keyed, NOT_KEYED, Own, way_to_body};
pub use old::{fits, raise};
pub use openpbr::{OPENPBR, Property, Sort};
pub use order::Order;
pub use records::*;
pub use rules::{Breaks, Broken, FAR, Held, Rule, Was, lines_of, range, wrong_asset};
pub use scene_records::{
    Act, ActStart, AirBand, AirDust, Anchor, Axes, Beat, Calendar, Channel, Clip, Clock, Clouds,
    Contact, Continuity, Corners, Crowd, Event, FacingSpan, Fix, Focus, Fog, Follow, FoundSun, Hit,
    Hold, Home, LookAt, Override, PlainDay, PositionSpan, Raw, Release, Rig, RigPart, Row, RowId,
    Show, Sky, SkyPhoto, Stepped, StoryAt, StoryScene, SunWay, Surface, Target, Weather, Wind,
    Words, World, WorldAir, WorldExposure, WorldGround, WorldNight, WorldSun,
};
pub use unfold::{Inside, Places, Unfolded, put_in};
pub use usual::{
    Ghosts, Given, Hand, Lamps, Playing, Shadow, Showing, Small, Undoing, Usual, Working,
};
pub use value::{Color, Formula, FromRule, Handle, Key, Keys, Tone, Value};
pub use world::of_sun;
