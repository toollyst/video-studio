//! Every record of a project. A field more is a line more here.

use std::collections::{BTreeMap, BTreeSet};

use kino_math::{AxisOrder, Quat, Time};

use crate::calc::Calc;
use crate::entity_records::{
    CameFrom, Code, DrawingBody, Edit, Material, Part, Physics, Standin, Variants, Wearing,
};
use crate::field::{Field, Inside, Names, Notes, Plain, Read, Record, called, made, record};
use crate::film_records::{
    Alternate, Audio, BasedOn, Framing, GradeStep, LayerRow, Lock, OwnCalc, Panel, Parked,
    Performed, Pin, Print, Section, ShotLayer, Source, StoryPart,
};
use crate::id::{
    EntityId, FilmId, LayerId, LineId, LocationId, PlacementId, PointId, SceneId, ShotId, SourceId,
    StorySceneId, TakeId,
};
use crate::json::{Is, Json, Problem};
use crate::kept::Kept;
use crate::keyable::KEYS;
use crate::order::Order;
use crate::scene_records::{
    Act, Anchor, Axes, Channel, Clip, Clock, Corners, FacingSpan, Focus, Fog, Follow, LookAt,
    Override, PositionSpan, Raw, Release, Rig, Show, Sky, Weather, Wind, Words,
};
use crate::value::{Key, Keys, Tone, Value};

record! {
    /// What `project.json` holds. `shotNumbers` says how new shots are called: `tens` or
    /// `letters`. Anything else counts as `tens`. `calc` are the formulas it is made with. `has`
    /// are the files with a line for each record that belong to it, here as in the others.
    Settings {
        name: String, shot_numbers as "shotNumbers": String = "tens".into(), calc: Calc,
        has: BTreeSet<String> = BTreeSet::new(),
    }

    /// Something that can be put into a scene. It is empty, and what it is comes from its `parts`:
    /// shapes, lights, cameras, as many as somebody wants, each with a short name. Lengths are in
    /// meters, `cruise` in meters per second. `materials` go by names that its parts say, and
    /// `rigMap` says which part is what we call an arm.
    Entity {
        id: EntityId, name: String, order: Order, category: String,
        forward: [f64; 3] = [0.0, 0.0, 1.0], pivot: [f64; 3] = [0.0; 3], scale: f64 = 1.0,
        cruise: Option<f64> = None, materials: Names<Material> = Names::default(),
        parts: Names<Part> = Names::default(), edits: Vec<Edit> = vec![] => asleep,
        releases: Vec<Release> = vec![] => asleep,
        variants: Variants = Variants::default() => asleep, wearing: Vec<Wearing> = vec![] => asleep,
        rig_map as "rigMap": BTreeMap<String, String> = BTreeMap::new() => asleep,
        standin: Option<Standin> = None => asleep, physics: Option<Physics> = None => asleep,
        locked: bool = false => asleep, source: CameFrom = CameFrom::default(),
        code: Vec<Code> = vec![] => asleep, has: BTreeSet<String> = BTreeSet::new(),
    }
    /// `shape` says which one, and that decides the parameters. `origin` says what of it is where
    /// it is put: the middle of it, or `floor`, that of what it stands on. A plane has no height,
    /// so for that it is the same.
    ShapeBody<P> { shape: String, origin: String = "middle".into(), params: P = P::default(), }
    /// `round` is the radius of the edges, and half a corner has `roundSteps` pieces.
    BoxSize {
        size: Value<[f64; 3]> = Value::Fixed([1.0; 3]), round: Value<f64> = Value::Fixed(0.0),
        round_steps as "roundSteps": i64 = 4,
    }
    /// So many pieces around, and up from the bottom to the top.
    BallSize { radius: Value<f64> = Value::Fixed(0.5), around: i64 = 64, up: i64 = 32, }
    /// For a cylinder and for a cone.
    RoundSize {
        radius: Value<f64> = Value::Fixed(0.5), height: Value<f64> = Value::Fixed(1.0),
        around: i64 = 64,
    }
    /// `length` is only the straight part between the two round ends, and each of those has `up`
    /// pieces.
    CapsuleSize {
        radius: Value<f64> = Value::Fixed(0.25), length: Value<f64> = Value::Fixed(0.5),
        around: i64 = 64, up: i64 = 16,
    }
    /// All of them together. They go up from the front to the back.
    StairsSize { size: Value<[f64; 3]> = Value::Fixed([1.0, 0.9, 1.4]), steps: i64 = 5, }
    /// It goes up from the front to the back.
    RampSize { size: Value<[f64; 3]> = Value::Fixed([1.0, 0.5, 2.0]), }
    /// Along x and z.
    PlaneSize { size: Value<[f64; 2]> = Value::Fixed([1.0; 2]), }
    /// Only for whoever makes the film: it has a place and is in no picture. `form` is one of
    /// [`Body::FORMS`]. Without a color it is orange.
    PointBody { form: String = "cross".into(), color: Option<Json> = None, }
    /// Everything that stands in this scene, as one thing. Its sky and its fog are not seen.
    GroupBody { scene: SceneId, }
    /// In millimeters.
    CameraBody {
        sensor: [f64; 2] = [36.0, 20.25], lens: Value<f64> = Value::Fixed(35.0),
        exposure: Exposure = Exposure::default(),
    }
    /// How much light becomes white. `shutter` is in degrees of a turn that takes as long as a
    /// frame, and `filter` and `brighter` are in stops. What moves in that time is spread over so
    /// much of its way: all of it with a `motionBlur` of 1. The shutter opens so much of that time
    /// before the moment of the picture: half with -0.5. As long as it is to `keep` how bright its
    /// scene says it is, nobody asks for the `filter`: it is as dark as it has to be then.
    Exposure {
        aperture: Value<f64> = Value::Fixed(2.8), shutter: Value<f64> = Value::Fixed(180.0),
        iso: Value<f64> = Value::Fixed(800.0), filter: Value<f64> = Value::Fixed(0.0),
        brighter: Value<f64> = Value::Fixed(0.0),
        motion_blur as "motionBlur": Value<f64> = Value::Fixed(0.0),
        opens: Value<f64> = Value::Fixed(-0.5), keep: bool = true,
    }
    /// From where something is seen. A camera without a name, and no part of any file. With
    /// `across` nothing gets smaller with the distance: it sees so many metres from left to right
    /// around `p`, and nothing that is higher than `cut`. It is `brighter` by so many stops than
    /// its scene says it is.
    View {
        p: [f64; 3], q: [f64; 4] = [0.0, 0.0, 0.0, 1.0], lens: f64 = 35.0,
        sensor: [f64; 2] = [36.0, 20.25], across: Option<f64> = None, cut: Option<f64> = None,
        brighter: f64 = 0.0,
    }
    /// A place that something goes to. `bend` is how far the middle of the way there is beside the
    /// straight one. It is no part of any file either.
    GoTo { p: [f64; 3], bend: Option<[f64; 3]> = None, }
    /// Some keys of one value, by when they are in its own time. It is no part of any file either.
    KeysOf { field: String, at: Vec<Time>, }
    /// `power` is in lux. It shines along its own -z, the way a camera looks. `temperature` is in
    /// kelvins, and `color` is what gets through something in front of it. `size` is how much of
    /// the sky it takes up from one side to the other, in degrees: edges of shadows are as soft. Without `shadows` it
    /// goes through everything.
    SunBody {
        power: Value<f64> = Value::Fixed(100_000.0), temperature: Value<f64> = Value::Fixed(6500.0),
        color: Value<Tone> = Value::Fixed(Tone::default()), size: Value<f64> = Value::Fixed(0.53),
        shadows: bool = true,
    }
    SunLight { shape: String, params: SunBody = SunBody::default(), }
    /// It shines all around. `power` is in what `unit` says, one of [`Body::UNITS`]. `size` is the
    /// radius of what shines, and beyond its `reach` it lights nothing. Without one that is where
    /// nobody sees it any more.
    BulbBody {
        power: Value<f64> = Value::Fixed(800.0), unit: String = "lumen".into(),
        temperature: Value<f64> = Value::Fixed(6500.0),
        color: Value<Tone> = Value::Fixed(Tone::default()), size: Value<f64> = Value::Fixed(0.05),
        reach: Option<Value<f64>> = None, shadows: bool = true,
    }
    BulbLight { shape: String, params: BulbBody = BulbBody::default(), }
    /// The same along its own -z. What it lights is `cone` degrees wide in all, and the part
    /// `soft` of that gets darker towards the edge.
    SpotBody {
        power: Value<f64> = Value::Fixed(800.0), unit: String = "lumen".into(),
        temperature: Value<f64> = Value::Fixed(6500.0),
        color: Value<Tone> = Value::Fixed(Tone::default()), size: Value<f64> = Value::Fixed(0.05),
        reach: Option<Value<f64>> = None, cone: Value<f64> = Value::Fixed(45.0),
        soft: Value<f64> = Value::Fixed(0.3), shadows: bool = true,
    }
    SpotLight { shape: String, params: SpotBody = SpotBody::default(), }

