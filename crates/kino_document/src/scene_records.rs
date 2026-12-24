//! What a scene, what stands in it and the story can say besides where things are. Most of it is
//! only kept so far.
//!
//! Kinds of something (`verb`, `kind`, `to`, `how`) are texts, and one that nobody here knows is
//! kept. `id` is only what a record calls itself. Whatever points at another one says `of`,
//! `placement` or `entity`, and an id is always a text of its own.

use std::collections::BTreeMap;

use kino_math::Time;

use crate::field::{Field, Inside, Notes, made, record};
use crate::id::{
    ActId, BeatId, ChangeId, ClipId, ContactId, ContinuityId, CrowdId, EntityId, EventId, HitId,
    PlacementId, StorySceneId,
};
use crate::json::{Is, Json, Problem};
use crate::order::Order;
use crate::records::{Along, Path, Point, Speed, Turn, empty};
use crate::value::{Key, Keys, Value};

record! {
    /// What something is about. When nothing is said, it is the world. `inside` is what stands in
    /// a group, from the outermost on.
    Target {
        entity: Option<EntityId> = None, placement: Option<PlacementId> = None,
        inside: Vec<PlacementId> = vec![], part: Option<String> = None,
        surface: Option<Surface> = None, p: Option<[f64; 3]> = None,
    }
    /// A place on a surface: in which triangle and where in it, and where that was.
    Surface { part: Option<String> = None, face: i64, uvw: [f64; 3], p: [f64; 3], n: [f64; 3], }
    /// A moment that goes along with something: `film`, `bar`, `shot`, `scene`, `event`, `marker`
    /// or `line`. `spot` says where in it. It is `lost` when that is gone.
    Anchor {
        to: String, of: Option<String> = None, spot: Option<String> = None,
        offset: Time = Time::default(), lost: bool = false,
    }
    /// Something that is different only here. `how` is `put`, `take`, `value` or `layer`.
    Override {
        id: ChangeId, on: Option<Target> = None, field: String = String::new(),
        how: String = "value".into(), value: Option<Json> = None,
    }
    /// A state of an entity or a location that others can hold on to.
    Release {
        number: i64, hash: String, note: String = String::new(), by: String = String::new(),
        at: String = String::new(),
    }

    /// What is behind everything: `{"kind":"day"}`, or one color,
    /// `{"kind":"color","color":{"space":"srgb","v":[0.1,0.1,0.12]}}`. Anything else is a day.
    Sky {
        kind: Option<String> = None, color: Option<Json> = None,
        sun: Option<PlacementId> = None => asleep, moon: Option<PlacementId> = None => asleep,
        clouds: Option<Clouds> = None => asleep,
    }
    /// In meters.
    Clouds { cover: Value<f64> = Value::Fixed(0.0), height: Value<f64> = Value::Fixed(2000.0), }
    /// How much gets lost on each meter.
    Fog {
        density: Value<f64> = Value::Fixed(0.0), color: Option<Json> = None,
        height: Option<Value<f64>> = None,
    }
    /// From `t` on it is like this. `over` is how long it takes to become so.
    Weather { t: Time, kind: String, over: Time = Time::default(), }
    /// Where it blows to, in meters per second.
    Wind {
        dir: Value<[f64; 3]> = Value::Fixed([0.0, 0.0, -1.0]), power: Value<f64> = Value::Fixed(0.0),
        gust: Value<f64> = Value::Fixed(0.0),
    }

    /// `picture` is whether the camera sees it, and `mirror` whether any other light does that
    /// is not a shadow: what is mirrored, bent and sent back. `holdout` cuts a hole and
    /// `catcher` shows only the shadows on it, both only where `picture` is.
    Show {
        picture: bool = true, shadow: bool = true, mirror: bool = true, holdout: bool = false,
        catcher: bool = false,
    }
    /// How time goes for one placement alone.
    Clock {
        shift: Time = Time::default(), hold: Vec<Hold> = vec![], rate: Speed = Speed::default(),
        step: Vec<Stepped> = vec![],
    }
    Hold { at: Time, len: Time, }
    /// Moves only every so many frames.
    Stepped { range: [Time; 2], every: i64, }

