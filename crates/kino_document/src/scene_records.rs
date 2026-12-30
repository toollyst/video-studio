//! What a scene, what stands in it and the story can say besides where things are. Most of it is
//! only kept so far.
//!
//! Kinds of something (`verb`, `kind`, `to`, `how`) are texts, and one that nobody here knows is
//! kept. `id` is only what a record calls itself. Whatever points at another one says `of`,
//! `placement` or `entity`, and an id is always a text of its own.

use std::collections::BTreeMap;

use kino_math::Time;

use crate::change::Place;
use crate::entity_records::{Calculated, Plate};
use crate::field::{During, Field, Inside, Names, Notes, Read, Said, made, record};
use crate::film_records::{
    Approval, Edition, Line, Marker, Note, Score, Sound, Task, Title, Transition,
};
use crate::id::{
    ActId, ApprovalId, BeatId, ChangeId, ClipId, ContactId, ContinuityId, CrowdId, EditionId,
    EntityId, EventId, FilmId, HitId, LineId, MarkerId, NoteId, PlacementId, PlateId, ResultId,
    SceneId, ScoreId, SoundId, StorySceneId, TaskId, TitleId, TransitionId,
};
use crate::json::{Is, Json, Problem};
use crate::order::Order;
use crate::records::{Along, Path, Point, Speed, Turn, empty};
use crate::value::{Key, Keys, Tone, Value};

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
    /// A moment that goes along with something: `film`, `bar`, `shot`, `map`, `scene`, `event`,
    /// `marker` or `line`. `spot` says where in it. It is `lost` when that is gone. For `map` the
    /// offset is the `u` of the time of a shot, also of what is cut off at its beginning, so it
    /// stays with the picture when that changes.
    Anchor {
        to: String, of: Option<String> = None, spot: Option<String> = None,
        offset: Time = Time::default(), lost: bool = false,
    }
    /// Something that is different only here. `how` is `put`, `take`, `value` or `layer`. A shot
    /// has a layer of its own like that: `value` is one with `from` as `shot`, and it lies on top
    /// of all that moves what `on` says, in this shot alone.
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
    /// `{"kind":"color","color":{"space":"srgb","v":[0.1,0.1,0.12]}}`, or the sky as it is at an
    /// hour, `{"kind":"hour"}`, or a `photo` of all that is around, `{"kind":"photo"}`. Anything
    /// else is a day as `plain` says. `time` is in seconds after midnight of the
    /// `date`, by the clocks of the place. With a `haze` of 1 it is a clear day, and with 0 nothing
    /// floats in the air. The `moon` is a sun of this scene that is not the one of the sky.
    Sky {
        kind: Option<String> = None, color: Option<Json> = None,
        time: Value<f64> = Value::Fixed(43_200.0), date: String = "2026-06-21".into(),
        haze: Value<f64> = Value::Fixed(1.0),
        sun: Option<PlacementId> = None => asleep, moon: Option<PlacementId> = None,
        clouds: Option<Clouds> = None, photo: Option<SkyPhoto> = None,
        world: Option<World> = None, plain: PlainDay = PlainDay::default(),
    }
    /// The light of a day without an hour. Its sun has so much `lux` for what faces it, comes from
    /// where `toward` goes, to the right, up and back, and is so many degrees wide. From all
    /// `around` comes so much lux of `around_color`, and `behind` is what the sky looks like, where
    /// 1 is white at a full day. All colors are light: red, green and blue of sRGB without a curve.
    PlainDay {
        lux: f64 = 100_000.0, toward: [f64; 3] = [0.5, 0.8, 0.6], size: f64 = 0.53,
        color: [f64; 3] = [1.0; 3], around: f64 = 15_000.0,
        around_color as "aroundColor": [f64; 3] = [0.8, 0.9, 1.0],
        behind: [f64; 3] = [0.25, 0.4, 0.6],
    }
    /// What the sky at an hour is made of: its `suns`, the `air` if there is any, the ground, and
    /// what is seen at night. A moon is a sun with little light. `stars` is how many times as
    /// bright as ours they are. The world has turned by the first number of `spin` in degrees at
    /// noon in Greenwich on 2000-01-01, and turns by the second in each 24 hours. A place of which
    /// nobody says where it is, is at `latlong`. So much of all
    /// light comes `through` clouds that cover everything.
    World {
        name: String = String::new(), suns: Names<WorldSun> = Names::default(),
        air: Option<WorldAir> = None, ground: WorldGround, stars: f64 = 1.0,
        spin: [f64; 2] = [0.0, 0.0], latlong: [f64; 2] = [0.0, 0.0], night: WorldNight = WorldNight::default(),
        through: f64 = 0.2, exposure: WorldExposure = WorldExposure::default(),
    }
    /// With which exposure a picture is taken when that follows the sky. The light on a level floor
    /// says it, and so much of how bright the sky is beside what stands on that floor: with a
    /// `sky` of 1 all of it, and with 0 nothing. `darker` says how many stops darker a picture
    /// is for so much light: pairs of lux and stops.
    WorldExposure { sky: f64 = 0.45, darker: Vec<[f64; 2]> = vec![], }
    /// Its `power` is in lux where no air is before it. `size` is how much of the sky it takes up
    /// from one side to the other, in degrees. Each time it comes up it is as many times as strong
    /// as the next of its `rounds` says, and after the last one comes the first.
    WorldSun {
        name: String = String::new(), way: SunWay = SunWay::default(),
        power: Value<f64> = Value::Fixed(100_000.0), temperature: Value<f64> = Value::Fixed(6500.0),
        color: Value<Tone> = Value::Fixed(Tone::default()), size: Value<f64> = Value::Fixed(0.5),
        rounds: Vec<f64> = vec![], shadows: bool = true,
    }
    /// Where a sun is. When it is `still` it is so many degrees `high`, and as many degrees
    /// `around` from the north to the east. On a `circle` it takes `every` so many seconds to go
    /// around, and at `highest`, in seconds after midnight, it is as high as `high` says. It goes
    /// around a pole that is itself `pole` degrees high and `around` from the north. When `every`
    /// is below 0 it goes the other way. With a `calendar` it is where that has it, as seen from
    /// the place of the scene on its date.
    SunWay {
        kind: String = "still".into(), high: Value<f64> = Value::Fixed(45.0),
        around: Value<f64> = Value::Fixed(0.0), every: f64 = 86_400.0, highest: f64 = 43_200.0,
        pole: f64 = 45.0, calendar: Option<Calendar> = None,
    }
    /// How a world goes around its sun, in degrees. All but `center` are numbers to multiply with
    /// 1, `t`, `t`² and so on, where `t` counts how many times as many days as `each` says went by
    /// since noon in Greenwich on 2000-01-01. The `mean` longitude of the sun gets `center` added,
    /// which has such numbers for the sine of the `anomaly`, for that of twice the anomaly and so
    /// on, and then `shift`. That is one number, and one for the sine of the `node`. The `tilt` of
    /// the axis gets as much for the cosine of the node as `sway` says. With `bends` a sun near the
    /// horizon is seen higher than it is, as Sæmundsson has it.
    Calendar {
        each: f64, mean: Vec<f64>, anomaly: Vec<f64> = vec![], center: Vec<Vec<f64>> = vec![],
        node: Vec<f64> = vec![], shift: [f64; 2] = [0.0; 2], tilt: Vec<f64> = vec![],
        sway: f64 = 0.0, bends: Option<[f64; 3]> = None,
    }
    /// It ends so many kilometers up as `height` says. On each kilometer at the ground so much red,
    /// green and blue is scattered as `scatters` says, and after each `falloff` kilometers
    /// up a third as much is left. `dust` is what floats in it, and `band` is what only takes light away high up,
    /// such as ozone.
    WorldAir {
        height: f64, scatters: [f64; 3], falloff: f64, dust: Option<AirDust> = None,
        band: Option<AirBand> = None,
    }
    /// As the air itself, but of the light that meets it so much gets lost as `takes` says, which
    /// counts what is scattered as well. The nearer `ahead` is to 1 the more of the light goes on
    /// ahead, and with 0 it goes everywhere.
    AirDust { scatters: [f64; 3], takes: [f64; 3], falloff: f64, ahead: [f64; 3], }
    /// It takes most `middle` kilometers up, and nothing `wide` kilometers above and below that.
    AirBand { takes: [f64; 3], middle: f64, wide: f64, }
    /// How many kilometers it is to the middle of the world, which part of red, green and blue the
    /// ground far away sends back, and how many kilometers above it the one stands who looks.
    WorldGround { radius: f64, color: [f64; 3] = [0.2; 3], eyes: f64 = 0.1, }
    /// A light from all around that is always there, in lux, and its color, red, green and blue.
    /// Nobody would see anything at night without it.
    WorldNight { lux: f64 = 0.0, color: [f64; 3] = [1.0; 3], }
    /// A photo of everything that is around: its middle is ahead, and its left and right edges are
    /// behind. It is turned to the right by `turn` degrees. All of its light is `lux` on a level
    /// floor. `shown` is whether it is seen behind everything, where the `color` of the sky is
    /// otherwise, and `sun` whether the sun in it is a light of its own that throws shadows.
    SkyPhoto {
        asset: String, name: String = String::new(), turn: f64 = 0.0, lux: f64 = 10_000.0,
        shown: bool = true, sun: bool = true, finds: FoundSun = FoundSun::default(),
    }
    /// What in a photo is taken for its sun: what is within `glare` degrees around the brightest
    /// place, when some of it is `brighter` than what is just `beside` it, up to so many degrees,
    /// that many times, and its light on what faces it is at least the part `part` of all light on
    /// a level floor. That sun is `size` degrees wide.
    FoundSun {
        glare: f64 = 3.0, beside: f64 = 4.5, brighter: f64 = 10.0, part: f64 = 0.1,
        size: f64 = 0.53,
    }
    /// How much of the sky they cover, up to 1, and how many meters up.
    Clouds {
        cover: Value<f64> = Value::Fixed(0.0), height: Value<f64> = Value::Fixed(2000.0) => asleep,
    }
    /// What makes things fade the further away they are. Of all light the part `density` gets lost
    /// on each meter, so that one sees about `3.9 / density` meters far. It is as thick as that up
    /// to the `height`, and above it half as thick after each `falloff` meters. Without a
    /// `falloff` it is the same everywhere. It begins `start` meters in front of the camera, and
    /// `max` is the largest part of anything that it hides. It has the color of the sky there, and
    /// the light of the sun: with a `sun_glow` of 0 that comes from everywhere, with 1 mostly from
    /// where the sun is: the nearer `ahead` is to 1 the smaller is what shines around it, and below
    /// 0 it shines on the other side. With a `color` it is just that one in the picture, whatever is done to the
    /// light. For the light of suns and lamps on its way to a thing, and what comes from all
    /// around, it is `dims` times as thick: with 0 it only hides what is far away.
    Fog {
        density: Value<f64> = Value::Fixed(0.0), color: Option<Json> = None,
        height: Value<f64> = Value::Fixed(0.0), falloff: Option<Value<f64>> = None,
        start: Value<f64> = Value::Fixed(0.0),
        sun_glow as "sunGlow": Value<f64> = Value::Fixed(0.5),
        max: Value<f64> = Value::Fixed(1.0),
        dims: Value<f64> = Value::Fixed(1.0), ahead: Value<f64> = Value::Fixed(0.7),
    }
    /// How much darker it is where little of the light from all around arrives, as in corners and
    /// where things touch. Everything within `reach` meters counts, and less the further away it
    /// is. With an `amount` of 1 as much light is missing as is taken, with 0 none, and with more
    /// it looks drawn.
    Corners {
        reach: Value<f64> = Value::Fixed(0.5), amount: Value<f64> = Value::Fixed(1.0),
    }
    /// From `t` on it is like this. `over` is how long it takes to become so.
    Weather { t: Time, kind: String, over: Time = Time::default(), }
    /// Where it blows to, in meters per second.
    Wind {
        dir: Value<[f64; 3]> = Value::Fixed([0.0, 0.0, -1.0]), power: Value<f64> = Value::Fixed(0.0),
        gust: Value<f64> = Value::Fixed(0.0),
    }

    /// `picture` is whether the camera sees it, and `shadow` whether it throws one then.
    /// `mirror` is whether any other light sees it: what is mirrored, bent and sent back. `holdout` cuts a hole and
    /// `catcher` shows only the shadows on it, both only where `picture` is.
    Show {
        picture: bool = true, shadow: bool = true, mirror: bool = true => asleep,
        holdout: bool = false => asleep, catcher: bool = false => asleep,
    }
    /// How time goes for one placement alone. `shift` is the moment of the scene at which its own
    /// time is 0, and `rate` how fast that goes on: 0 stands still there, and less runs back.
    /// Whatever else is written about the placement is at a moment of its own time.
    Clock {
        shift: Time = Time::default(), hold: Vec<Hold> = vec![], rate: Speed = Speed::default(),
        step: Vec<Stepped> = vec![],
    }
    /// At `at` of its own time it stands still, for `len` of the scene. Then it goes on from there.
    Hold { at: Time, len: Time, }
    /// Moves only every so many frames, of which there are `fps` in a second, as a fraction.
    /// `range` is one of the scene, because it is about what is on screen. Without one it is always
    /// so. Of two the last one counts.
    Stepped { range: Option<[Time; 2]> = None, every: i64, fps: [u32; 2] = [24, 1], }

    Axes { x: Keys<f64> = Keys::default(), y: Keys<f64> = Keys::default(), z: Keys<f64> = Keys::default(), }
    /// As it was recorded.
    Raw { asset: String, smooth: f64 = 0.0, }
    /// Goes where a placement does, or stays at `offset` without one. `side` is where that is as
    /// seen from it: `back`, `front`, `left` or `right`, `distance` metres away. `offset` is how
    /// much further it is. It turns with that when there is a `side`. `when` is `late`, `exact` or
    /// `early`, `soft` over how many seconds, and `most` how many metres that makes at most.
    Follow {
        target: Target, side: String = String::new(), offset: Option<[f64; 3]> = None,
        distance: Option<f64> = None, soft: f64 = 0.0, most: Option<f64> = None,
        when: String = "late".into(), room: f64 = 0.0 => asleep,
    }
    /// Looks at a placement, wherever that is. `p` of the target is where to look when it is gone.
    LookAt {
        target: Target, screen: [f64; 2] = [0.0; 2] => asleep,
        when: String = "late".into() => asleep, soft: f64 = 0.0 => asleep,
        room: f64 = 0.0 => asleep,
    }
    /// Another way to move for a while. One without an end goes on until the next one begins, and
    /// after one with an end the one before it goes on. `blend` is how long it takes to change
    /// over.
    PositionSpan {
        range: During, blend: Time = Time::default(), path: Option<Path> = None => asleep,
        axes: Option<Axes> = None => asleep, raw: Option<Raw> = None => asleep,
        follow: Option<Follow> = None,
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
    /// Any other field that changes with time: one of the placement such as `at.s`, or one of its
    /// entity such as `materials.main.base.base_color`, which is different only here then.
    Channel { on: Option<Target> = None, field: String, keys: Vec<Key<Json>> = vec![], }
    /// What a camera stands on, from the ground to the hand. `off` names those that do nothing.
    Rig {
        base: Vec<RigPart> = vec![], arm: Vec<RigPart> = vec![], head: Vec<RigPart> = vec![],
        hand: Vec<RigPart> = vec![], fix: Vec<RigPart> = vec![], off: Vec<String> = vec![],
    }
    /// What one of these does for a while, or always. The later ones lie on the earlier ones, and
    /// `blend` is how long it takes to change over. `values` are the numbers of its `kind`. How a
    /// `shake` goes is in `waves`: how fast each of them is, as how many random numbers there are
    /// in a second, and how much of it that is beside the others. Without any it is
    /// [`RigPart::HAND`].
    RigPart {
        range: Option<During> = None, kind: String, blend: Time = Time::default(),
        p: Option<[f64; 3]> = None, at: Option<LookAt> = None,
        values: BTreeMap<String, f64> = BTreeMap::new(), seed: i64 = 0,
        waves: Vec<[f64; 2]> = vec![], set: Json = empty() => asleep,
    }
    /// On what it is sharp: on a target wherever that goes, at a point `p` of it in its own axes,
    /// or so far away from the sensor, along the way it looks.
    Focus {
        range: During, blend: Time = Time::default(), target: Option<Target> = None,
        p: Option<[f64; 3]> = None, distance: Option<Value<f64>> = None,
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

impl Corners {
    /// What of it can change with time, which is all.
    pub const VALUES: [&'static str; 2] = ["reach", "amount"];

    /// All of those, with what they are called.
    pub fn values(&self) -> impl Iterator<Item = (&'static str, &Value<f64>)> {
        Self::VALUES.into_iter().zip([&self.reach, &self.amount])
    }

    /// The same, to change them.
    pub fn values_mut(&mut self) -> impl Iterator<Item = (&'static str, &mut Value<f64>)> {
        let all = [&mut self.reach, &mut self.amount];
        Self::VALUES.into_iter().zip(all)
    }
}

impl Fog {
    /// One sees so many meters far when the part of the light that gets lost on each is 1, and
    /// twice as far with half of that. Black and white are only 2% apart there (Koschmieder, 1924).
    pub const SIGHT: f64 = 3.912;

    /// What of it can change with time.
    pub const VALUES: [&'static str; 8] = [
        "density", "height", "start", "sunGlow", "max", "dims", "ahead", "falloff",
    ];

    /// All of those that it has, with what they are called.
    pub fn values(&self) -> impl Iterator<Item = (&'static str, &Value<f64>)> {
        let Self {
            density,
            color: _,
            height,
            falloff,
            start,
            sun_glow,
            max,
            dims,
            ahead,
            unknown: _,
        } = self;
        let all = [density, height, start, sun_glow, max, dims, ahead]
            .into_iter()
            .chain(falloff);
        Self::VALUES.into_iter().zip(all)
    }

    /// The same, to change them.
    pub fn values_mut(&mut self) -> impl Iterator<Item = (&'static str, &mut Value<f64>)> {
        let Self {
            density,
            color: _,
            height,
            falloff,
            start,
            sun_glow,
            max,
            dims,
            ahead,
            unknown: _,
        } = self;
        let all = [density, height, start, sun_glow, max, dims, ahead]
            .into_iter()
            .chain(falloff);
        Self::VALUES.into_iter().zip(all)
    }
}

impl RigPart {
    /// How a camera shakes that somebody holds in a hand.
    pub const HAND: [[f64; 2]; 4] = [[0.4, 1.0], [1.1, 0.6], [2.6, 0.25], [6.0, 0.08]];

    /// How it shakes, see [`RigPart`].
    #[must_use]
    pub fn hand(&self) -> &[[f64; 2]] {
        match self.waves.is_empty() {
            true => &Self::HAND,
            false => &self.waves,
        }
    }
}

impl Rig {
    /// The levels by their names, from the ground on.
    pub const LEVELS: [&str; 5] = ["base", "arm", "head", "hand", "fix"];

    /// What each of them does.
    pub fn levels(&self) -> impl Iterator<Item = (&'static str, &Vec<RigPart>)> {
        let all = [&self.base, &self.arm, &self.head, &self.hand, &self.fix];
        Self::LEVELS.into_iter().zip(all)
    }

    /// Whether nobody turned this level off.
    #[must_use]
    pub fn is_on(&self, level: &str) -> bool {
        self.off.iter().all(|off| off != level)
    }
}

pub(crate) fn none() -> Json {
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
    fn read(&mut self, json: Json, notes: &mut Notes) -> Read {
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
    fn said(&self) -> Option<Said> {
        match self {
            Self::One(text) => (!text.is_empty()).then_some(Said::One),
            Self::Each(all) => Said::each(all.iter()),
        }
    }
    #[cfg(test)]
    fn shape(_: &mut crate::shape::Shapes) -> String {
        "text or {text}".into()
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut crate::tests::Random) {
        *self = match random.below(2) {
            0 => Self::One(random.any()),
            _ => Self::Each(random.any()),
        };
    }
}

/// Whose folder a record stands in that has a line or a file of its own there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[allow(missing_docs)]
pub enum Home {
    Project,
    Scene(SceneId),
    Film(FilmId),
}

impl Home {
    /// What the folders of its kind stand in.
    pub(crate) fn folder(self) -> &'static str {
        match self {
            Self::Project => "",
            Self::Scene(_) => "scenes",
            Self::Film(_) => "films",
        }
    }

    pub(crate) fn place(self) -> Option<Place> {
        match self {
            Self::Project => None,
            Self::Scene(id) => Some(Place::Scene(id)),
            Self::Film(id) => Some(Place::Film(id)),
        }
    }

    /// Whose folder the path goes into, and the rest of the path.
    fn of(path: &str) -> (Self, &str) {
        let parts: Vec<&str> = path.splitn(3, '/').collect();
        let found = match parts[..] {
            ["scenes", id, file] => SceneId::parse(id).map(|id| (Self::Scene(id), file)),
            ["films", id, file] => FilmId::parse(id).map(|id| (Self::Film(id), file)),
            _ => None,
        };
        found.unwrap_or((Self::Project, path))
    }
}

/// A kind of such records.
pub(crate) struct Kind {
    /// What its ids begin with.
    pub letters: &'static str,
    pub name: &'static str,
    /// See [`Home::folder`].
    pub home: &'static str,
    /// Its file there. When it is a folder, each record has a file of its own in it.
    pub file: &'static str,
}

impl Kind {
    pub fn alone(&self) -> bool {
        self.file.ends_with('/')
    }

    /// The name of the format of its files.
    pub fn format(&self) -> &'static str {
        let name = self.file.rsplit('/').next().unwrap_or_default();
        name.strip_suffix(".jsonl").unwrap_or(self.name)
    }

    /// What stands in the file at this path: for whom, which kind, and the one when it is alone.
    pub fn at(path: &str) -> Option<(Home, &'static Self, Option<RowId>)> {
        let (home, file) = Home::of(path);
        let mut kinds = KINDS.iter().filter(|kind| kind.home == home.folder());
        kinds.find_map(|kind| {
            if !kind.alone() {
                return (file == kind.file).then_some((home, kind, None));
            }
            let id = file.strip_prefix(kind.file)?.strip_suffix(".json")?;
            let id = RowId::parse(id).filter(|_| id.starts_with(kind.letters))?;
            Some((home, kind, Some(id)))
        })
    }
}

macro_rules! rows {
    ($($kind:ident $id:ident $letters:literal $name:literal $home:literal $file:literal)*) => {
        /// The id of a record that has a line or a file of its own, whatever kind it is.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        #[allow(missing_docs)]
        pub enum RowId { $($kind($id),)* }

        /// Such a record.
        #[derive(Clone, Debug, PartialEq)]
        #[allow(missing_docs)]
        pub enum Row { $($kind(Box<$kind>),)* }

        const KINDS: &[Kind] =
            &[$(Kind { letters: $letters, name: $name, home: $home, file: $file },)*];

        impl RowId {
            /// `None` when it is the id of something else.
            #[must_use]
            pub fn parse(text: &str) -> Option<Self> {
                None$(.or_else(|| $id::parse(text).map(Self::$kind)))*
            }

            /// What such a record is called.
            #[must_use]
            pub fn name(&self) -> &'static str {
                self.kind().name
            }

            pub(crate) fn kind(&self) -> &'static Kind {
                let name = match self { $(Self::$kind(_) => $name,)* };
                KINDS.iter().find(|kind| kind.name == name).unwrap_or(&KINDS[0])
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
            pub(crate) fn field(&self) -> &dyn Field {
                match self { $(Self::$kind(row) => &**row,)* }
            }
            /// What a file with such records looks like, by the name of its format.
            #[cfg(test)]
            pub(crate) fn shape(format: &str, to: &mut crate::shape::Shapes) -> String {
                $(if KINDS.iter().any(|is| is.name == $name && is.format() == format) {
                    return $kind::shape(to);
                })*
                panic!("there is no {format}")
            }
            /// About half of the kinds, one of each.
            #[cfg(test)]
            pub(crate) fn some(random: &mut crate::tests::Random) -> Vec<Self> {
                let all = [$((random.below(2) == 0).then(|| Self::$kind(Box::new(random.any()))),)*];
                all.into_iter().flatten().collect()
            }
        }
    };
}
rows! {
    Contact ContactId "ct_" "contact" "scenes" "contacts.jsonl"
    Hit HitId "ht_" "hit" "scenes" "hits.jsonl"
    Event EventId "ev_" "event" "scenes" "events.jsonl"
    Beat BeatId "bt_" "beat" "scenes" "beats.jsonl"
    Crowd CrowdId "cr_" "crowd" "scenes" "crowds.jsonl"
    StoryScene StorySceneId "ss_" "storyScene" "" "story/scenes.jsonl"
    Continuity ContinuityId "cn_" "continuity" "" "story/continuity.jsonl"
    Transition TransitionId "tn_" "transition" "films" "transitions.jsonl"
    Title TitleId "cp_" "clip" "films" "layers.jsonl"
    Marker MarkerId "mk_" "marker" "films" "markers.jsonl"
    Sound SoundId "au_" "sound" "films" "audio.jsonl"
    Line LineId "li_" "line" "" "story/lines.jsonl"
    Score ScoreId "sr_" "score" "" "scores/"
    Edition EditionId "ed_" "edition" "" "editions/"
    Approval ApprovalId "ap_" "approval" "" "approvals.jsonl"
    Note NoteId "nt_" "note" "" "notes.jsonl"
    Task TaskId "ts_" "task" "" "tasks.jsonl"
    Plate PlateId "pp_" "plate" "" "plates.jsonl"
    Calculated ResultId "re_" "result" "" "results.jsonl"
}