    /// `latlong` is where on earth it is, in degrees to the north and to the east. North is so
    /// many degrees to the right of the far side as `north` says. The clocks are `zone` hours ahead
    /// of those in Greenwich, or as many as the sun would have it.
    Location {
        id: LocationId, name: String, order: Order, sky: Sky = Sky::default() => asleep,
        north: f64 = 0.0, latlong: Option<[f64; 2]> = None,
        zone: Option<f64> = None,
        releases: Vec<Release> = vec![] => asleep,
    }
    /// `exposure` is in EV100. Of the light of the day comes in `daylight`: 1 is all of it and 0
    /// is none, as in a room without windows. As long as no sun stands in the scene it has one of
    /// its own, and `sun_shadows` is whether things throw shadows in that.
    /// With `exposure_auto` the exposure is what the light of the sky needs at each moment, and
    /// `exposure` counts for nothing. `changes` are what is different from its location only here.
    Scene {
        id: SceneId, name: String, number: String, order: Order, location: LocationId,
        length: SceneLength = SceneLength::Auto, sky: Sky = Sky::default(),
        fog: Option<Fog> = None, corners: Corners = Corners::default(),
        exposure: Option<Value<f64>> = None,
        exposure_auto as "exposureAuto": bool = false,
        daylight: Option<Value<f64>> = None, sun_shadows as "sunShadows": bool = true,
        weather: Vec<Weather> = vec![] => asleep, wind: Option<Wind> = None => asleep,
        story_scene as "storyScene": Option<StorySceneId> = None => asleep,
        changes: Vec<Override> = vec![] => asleep, has: BTreeSet<String> = BTreeSet::new(),
    }
    /// An entity put into a scene. Without a `release` it is always as the entity is now. `was`
    /// is what stood there before, and `overrides` are what is different only here. `moves` says
    /// that it has a file with its motion.
    Placement {
        id: PlacementId, entity: EntityId, order: Order, label: Option<String> = None,
        parent: Option<Parent> = None, at: At = At::default(), pinned: bool = false,
        release: Option<i64> = None => asleep, was: Option<EntityId> = None => asleep,
        states: Kept<String, Value<Json>> = Kept::default() => asleep,
        show: Show = Show::default(), clock: Clock = Clock::default(),
        overrides: Vec<Override> = vec![], moves: bool = false,
    }
    /// Another placement that this one goes along with, or a part of it. Without `inheritScale`
    /// the size of that one moves this one, but does not stretch it.
    Parent {
        placement: PlacementId, part: Option<String> = None,
        inherit_scale as "inheritScale": bool = true,
    }
    /// Where it is while nothing moves it: position, direction, size. `k` is how far it leans
    /// between the last two: along x with y, along x with z, and along y with z. With a parent
    /// all of it, and the points of its path, are as seen from there. `q` is a quaternion, or
    /// `{"e":[x,y,z],"order":"YXZ"}` in degrees, with the order of [`TurnAxes`].
    At {
        p: Value<[f64; 3]> = Value::Fixed([0.0; 3]), q: Value<Turn> = Value::default(),
        s: Value<[f64; 3]> = Value::Fixed([1.0; 3]), k: [f64; 3] = [0.0; 3],
    }