    Axes { x: Keys<f64> = Keys::default(), y: Keys<f64> = Keys::default(), z: Keys<f64> = Keys::default(), }
    /// As it was recorded.
    Raw { asset: String, smooth: f64 = 0.0, }
    Follow {
        target: Target, offset: Option<[f64; 3]> = None, distance: Option<f64> = None,
        soft: f64 = 0.0, most: Option<f64> = None, when: String = "late".into(), room: f64 = 0.0,
    }
    LookAt {
        target: Target, screen: [f64; 2] = [0.0; 2], when: String = "late".into(),
        soft: f64 = 0.0, room: f64 = 0.0,
    }
    /// Another way to move for a while. `blend` is how long it takes to change over.
    PositionSpan {
        range: [Time; 2], blend: Time = Time::default(), path: Option<Path> = None,
        axes: Option<Axes> = None, raw: Option<Raw> = None, follow: Option<Follow> = None,
    }
    FacingSpan {
        range: [Time; 2], blend: Time = Time::default(), along: Option<Along> = None,
        at: Option<LookAt> = None, keys: Vec<Key<Turn>> = vec![], raw: Option<Raw> = None,
    }
    /// A recorded motion on the timeline. `in` and `out` are how long it blends.
    Clip {
        id: ClipId, asset: String, start: Time, from: Time = Time::default(),
        len: Option<Time> = None, rate: Speed = Speed::default(), repeat: bool = false,
        r#in as "in": Time = Time::default(), out: Time = Time::default(),
        shape: String = String::new(), mirror: bool = false,
    }
    /// Any other field that changes with time.
    Channel { on: Option<Target> = None, field: String, keys: Vec<Key<Json>> = vec![], }
    /// What a camera stands on, from the ground to the hand.
    Rig {
        base: Vec<RigPart> = vec![], arm: Vec<RigPart> = vec![], head: Vec<RigPart> = vec![],
        hand: Vec<RigPart> = vec![], fix: Vec<RigPart> = vec![],
    }
    RigPart { range: [Time; 2], kind: String, blend: Time = Time::default(), set: Json = empty(), }
    Focus {
        range: [Time; 2], blend: Time = Time::default(), target: Option<Target> = None,
        distance: Option<Value<f64>> = None,
    }
    /// Something that is done, such as `walk`. `lane` is `body`, `hand` or `eyes`.
    Act {
        id: ActId, beat: Option<BeatId> = None, verb: String, to: Option<Target> = None,
        path: Vec<Point> = vec![], len: Time, start: ActStart = ActStart::default(),
        lane: String = "body".into(), locked: bool = false,
    }
    /// At a moment, or when another act begins or ends.
    ActStart {
        at: Option<Time> = None, after: Option<ActId> = None, edge: String = "end".into(),
        offset: Time = Time::default(), anchor: Option<Anchor> = None,
    }

    /// Two things that touch for a while: `step`, `grip` or `ride`. `lead` says which one goes
    /// where the other is.
    Contact {
        id: ContactId, kind: String = String::new(), who: Target, spot: String = String::new(),
        to: Target, start: Time, end: Option<Time> = None,
        ease_in as "easeIn": Time = Time::default(), ease_out as "easeOut": Time = Time::default(),
        lead: String = "to".into(),
    }
    /// One thing that hits another: where, how fast it comes and how fast it goes.
    Hit {
        id: HitId, t: Time, from: Target, to: Target, p: Option<[f64; 3]> = None,
        enter: Option<[f64; 3]> = None, leave: Option<[f64; 3]> = None, bound: Vec<String> = vec![],
    }
    /// What somebody changed about the `n`th event with this name that comes from a placement.
    Event {
        id: EventId, of: PlacementId, name: String, n: i64, off: bool = false,
        shift: Time = Time::default(), set: Json = empty(),
    }
    /// A card that says what happens.
    Beat { id: BeatId, order: Order, text: Words, hold: Option<Time> = None, }
    Crowd {
        id: CrowdId, name: String = String::new(), seed: i64 = 0, cast: Json = none(),
        area: Json = empty(), acts: Json = none(), fixes: Vec<Fix> = vec![],
    }
    /// What is different about one person of a crowd.
    Fix {
        id: ChangeId, person: i64, on: bool = true, how: String = "value".into(),
        field: String = String::new(), value: Option<Json> = None,
    }
    /// A scene of the script. The scenes that show it point here. `storyTime` is in minutes
    /// since midnight.
    StoryScene {
        id: StorySceneId, number: String = String::new(), locked: bool = false,
        title: Words = Words::default(), place: Words = Words::default(),
        day_night as "dayNight": String = String::new(), story_day as "storyDay": Option<i64> = None,
        story_time as "storyTime": Option<i64> = None,
        story_order as "storyOrder": Option<Order> = None, script: Option<String> = None,
    }
    /// What is so in a part of the story, such as a torn sleeve.
    Continuity {
        id: ContinuityId, entity: EntityId, axis: String, value: Json, from: StoryAt,
        until: Option<StoryAt> = None,
    }
    StoryAt { story_scene as "storyScene": StorySceneId, t: Option<Time> = None, }
}

