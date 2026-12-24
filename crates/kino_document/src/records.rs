//! Every record of a project. A field more is a line more here.

use std::collections::BTreeSet;

use kino_math::Time;

use crate::field::{Field, Notes, Plain, made, record};
use crate::id::{
    EntityId, FilmId, LayerId, LocationId, PlacementId, PointId, SceneId, ShotId, TakeId,
};
use crate::json::{Is, Json, Problem};
use crate::order::Order;
use crate::value::Value;

record! {
    /// What `project.json` holds. `shotNumbers` says how new shots are called: `tens` or
    /// `letters`. Anything else counts as `tens`.
    Settings { name: String, shot_numbers as "shotNumbers": String = "tens".into(), }

    /// Something that can be put into a scene: a shape, a camera, later a text or a sound.
    /// Lengths are in meters, `cruise` in meters per second.
    Entity {
        id: EntityId, name: String, order: Order, kind: String, category: String, body: Body,
        forward: [f64; 3] = [0.0, 0.0, 1.0], pivot: [f64; 3] = [0.0; 3], scale: f64 = 1.0,
        cruise: Option<f64> = None, materials: Json = empty(),
    }
    /// `shape` says which one, and that decides the parameters.
    ShapeBody<P> { shape: String, params: P = P::default(), }
    BoxSize { size: Value<[f64; 3]> = Value::Fixed([1.0; 3]), }
    BallSize { radius: Value<f64> = Value::Fixed(0.5), }
    /// Along x and z.
    PlaneSize { size: Value<[f64; 2]> = Value::Fixed([1.0; 2]), }
    /// In millimeters.
    CameraBody { sensor: [f64; 2] = [36.0, 20.25], lens: Value<f64> = Value::Fixed(35.0), }
    /// From where something is seen. A camera without a name, and no part of any file.
    View {
        p: [f64; 3], q: [f64; 4] = [0.0, 0.0, 0.0, 1.0], lens: f64 = 35.0,
        sensor: [f64; 2] = [36.0, 20.25],
    }
    /// In lux. It shines along its own -z, the way a camera looks.
    SunBody { power: Value<f64> = Value::Fixed(100_000.0), }

    Location { id: LocationId, name: String, order: Order, }
    /// `sky` is what is behind everything: `{"kind":"day"}`, or one color,
    /// `{"kind":"color","color":{"space":"srgb","v":[0.1,0.1,0.12]}}`. Anything else is a day.
    Scene {
        id: SceneId, name: String, number: String, order: Order, location: LocationId,
        length: SceneLength = SceneLength::Auto, sky: Json = empty(),
    }
    /// An entity put into a scene.
    Placement {
        id: PlacementId, entity: EntityId, order: Order, label: Option<String> = None,
        parent: Option<Parent> = None, at: At = At::default(), pinned: bool = false,
    }
    /// Another placement that this one goes along with, or a part of it.
    Parent { placement: PlacementId, part: Option<String> = None, }
    /// Where it is while nothing moves it: position, direction, size.
    At {
        p: Value<[f64; 3]> = Value::Fixed([0.0; 3]), q: Value<Turn> = Value::default(),
        s: Value<[f64; 3]> = Value::Fixed([1.0; 3]),
    }

    /// How one placement moves. Of all takes only the active one counts.
    Motion { placement: PlacementId, active: Option<TakeId> = None, takes: Vec<Take> = vec![], }
    Take {
        id: TakeId, name: String = String::new(), range: [Time; 2], layers: Vec<Layer> = vec![],
    }
    Layer {
        id: LayerId, from: String = "hand".into(), mode: String = "over".into(),
        position: Option<Position> = None, facing: Option<Facing> = None,
    }
    Position { path: Option<Path> = None, }
    Path { points: Vec<Point> = vec![], }
    /// Without a time the path only bends here.
    Point { id: PointId, name: Option<String> = None, p: [f64; 3], t: Option<Time> = None, }
    Facing { along: Option<Along> = None, }
    /// Looks where the path goes. `reach` is over how many meters that is measured.
    Along { reach: f64 = 2.5, backwards: bool = false, tilt: bool = true, }