    /// How one placement moves. Of all takes only the active one counts.
    Motion { placement: PlacementId, active: Option<TakeId> = None, takes: Vec<Take> = vec![], }
    /// `status` is `pick`, `keep` or `drop`.
    Take {
        id: TakeId, name: String = String::new(), range: [Time; 2], layers: Vec<Layer> = vec![],
        performance: Option<String> = None => asleep, stars: i64 = 0 => asleep,
        status: String = String::new() => asleep, locked: bool = false => asleep,
    }
    /// What lies on what is below it. `mode` is `over`, which replaces that, or `add`, which says
    /// how much more: meters, times as large, light. `addBy` is how the angles of one that adds
    /// are added: `layer` turns by all three as one, b * x, in its own axes, and `axes` adds each
    /// to the same angle below, in the order of its own. Without it they do nothing. `weight` is
    /// how much of it counts, at a moment of the scene. `fields` are the values it is about, or
    /// all when there are none: `position`, `facing` and those of its channels. While one is
    /// `solo`, only such are seen, but not in a film that is made. `mask` are the parts it is
    /// about: one that has any is left out as long as nobody calculates parts. `body` and `face`
    /// have a name for every part.
    Layer {
        id: LayerId, from: String = "hand".into(), mode: String = "over".into(),
        add_by as "addBy": String = String::new(),
        position: Option<Position> = None, facing: Option<Facing> = None,
        name: String = String::new(), weight: Value<f64> = Value::Fixed(1.0),
        mask: Vec<String> = vec![], fields: Vec<String> = vec![], on: bool = true,
        solo: bool = false, locked: bool = false,
        acts: Vec<Act> = vec![] => asleep, clips: Vec<Clip> = vec![] => asleep,
        body: Kept<String, Keys<Json>> = Kept::default() => asleep,
        face: Kept<String, Keys<Json>> = Kept::default() => asleep,
        channels: Vec<Channel> = vec![], rig: Option<Rig> = None,
        focus: Vec<Focus> = vec![],
    }
    /// Only one of these counts: what it follows, before a path that has a moment, before `axes`,
    /// which are meters along x, y and z, each with keys of its own. An axis without keys is as it
    /// stands, or 0 in a layer that adds.
    Position {
        path: Option<Path> = None, axes: Option<Axes> = None,
        raw: Option<Raw> = None => asleep, follow: Option<Follow> = None,
        spans: Vec<PositionSpan> = vec![],
    }
    /// What looks along it does so from when it begins to lead somewhere, or from the beginning
    /// when that is at 0. `early` says something else.
    Path { points: Vec<Point> = vec![], early: Option<Early> = None, }
    /// Without a time the path only bends here. `t` is when it comes, `stay` how long it stands
    /// there then, and `arrive` and `leave` are how fast it comes and goes. With an `anchor`, `t`
    /// is where that was found last. `shape` is `auto`, `corner` or `free`. Only then `in` and
    /// `out` count: how far from the point the handles are, on the way in and out.
    Point {
        id: PointId, name: Option<String> = None, p: [f64; 3], t: Option<Time> = None,
        stay: Time = Time::default(), arrive: Pace = Pace::default(), leave: Pace = Pace::default(),
        shape: String = "auto".into(), r#in as "in": Option<[f64; 3]> = None,
        out: Option<[f64; 3]> = None,
        anchor: Option<Anchor> = None,
    }
    /// Only one of these counts: `at` before `along`, which needs a path, before `axes`. Without
    /// any it is turned as it stands.
    Facing {
        along: Option<Along> = None, at: Option<LookAt> = None, axes: Option<TurnAxes> = None,
        keys: Vec<Key<Turn>> = vec![] => asleep, raw: Option<Raw> = None => asleep,
        spans: Vec<FacingSpan> = vec![] => asleep,
    }
    /// Degrees around x, y and z, each with keys of its own. One without keys is as it stands, or
    /// 0 in a layer that adds. `order` is the outermost axis first. "YXZ" means q = Ry * Rx * Rz:
    /// z is applied to the object first, y last. Same as three.js; USD, Maya and Blender call
    /// this ZXY.
    TurnAxes {
        x: Keys<f64> = Keys::default(), y: Keys<f64> = Keys::default(),
        z: Keys<f64> = Keys::default(), order: AxisOrder = AxisOrder::default(),
    }
    /// Looks where the path goes. `reach` is over how many meters that is measured.
    Along { reach: f64 = 2.5, backwards: bool = false, tilt: bool = true, }