fn none() -> Json {
    Is::List(Vec::new()).into()
}

/// What people read: one text, or one for each language, `{"ko":"…","en":"…"}`.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub enum Words {
    One(String),
    Each(BTreeMap<String, String>),
}

impl Default for Words {
    fn default() -> Self {
        Self::One(String::new())
    }
}

impl Field for Words {
    fn read(&mut self, json: Json, notes: &mut Notes) -> Result<(), Problem> {
        *self = match &json.is {
            Is::Object(_) => Self::Each(made(json, notes)?),
            _ => Self::One(made(json, notes)?),
        };
        Ok(())
    }
    fn write(&self) -> Json {
        match self {
            Self::One(text) => text.write(),
            Self::Each(all) => all.write(),
        }
    }
    fn inside(&mut self) -> Inside<'_> {
        match self {
            Self::One(_) => Inside::Plain,
            Self::Each(_) => Inside::Free,
        }
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut crate::tests::Random) {
        *self = match random.below(2) {
            0 => Self::One(random.any()),
            _ => Self::Each(random.any()),
        };
    }
}

macro_rules! rows {
    ($($kind:ident $id:ident $letters:literal $name:literal $file:literal $in_scene:literal)*) => {
        /// The id of a record that stands on a line of its own file, whatever kind it is.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        #[allow(missing_docs)]
        pub enum RowId { $($kind($id),)* }

        /// Such a record.
        #[derive(Clone, Debug, PartialEq)]
        #[allow(missing_docs)]
        pub enum Row { $($kind(Box<$kind>),)* }

        impl RowId {
            /// `None` when it is the id of something else.
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                None$(.or_else(|| $id::parse(text).map(Self::$kind)))*
            }

            /// What it is called, its file without the end, and whether that is one of a scene.
            #[must_use]
            pub fn about(&self) -> (&'static str, &'static str, bool) {
                match self { $(Self::$kind(_) => ($name, $file, $in_scene),)* }
            }

            /// The first letters of the ids in this file, of a scene or of the story.
            pub(crate) fn letters_in(file: &str, in_scene: bool) -> Option<&'static str> {
                let file = file.strip_suffix(".jsonl")?;
                let all = [$(($letters, $file, $in_scene)),*];
                all.iter().find(|one| (one.1, one.2) == (file, in_scene)).map(|one| one.0)
            }

            /// Reads the record with this id.
            pub(crate) fn read(self, json: Json, notes: &mut Notes) -> Result<Row, Problem> {
                Ok(match self { $(Self::$kind(_) => Row::$kind(Box::new(made(json, notes)?)),)* })
            }
        }

        impl std::fmt::Display for RowId {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                match self { $(Self::$kind(id) => id.fmt(f),)* }
            }
        }

        impl Row {
            pub(crate) fn id(&self) -> RowId {
                match self { $(Self::$kind(row) => RowId::$kind(row.id),)* }
            }
            pub(crate) fn copy(&self) -> Box<dyn Field> {
                match self { $(Self::$kind(row) => row.clone(),)* }
            }
            pub(crate) fn write(&self) -> Json {
                match self { $(Self::$kind(row) => row.write(),)* }
            }
            #[cfg(test)]
            pub(crate) fn some(random: &mut crate::tests::Random) -> Vec<(bool, Self)> {
                vec![$(($in_scene, Self::$kind(Box::new(random.any()))),)*]
            }
        }
    };
}
rows! {
    Contact ContactId "ct_" "contact" "contacts" true
    Hit HitId "ht_" "hit" "hits" true
    Event EventId "ev_" "event" "events" true
    Beat BeatId "bt_" "beat" "beats" true
    Crowd CrowdId "cr_" "crowd" "crowds" true
    StoryScene StorySceneId "ss_" "storyScene" "scenes" false
    Continuity ContinuityId "cn_" "continuity" "continuity" false
}