    /// `fps` is a fraction. The timecode is a text, so that "one hour" stays that at any rate.
    Film {
        id: FilmId, name: String, order: Order, fps: [u32; 2] = [24, 1],
        size: [u32; 2] = [1920, 1080],
        start_timecode as "startTimecode": String = "00:00:00:00".into(),
        last_shot_auto as "lastShotAuto": bool = false,
        retired_numbers as "retiredNumbers": BTreeSet<String> = BTreeSet::new(),
        output: Output = Output::newest("plain"), grade: Grade = Grade::default(),
    }
    /// How light becomes colors: one of [`Output::KNOWN`]. A formula that changes gets a new
    /// version, so that a film looks the same forever.
    Output { transform: String, version: u32, }
    /// What is done to the light before that. `bright` is in stops, `contrast` turns around
    /// middle grey, `temperature` is in kelvin (more is warmer) and a `tint` above 0 is more
    /// magenta. `compress` pulls in colors that are too strong. Without it, `agx` does and the
    /// others do not.
    Grade {
        bright: f64 = 0.0, contrast: f64 = 1.0, temperature: f64 = 6500.0, tint: f64 = 0.0,
        compress: Option<bool> = None,
    }
    /// A `live` shot shows its scene. What any other kind shows is in `content`. One that is
    /// `off` is not in the film, but keeps its place among the shots.
    Shot {
        id: ShotId, order: Order, number: String, origin: Option<Origin> = None, kind: String,
        scene: Option<SceneId> = None, camera: Option<PlacementId> = None, length: Time,
        time: Vec<Span> = vec![Span { t: Some(Time::default()), ..Span::default() }],
        skip: Time = Time::default(), content: Json = empty(), name: String = String::new(),
        note: String = String::new(), off: bool = false,
    }
    /// The shot this one was copied from, or cut off from at a moment of that shot.
    Origin { shot: ShotId, at: Option<Time> = None, }
    /// From `u` of the shot on, the scene runs at `rate` (changing to `to`) from its moment `t`.
    Span {
        u: Time, len: Option<Time> = None, rate: Speed = Speed(1, 1), to: Option<Speed> = None,
        t: Option<Time> = None,
    }
}

fn empty() -> Json {
    Is::Object(Vec::new()).into()
}

impl Motion {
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

/// What an entity is made of. Its `kind`, and the `shape` in it, say which one it is.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub enum Body {
    Box(ShapeBody<BoxSize>),
    Ball(ShapeBody<BallSize>),
    Plane(ShapeBody<PlaneSize>),
    Camera(CameraBody),
    Sun(ShapeBody<SunBody>),
    /// Kept as it is.
    Other(Json),
}

impl Default for Body {
    fn default() -> Self {
        Self::Other(empty())
    }
}

impl Field for Body {
    fn read(&mut self, json: Json, _: &mut Notes) -> Result<(), Problem> {
        *self = Self::Other(json);
        Ok(())
    }
    fn write(&self) -> Json {
        match self {
            Self::Box(body) => body.write(),
            Self::Ball(body) => body.write(),
            Self::Plane(body) => body.write(),
            Self::Camera(body) => body.write(),
            Self::Sun(body) => body.write(),
            Self::Other(json) => json.clone(),
        }
    }
    #[cfg(test)]
    fn scramble(&mut self, random: &mut crate::tests::Random) {
        *self = match random.below(6) {
            0 => Self::Box(random.any()),
            1 => Self::Ball(random.any()),
            2 => Self::Plane(random.any()),
            3 => Self::Camera(random.any()),
            4 => Self::Sun(random.any()),
            _ => Self::Other(random.json()),
        };
    }
}

impl Body {
    /// Reads the body of an entity of this kind. One nobody here knows is [`Body::Other`].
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
            ("shape", Some("plane")) => Self::Plane(made(json, notes)?),
            ("camera", _) => Self::Camera(made(json, notes)?),
            ("light", Some("sun")) => Self::Sun(made(json, notes)?),
            _ => Self::Other(json),
        })
    }
}

impl Entity {
    /// Reads the body, which is possible only when the kind is known.
    pub(crate) fn read_body(&mut self, notes: &mut Notes) -> Result<(), Problem> {
        self.body = Body::made(&self.kind, self.body.write(), notes)?;
        Ok(())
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

/// A direction in space, as a quaternion x, y, z, w. Its length does not matter, but it has one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn(pub [f64; 4]);

impl Default for Turn {
    fn default() -> Self {
        Self([0.0, 0.0, 0.0, 1.0])
    }
}

impl Plain for Turn {
    const WANTED: &str = "a list of 4 numbers with a length that is neither zero nor endless";
    fn of(is: &Is) -> Option<Self> {
        let turn = <[f64; 4]>::of(is)?;
        let length: f64 = turn.iter().map(|v| v * v).sum();
        (length > 0.0 && length.is_finite()).then_some(Self(turn))
    }
    fn to(&self) -> Is {
        self.0.to()
    }
}