    /// `fps` is a fraction. The timecode is a text, so that "one hour" stays that at any rate.
    /// Colors go through `gradeBefore` of its sections, `grades` of the shot, `gradeAfter` of the
    /// sections, then `grade`, `grades` and `output` of the film.
    Film {
        id: FilmId, name: String, order: Order, fps: [u32; 2] = [24, 1],
        size: [u32; 2] = [1920, 1080],
        start_timecode as "startTimecode": String = "00:00:00:00".into(),
        last_shot_auto as "lastShotAuto": bool = false,
        retired_numbers as "retiredNumbers": BTreeSet<String> = BTreeSet::new(),
        output: Output = Output::newest("plain"), grade: Grade = Grade::default(),
        aspect: Vec<[f64; 2]> = vec![] => asleep,
        based_on as "basedOn": Option<BasedOn> = None => asleep,
        lock: Option<Lock> = None => asleep, grades: Vec<GradeStep> = vec![] => asleep,
        sections: Vec<Section> = vec![] => asleep, layers: Vec<LayerRow> = vec![] => asleep,
        audio: Audio = Audio::default(), has: BTreeSet<String> = BTreeSet::new(),
    }
    /// How light becomes colors: one of [`Output::KNOWN`]. A formula that changes gets a new
    /// version, so that a film looks the same forever.
    Output { transform: String, version: u32, }
    /// What is done to the light before that. `bright` is in stops, `contrast` leaves
    /// light as it is that is as bright as `middle`, `temperature` is in kelvin (more is warmer) and a `tint` above 0 is more
    /// magenta. `compress` pulls in colors that are too strong. Without it, `agx` does and the
    /// others do not.
    Grade {
        bright: f64 = 0.0, contrast: f64 = 1.0, temperature: f64 = 6500.0, tint: f64 = 0.0,
        compress: Option<bool> = None, middle: f64 = 0.18,
    }
    /// A `live` shot shows its scene, `panels` its `sketch`, and what any other kind shows is in
    /// `content`. One that is `off` is not in the film, but keeps its place among the shots.
    /// `alternates` are the ways to make it that are not used now. `fingerprint` is what the
    /// picture was made of when somebody last looked at it, and `handles` are frames. `calc` are
    /// the formulas for its pictures where they are others than those of the project.
    Shot {
        id: ShotId, order: Order, number: String, origin: Option<Origin> = None, kind: String,
        scene: Option<SceneId> = None, camera: Option<PlacementId> = None, length: Time,
        time: Vec<Span> = usual_time(), skip: Time = Time::default(),
        content: Content = Content::default(), name: String = String::new(),
        note: String = String::new(), off: bool = false, calc: OwnCalc = OwnCalc::default(),
        camera_clock as "cameraClock": String = "scene".into() => asleep,
        changes: Vec<Override> = vec![], pins: Vec<Pin> = vec![] => asleep,
        takes: Vec<Performed> = vec![] => asleep, stage: String = String::new() => asleep,
        status: String = String::new() => asleep, sketch: Vec<Panel> = vec![] => asleep,
        lead: Json = empty() => asleep, tail: Json = empty() => asleep,
        handles: [i64; 2] = [8, 8] => asleep, alternates: Vec<Alternate> = vec![] => asleep,
        alternate: String = String::new() => asleep, sources: Vec<Source> = vec![] => asleep,
        source: Option<SourceId> = None => asleep, framing: Vec<Framing> = vec![] => asleep,
        grades: Vec<GradeStep> = vec![] => asleep, layers: Vec<ShotLayer> = vec![] => asleep,
        lines: Vec<LineId> = vec![] => asleep,
        story_scenes as "storyScenes": Vec<StoryPart> = vec![] => asleep,
        color: Option<Json> = None => asleep, parked: Option<Parked> = None => asleep,
        fingerprint: Option<Print> = None => asleep,
    }
    /// The color of a `blank` shot, the text or the entity of a `card`, and which part of which
    /// `film`.
    Content {
        color: Option<Json> = None, text: Option<Words> = None => asleep,
        entity: Option<EntityId> = None => asleep, film: Option<FilmId> = None => asleep,
        range: Option<[Time; 2]> = None => asleep, fit: String = String::new() => asleep,
    }
    /// The shot this one was copied from, or cut off from at a moment of that shot.
    Origin { shot: ShotId, at: Option<Time> = None, }
    /// From `u` of the shot on, the scene runs at `rate` (changing to `to`) from its moment `t`.
    Span {
        u: Time, len: Option<Time> = None, rate: Speed = Speed(1, 1), to: Option<Speed> = None,
        t: Option<Time> = None,
    }
}

pub(crate) fn empty() -> Json {
    Is::Object(Vec::new()).into()
}

/// The scene from its beginning on.
pub(crate) fn usual_time() -> Vec<Span> {
    let (t, usual) = (Some(Time::default()), Span::default());
    vec![Span { t, ..usual }]
}

impl Point {
    /// When it goes on from here, if it has a moment. What stays less than no time does not stay.
    #[must_use]
    pub fn leaves(&self) -> Option<Time> {
        let stay = self.stay.flicks().max(0);
        self.t
            .map(|t| Time::from_flicks(t.flicks().saturating_add(stay)))
    }
}

impl Motion {
    /// The layers of the take that counts, from below.
    #[must_use]
    pub fn layers(&self) -> &[Layer] {
        let take = self.hand_layer().0.and_then(|take| self.takes.get(take));
        take.map_or(&[], |take| &take.layers)
    }

    /// Where the one path is that counts: the number of the active take, or of the first when
    /// none is, and in it the number of the uppermost layer made by hand. The last one lies on
    /// top.
    #[must_use]
    pub fn hand_layer(&self) -> (Option<usize>, Option<usize>) {
        let active = |take: &Take| Some(take.id) == self.active;
        let take = self.takes.iter().position(active).unwrap_or(0);
        let Some(Take { layers, .. }) = self.takes.get(take) else {
            return (None, None);
        };
        let layer = layers.iter().rposition(|layer| layer.from == "hand");
        (Some(take), layer)
    }
}

impl Output {
    /// The names, each with its newest version.
    pub const KNOWN: [(&str, u32); 3] = [("aces2", 1), ("agx", 1), ("plain", 1)];

    /// The newest version of a transform with this name.
    #[must_use]
    pub fn newest(name: &str) -> Self {
        let known = Self::KNOWN.into_iter().find(|(is, _)| *is == name);
        Self {
            transform: name.into(),
            version: known.map_or(1, |(_, version)| version),
            ..Self::default()
        }
    }

    /// Whether pictures can be made with it.
    #[must_use]
    pub fn is_known(&self) -> bool {
        let is = |(name, newest): (&str, u32)| self.transform == name && self.version <= newest;
        Self::KNOWN.into_iter().any(is)
    }
}

/// What a part of an entity is. Its `kind`, and the `shape` in it, say which one it is.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub enum Body {
    Box(ShapeBody<BoxSize>),
    Ball(ShapeBody<BallSize>),
    Cylinder(ShapeBody<RoundSize>),
    Cone(ShapeBody<RoundSize>),
    Plane(ShapeBody<PlaneSize>),
    Capsule(ShapeBody<CapsuleSize>),
    Stairs(ShapeBody<StairsSize>),
    Ramp(ShapeBody<RampSize>),
    Point(PointBody),
    Group(GroupBody),
    Camera(CameraBody),
    Sun(SunLight),
    Bulb(BulbLight),
    Spot(SpotLight),
    Drawing(DrawingBody),
    /// Kept as it is.
    Other(Json),
}

impl Default for Body {
    fn default() -> Self {
        Self::Other(empty())
    }
}

impl Field for Body {
    fn read(&mut self, json: Json, _: &mut Notes) -> Read {
        *self = Self::Other(json);
        Ok(())
    }
    fn write(&self) -> Json {
        match self {
            Self::Box(body) => body.write(),
            Self::Ball(body) => body.write(),
            Self::Cylinder(body) | Self::Cone(body) => body.write(),
            Self::Plane(body) => body.write(),
            Self::Capsule(body) => body.write(),
            Self::Stairs(body) => body.write(),
            Self::Ramp(body) => body.write(),
            Self::Point(body) => body.write(),
            Self::Group(body) => body.write(),
            Self::Camera(body) => body.write(),
            Self::Sun(body) => body.write(),
            Self::Bulb(body) => body.write(),
            Self::Spot(body) => body.write(),
            Self::Drawing(body) => body.write(),
            Self::Other(json) => json.clone(),
        }
    }
    fn inside(&mut self) -> Inside<'_> {
        match self {
            Self::Box(body) => body.inside(),
            Self::Ball(body) => body.inside(),
            Self::Cylinder(body) | Self::Cone(body) => body.inside(),
            Self::Plane(body) => body.inside(),
            Self::Capsule(body) => body.inside(),
            Self::Stairs(body) => body.inside(),
            Self::Ramp(body) => body.inside(),
            Self::Point(body) => body.inside(),
            Self::Group(body) => body.inside(),
            Self::Camera(body) => body.inside(),
            Self::Sun(body) => body.inside(),
            Self::Bulb(body) => body.inside(),
            Self::Spot(body) => body.inside(),
            Self::Drawing(body) => body.inside(),
            Self::Other(json) => json.inside(),
        }
    }
    #[cfg(test)]
    fn shape(to: &mut crate::shape::Shapes) -> String {
        let all = [
            ("shape box", ShapeBody::<BoxSize>::shape(to)),
            ("shape ball", ShapeBody::<BallSize>::shape(to)),
            ("shape cylinder", ShapeBody::<RoundSize>::shape(to)),
            ("shape cone", ShapeBody::<RoundSize>::shape(to)),
            ("shape plane", ShapeBody::<PlaneSize>::shape(to)),
            ("shape capsule", ShapeBody::<CapsuleSize>::shape(to)),
            ("shape stairs", ShapeBody::<StairsSize>::shape(to)),
            ("shape ramp", ShapeBody::<RampSize>::shape(to)),
            ("point", PointBody::shape(to)),
            ("group", GroupBody::shape(to)),
            ("camera", CameraBody::shape(to)),
            ("light sun", SunLight::shape(to)),
            ("light point", BulbLight::shape(to)),
            ("light spot", SpotLight::shape(to)),
            ("drawing", DrawingBody::shape(to)),
            ("other", Json::shape(to)),
        ];
        let all = all.map(|(kind, is)| format!("{kind}: {is}"));
        to.by_hand("Body", &all.join(", "))
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut crate::tests::Random) {
        *self = match random.below(16) {
            0 => Self::Box(random.any()),
            1 => Self::Ball(random.any()),
            2 => Self::Plane(random.any()),
            3 => Self::Camera(random.any()),
            4 => Self::Sun(random.any()),
            5 => Self::Drawing(random.any()),
            6 => Self::Cylinder(random.any()),
            7 => Self::Cone(random.any()),
            8 => Self::Capsule(random.any()),
            9 => Self::Stairs(random.any()),
            10 => Self::Ramp(random.any()),
            11 => Self::Point(random.any()),
            12 => Self::Bulb(random.any()),
            13 => Self::Spot(random.any()),
            14 => Self::Group(random.any()),
            _ => Self::Other(random.json()),
        };
    }
}

/// A value of a body that says how large, how long or how bright something is.
#[derive(Clone, Copy, Debug)]
#[allow(missing_docs)]
pub enum Length<'a> {
    One(&'a Value<f64>),
    Two(&'a Value<[f64; 2]>),
    Three(&'a Value<[f64; 3]>),
}

impl<'a> Length<'a> {
    /// `None` when it changes with time or is calculated.
    #[must_use]
    pub fn fixed(self) -> Option<&'a [f64]> {
        match self {
            Self::One(is) => is.fixed().map(std::slice::from_ref),
            Self::Two(is) => is.fixed().map(<[f64; 2]>::as_slice),
            Self::Three(is) => is.fixed().map(<[f64; 3]>::as_slice),
        }
    }
}

/// How many pieces something has: the way to it, how many, and what it can be.
pub type Count = (&'static str, i64, [i64; 2]);

impl Body {
    /// The names of the shapes.
    pub const SHAPES: [&str; 8] = [
        "box", "ball", "cylinder", "cone", "plane", "capsule", "stairs", "ramp",
    ];
    /// What can be where a shape is put.
    pub const ORIGINS: [&str; 2] = ["middle", "floor"];
    /// How a point can look.
    pub const FORMS: [&str; 3] = ["cross", "ball", "arrow"];
    /// The shapes of lights.
    pub const LIGHTS: [&str; 3] = ["point", "spot", "sun"];
    /// How the brightness of a lamp is said: all that it sends, or how bright its middle is.
    pub const UNITS: [&str; 2] = ["lumen", "candela"];

    /// The unit of a lamp.
    #[must_use]
    pub fn unit(&self) -> Option<&str> {
        match self {
            Self::Bulb(is) => Some(&is.params.unit),
            Self::Spot(is) => Some(&is.params.unit),
            _ => None,
        }
    }

    /// The color of something in front of a light.
    #[must_use]
    pub fn tone(&self) -> Option<&Value<Tone>> {
        match self {
            Self::Sun(is) => Some(&is.params.color),
            Self::Bulb(is) => Some(&is.params.color),
            Self::Spot(is) => Some(&is.params.color),
            _ => None,
        }
    }

    /// The word that says what of a shape is where it is put. `None` for all that is no shape.
    #[must_use]
    pub fn origin(&self) -> Option<&str> {
        Some(match self {
            Self::Box(is) => &is.origin,
            Self::Ball(is) => &is.origin,
            Self::Cylinder(is) | Self::Cone(is) => &is.origin,
            Self::Plane(is) => &is.origin,
            Self::Capsule(is) => &is.origin,
            Self::Stairs(is) => &is.origin,
            Self::Ramp(is) => &is.origin,
            Self::Point(_) | Self::Camera(_) | Self::Group(_) => return None,
            Self::Sun(_) | Self::Bulb(_) | Self::Spot(_) => return None,
            Self::Drawing(_) | Self::Other(_) => return None,
        })
    }

    /// The first name in it that nobody here knows.
    #[must_use]
    pub fn stranger<'a>(&'a self) -> Option<&'a str> {
        let groups: [&'a dyn Record; 2] = match self {
            Self::Box(is) => [is, &is.params],
            Self::Ball(is) => [is, &is.params],
            Self::Cylinder(is) | Self::Cone(is) => [is, &is.params],
            Self::Plane(is) => [is, &is.params],
            Self::Capsule(is) => [is, &is.params],
            Self::Stairs(is) => [is, &is.params],
            Self::Ramp(is) => [is, &is.params],
            Self::Sun(is) => [is, &is.params],
            Self::Bulb(is) => [is, &is.params],
            Self::Spot(is) => [is, &is.params],
            Self::Point(is) => [is, is],
            Self::Group(is) => [is, is],
            Self::Camera(is) => [is, is],
            Self::Drawing(_) | Self::Other(_) => return None,
        };
        let first = |group: &'a dyn Record| {
            let unknown = group.values(&mut Vec::new());
            unknown.keys().map(String::as_str).next()
        };
        groups.into_iter().find_map(first)
    }

    /// Every value that can change with time, with the way to it.
    #[must_use]
    pub fn lengths(&self) -> [Option<(&'static str, Length<'_>)>; 8] {
        use Length::{One, Three, Two};
        let some = |all: [Option<_>; 6]| {
            let [a, b, c, d, e, f] = all;
            [a, b, c, d, e, f, None, None]
        };
        let two = |one, other| some([one, other, None, None, None, None]);
        let size = |is| two(Some(("params.size", is)), None);
        let radius = |is| Some(("params.radius", One(is)));
        match self {
            Self::Box(is) => two(
                Some(("params.size", Three(&is.params.size))),
                Some(("params.round", One(&is.params.round))),
            ),
            Self::Ball(is) => two(radius(&is.params.radius), None),
            Self::Cylinder(is) | Self::Cone(is) => two(
                radius(&is.params.radius),
                Some(("params.height", One(&is.params.height))),
            ),
            Self::Plane(is) => size(Two(&is.params.size)),
            Self::Capsule(is) => two(
                radius(&is.params.radius),
                Some(("params.length", One(&is.params.length))),
            ),
            Self::Stairs(is) => size(Three(&is.params.size)),
            Self::Ramp(is) => size(Three(&is.params.size)),
            Self::Camera(is) => {
                let exposure = &is.exposure;
                [
                    ("lens", &is.lens),
                    ("exposure.aperture", &exposure.aperture),
                    ("exposure.shutter", &exposure.shutter),
                    ("exposure.iso", &exposure.iso),
                    ("exposure.filter", &exposure.filter),
                    ("exposure.brighter", &exposure.brighter),
                    ("exposure.motionBlur", &exposure.motion_blur),
                    ("exposure.opens", &exposure.opens),
                ]
                .map(|(path, is)| Some((path, One(is))))
            }
            Self::Sun(is) => {
                let is = &is.params;
                some([
                    Some(("params.power", One(&is.power))),
                    Some(("params.temperature", One(&is.temperature))),
                    Some(("params.size", One(&is.size))),
                    None,
                    None,
                    None,
                ])
            }
            Self::Bulb(is) => {
                let is = &is.params;
                some([
                    Some(("params.power", One(&is.power))),
                    Some(("params.temperature", One(&is.temperature))),
                    Some(("params.size", One(&is.size))),
                    is.reach.as_ref().map(|is| ("params.reach", One(is))),
                    None,
                    None,
                ])
            }
            Self::Spot(is) => {
                let is = &is.params;
                some([
                    Some(("params.power", One(&is.power))),
                    Some(("params.temperature", One(&is.temperature))),
                    Some(("params.size", One(&is.size))),
                    is.reach.as_ref().map(|is| ("params.reach", One(is))),
                    Some(("params.cone", One(&is.cone))),
                    Some(("params.soft", One(&is.soft))),
                ])
            }
            Self::Point(_) | Self::Group(_) => some([None; 6]),
            Self::Drawing(_) | Self::Other(_) => some([None; 6]),
        }
    }

    /// Every number of pieces.
    #[must_use]
    pub fn counts(&self) -> [Option<Count>; 2] {
        let around = |is| Some(("params.around", is, [3, 1024]));
        match self {
            Self::Box(is) => [
                Some(("params.roundSteps", is.params.round_steps, [1, 64])),
                None,
            ],
            Self::Ball(is) => [
                around(is.params.around),
                Some(("params.up", is.params.up, [2, 1024])),
            ],
            Self::Cylinder(is) | Self::Cone(is) => [around(is.params.around), None],
            Self::Capsule(is) => [
                around(is.params.around),
                Some(("params.up", is.params.up, [1, 512])),
            ],
            Self::Stairs(is) => [Some(("params.steps", is.params.steps, [1, 1024])), None],
            _ => [None; 2],
        }
    }

    /// Reads the body of a part of this kind. One nobody here knows is [`Body::Other`].
    ///
    /// # Errors
    /// When a value in it is wrong.
    pub fn of(kind: &str, json: Json) -> Result<Self, Problem> {
        Self::made(kind, json, &mut Notes::new())
    }

    fn made(kind: &str, json: Json, notes: &mut Notes) -> Result<Self, Problem> {
        let shape = match &json.is {
            Is::Object(all) => all.iter().find(|(name, _)| name == "shape"),
            _ => return Err(Problem::new(json.line, "should be a group in { }").named("body")),
        };
        let shape = shape.and_then(|(_, shape)| <String as Plain>::of(&shape.is));
        Ok(match (kind, shape.as_deref()) {
            ("shape", Some("box")) => Self::Box(made(json, notes)?),
            ("shape", Some("ball")) => Self::Ball(made(json, notes)?),
            ("shape", Some("cylinder")) => Self::Cylinder(made(json, notes)?),
            ("shape", Some("cone")) => Self::Cone(made(json, notes)?),
            ("shape", Some("plane")) => Self::Plane(made(json, notes)?),
            ("shape", Some("capsule")) => Self::Capsule(made(json, notes)?),
            ("shape", Some("stairs")) => Self::Stairs(made(json, notes)?),
            ("shape", Some("ramp")) => Self::Ramp(made(json, notes)?),
            ("point", _) => Self::Point(made(json, notes)?),
            // Until a group had a scene nobody could make one, and what one wrote by hand stays.
            ("group", _) if json.get("scene").is_some() => Self::Group(made(json, notes)?),
            ("camera", _) => Self::Camera(made(json, notes)?),
            ("light", Some("sun")) => Self::Sun(made(json, notes)?),
            ("light", Some("point")) => Self::Bulb(made(json, notes)?),
            ("light", Some("spot")) => Self::Spot(made(json, notes)?),
            ("drawing", _) => Self::Drawing(made(json, notes)?),
            _ => Self::Other(json),
        })
    }
}

impl Part {
    /// Reads the body, which is possible only when the kind is known.
    pub(crate) fn read_body(&mut self, notes: &mut Notes) -> Result<(), Problem> {
        if !Self::BODIES.contains(&self.kind.as_str()) && self.body == Body::default() {
            return Ok(());
        }
        let mut own = Notes::new();
        self.body = Body::made(&self.kind, self.body.write(), &mut own)?;
        // The keys of a drawing do not count yet, and all others do.
        own.retain(|note| note.why != KEYS || matches!(self.body, Body::Drawing(_)));
        notes.extend(own);
        Ok(())
    }
}

impl Entity {
    /// Reads the bodies of all its parts.
    pub(crate) fn read_bodies(&mut self, notes: &mut Notes) -> Result<(), Problem> {
        let mut all = self.parts.values_mut();
        all.try_for_each(|part| part.read_body(notes))
    }
}

/// How long a scene is. `Auto` is as long as what happens in it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(missing_docs)]
pub enum SceneLength {
    Auto,
    Fixed(Time),
}

impl Plain for SceneLength {
    called!("SceneLength" +);
    const WANTED: &str = "\"auto\" or a whole number of flicks";
    fn of(is: &Is) -> Option<Self> {
        match is {
            Is::Text(text) if text == "auto" => Some(Self::Auto),
            _ => Plain::of(is).map(Self::Fixed),
        }
    }
    fn to(&self) -> Is {
        match self {
            Self::Auto => Is::Text("auto".into()),
            Self::Fixed(time) => time.to(),
        }
    }
}

/// How fast time runs, as a fraction. It can stand still and run backwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speed(pub i32, pub u32);

impl Default for Speed {
    fn default() -> Self {
        Self(1, 1)
    }
}

impl Plain for Speed {
    called!("Speed" +);
    const WANTED: &str = "a fraction such as [1,2]";
    fn of(is: &Is) -> Option<Self> {
        let [above, below] = <[i64; 2]>::of(is)?;
        let below = u32::try_from(below).ok().filter(|below| *below > 0)?;
        Some(Self(i32::try_from(above).ok()?, below))
    }
    fn to(&self) -> Is {
        [i64::from(self.0), i64::from(self.1)].to()
    }
}

/// How fast something passes a point: `auto`, `even` (as on the way there, or from there),
/// `slow` (it stops), or so many meters per second. Any other word is kept and counts as `auto`.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub enum Pace {
    Word(String),
    Speed(f64),
}

impl Default for Pace {
    fn default() -> Self {
        Self::Word("auto".into())
    }
}

impl Plain for Pace {
    called!("Pace" +);
    const WANTED: &str = "\"auto\", \"even\", \"slow\" or a number";
    fn of(is: &Is) -> Option<Self> {
        match is {
            Is::Text(text) => Some(Self::Word(text.clone())),
            _ => Plain::of(is).map(Self::Speed),
        }
    }
    fn to(&self) -> Is {
        match self {
            Self::Word(word) => Is::Text(word.clone()),
            Self::Speed(speed) => speed.to(),
        }
    }
}

/// From when on something looks along a path that has not begun yet: `start` is only when it does,
/// `always` from the beginning, and a time is from that moment of its own on. Any other word is
/// kept and counts as if there was none.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub enum Early {
    Word(String),
    At(Time),
}

impl Default for Early {
    fn default() -> Self {
        Self::Word(Self::START.into())
    }
}

impl Early {
    /// Only when the path begins.
    pub const START: &str = "start";
    /// From the beginning.
    pub const ALWAYS: &str = "always";
}

impl Path {
    /// The moment from which on something looks along it, when `early` says one. One after the
    /// path says nothing.
    #[must_use]
    pub fn early_at(&self) -> Option<Time> {
        let last = self.points.iter().filter_map(|point| point.t).max();
        match self.early {
            Some(Early::At(t)) => Some(t).filter(|t| Some(*t) < last),
            _ => None,
        }
    }
}

impl Plain for Early {
    called!("Early" +);
    const WANTED: &str = "\"start\", \"always\" or a time";
    fn of(is: &Is) -> Option<Self> {
        match is {
            Is::Text(text) => Some(Self::Word(text.clone())),
            _ => Plain::of(is).map(Self::At),
        }
    }
    fn to(&self) -> Is {
        match self {
            Self::Word(word) => Is::Text(word.clone()),
            Self::At(t) => t.to(),
        }
    }
}

/// A direction in space: a quaternion x, y, z, w, or three angles as somebody gave them. One
/// without a length is read too, so that a check can say what is wrong with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    /// The quaternion.
    Quat([f64; 4]),
    /// Degrees around x, y and z, whatever the order is. They can go around more than once.
    Angles([f64; 3], AxisOrder),
}

impl Default for Turn {
    fn default() -> Self {
        Self::Quat([0.0, 0.0, 0.0, 1.0])
    }
}

impl Turn {
    /// The quaternion, to the last digit of the file when it stands there.
    #[must_use]
    pub fn q(&self) -> [f64; 4] {
        match self {
            Self::Quat(q) => *q,
            Self::Angles(e, order) => order.turn(*e).0,
        }
    }

    /// The angles in this order. Those that are not written like that are the usual ones.
    #[must_use]
    pub fn angles(&self, order: AxisOrder) -> [f64; 3] {
        match self {
            Self::Angles(e, is) if *is == order => *e,
            _ => order.read(Quat(self.q())),
        }
    }

    /// Another direction, written the way this one is. Angles go on from what they are.
    #[must_use]
    pub fn changed_to(&self, q: Quat) -> Self {
        let Self::Angles(e, order) = self else {
            return Self::Quat(q.0);
        };
        let new = order.near(q, *e);
        // Less is only rounding.
        let new = [0, 1, 2].map(|i| {
            if (new[i] - e[i]).abs() < 1e-9 {
                e[i]
            } else {
                new[i]
            }
        });
        Self::Angles(new, *order)
    }
}

impl Plain for Turn {
    called!("Turn" +);
    const WANTED: &str = "a list of 4 numbers, or {\"e\":[x,y,z],\"order\":\"YXZ\"} in degrees";
    fn of(is: &Is) -> Option<Self> {
        let Is::Object(all) = is else {
            return <[f64; 4]>::of(is).map(Self::Quat);
        };
        let (mut e, mut order) = (None, AxisOrder::default());
        for (name, one) in all {
            // Nobody could write down again what is not known here.
            match name.as_str() {
                "e" => e = Some(<[f64; 3]>::of(&one.is)?),
                "order" => order = AxisOrder::of(&one.is)?,
                _ => return None,
            }
        }
        Some(Self::Angles(e?, order))
    }
    fn to(&self) -> Is {
        match self {
            Self::Quat(q) => q.to(),
            Self::Angles(e, order) => Is::Object(vec![
                ("e".into(), e.to().into()),
                ("order".into(), order.to().into()),
            ]),
        }
    }
}

impl Plain for AxisOrder {
    called!("AxisOrder" +);
    const WANTED: &str = "XYZ, XZY, YXZ, YZX, ZXY or ZYX";
    fn of(is: &Is) -> Option<Self> {
        Self::named(is.text()?)
    }
    fn to(&self) -> Is {
        Is::Text(self.name().into())
    }
}

/// What commands call the three angles of a direction, each of which can change with time.
pub const ANGLES: [&str; 3] = ["turn.x", "turn.y", "turn.z"];

/// The same for where something is along each of the three axes.
pub const PLACES: [&str; 3] = ["place.x", "place.y", "place.z"];

/// What x, y and z have in common, whatever they are about.
macro_rules! three {
    ($name:ident) => {
        impl $name {
            /// The keys of x, y and z.
            #[must_use]
            pub fn all(&self) -> [&Keys<f64>; 3] {
                [&self.x, &self.y, &self.z]
            }

            /// The same, to change them.
            pub fn all_mut(&mut self) -> [&mut Keys<f64>; 3] {
                [&mut self.x, &mut self.y, &mut self.z]
            }

            /// The moments of all its keys, one axis after the other.
            pub fn moments(&self) -> impl Iterator<Item = Time> {
                let keys = self.all().into_iter().flat_map(|axis| &axis.keys);
                keys.map(|key| key.t)
            }

            /// Whether there is a key for any of the three.
            #[must_use]
            pub fn say_something(&self) -> bool {
                self.all().iter().any(|axis| !axis.keys.is_empty())
            }
        }
    };
}

three!(Axes);
three!(TurnAxes);

impl TurnAxes {
    /// No angle goes further than this, in degrees. Beyond it there are too few digits left for
    /// the turn itself, and nobody can count how often it goes around.
    pub const FAR: f64 = 1e6;

    /// Whether a key and its handles stay within that.
    #[must_use]
    pub fn can_be_counted(key: &Key<f64>) -> bool {
        let handles = [&key.r#in, &key.out].into_iter().flatten();
        let mut all = handles.map(|handle| handle.v).chain([key.v]);
        all.all(|x| x.abs() <= Self::FAR)
    }
}

impl Layer {
    /// What it says about where something is along each axis, when that is something and no path
    /// says it.
    #[must_use]
    pub fn going(&self) -> Option<&Axes> {
        let position = self.position.as_ref()?;
        let points = position.path.iter().flat_map(|path| &path.points);
        let has_moments = points.into_iter().any(|point| point.t.is_some());
        let axes = position.axes.as_ref()?;
        (!has_moments && axes.say_something()).then_some(axes)
    }

    /// What it says about the three angles, when that is something.
    #[must_use]
    pub fn turning(&self) -> Option<&TurnAxes> {
        let axes = self.facing.as_ref()?.axes.as_ref()?;
        axes.say_something().then_some(axes)
    }
}
