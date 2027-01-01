//! What an entity can say besides its shape: its parts, what was done to it, how its surface
//! looks and where it came from. Most of it is only kept so far.
//!
//! Assets are named by their hash, and an empty text is none. As in `scene_records.rs`, kinds of
//! something are texts, and one that nobody here knows is kept.

use std::collections::BTreeMap;

use kino_math::Time;

use crate::field::{Field, Plain, called, record};
use crate::id::{
    CodeId, DrawingId, EditId, EntityId, KnobId, MaskId, MaterialLayerId, PlacementId, PlateId,
    ResultId, SceneId, ShotId,
};
use crate::json::{Is, Json};
use crate::kept::Kept;
use crate::openpbr::Property;
use crate::records::{Body, CameraBody, Entity, Turn, empty};
use crate::scene_records::{Override, Surface, Target};
use crate::value::Value;

type Any = Value<Json>;

record! {
    /// A piece of an entity, found by its short name there. `kind` says what it is: one of
    /// [`Part::BODIES`], which have a `body`, a `part` that only holds others, or a `bone`, `slot`,
    /// `expression` or `control`. It is where `at` says, seen from its `parent` or else from the
    /// entity. One that is not `on` is as if it was not there. A shape looks as the material with
    /// this name says. `size` is in meters.
    Part {
        name: String = String::new(), kind: String = "part".into(), parent: Option<String> = None,
        at: PartAt = PartAt::default(), on: bool = true, material: String = Part::MAIN.into(),
        body: Body = Body::default(), size: Option<[f64; 3]> = None => asleep,
    }
    /// Where a part is: its place in meters, how it is turned, and how many times as large.
    PartAt { p: [f64; 3] = [0.0; 3], q: Turn = Turn::default(), s: [f64; 3] = [1.0; 3], }
    /// One thing that was done to an entity. `slot` is one of [`SLOTS`], and `map` an asset that
    /// says which point became which.
    Edit {
        id: EditId, name: String = String::new(), slot: String, op: String = String::new(),
        op_version as "opVersion": i64 = 1, value: Json = empty(), seed: i64 = 0,
        target: Option<Pick> = None, on: bool = true, weight: Value<f64> = Value::Fixed(1.0),
        scope: Option<Scope> = None, map: String = String::new(),
    }
    /// The places that something is about: the rule that chose them, and where they were. What is
    /// not found any more is `lost`, and stays.
    Pick { rule: Json = empty(), spots: Vec<Spot> = vec![], lost: bool = false, }
    Spot { at: Surface, lost: bool = false, }
    /// Where and when an edit counts. `in` and `out` are how long it takes to come and go.
    Scope {
        shot: Option<ShotId> = None, scene: Option<SceneId> = None,
        placement: Option<PlacementId> = None, variant: BTreeMap<String, String> = BTreeMap::new(),
        at: Option<Time> = None, r#in as "in": Time = Time::default(), out: Time = Time::default(),
    }
    /// The versions of an entity. A set beats what the entity itself says, and `overrides` of a
    /// placement beat a set. Among sets, the one with the later axis in `axes` wins, then the one
    /// with more axes, then the last one. In USD the first one wins, so that has to be turned
    /// around on the way.
    Variants { axes: Vec<Axis> = vec![], sets: Vec<VariantSet> = vec![], }
    Axis { name: String, values: Vec<String> = vec![], }
    VariantSet {
        when: BTreeMap<String, String> = BTreeMap::new(), changes: Vec<Override> = vec![],
    }
    /// Another entity that goes with this one, such as a coat.
    Wearing { slot: String, entity: EntityId, order: i64 = 0, release: Option<i64> = None, }
    /// What is shown while the real thing is not ready.
    Standin { build: String = String::new(), color: Option<Json> = None, }
    /// `mass` is in kilograms.
    Physics {
        mass: Option<Value<f64>> = None, friction: Option<Value<f64>> = None,
        bounce: Option<Value<f64>> = None,
    }
    /// Where it came from. `license` is a name or an expression of SPDX, but any text is kept.
    /// `date` is when it was received, and `from` says of which project or library it is. `made`
    /// says who did: `human`, `mixed`, `ai` or `unknown`. `notice` is the text of the copyright, and `changed` whether
    /// it is not as it was received.
    CameFrom {
        by: String = String::new(), license: String = String::new(), url: String = String::new(),
        date: String = String::new(), from: String = String::new(), release: Option<i64> = None,
        made: String = "unknown".into(), notice: String = String::new() => asleep,
        changed: bool = false => asleep,
    }
    /// A program of an entity. Its text is a file of its own. `seat` is `shape`, `paint`, `push`,
    /// `move`, `step` or `sound`, and `slot` the material it paints.
    Code {
        id: CodeId, name: String = String::new(), seat: String = String::new(),
        slot: String = String::new(), lang: String = "wgsl/1".into(), knobs: Vec<Knob> = vec![],
        steps: Option<Json> = None, reads: Vec<String> = vec![], from: String = String::new(),
    }
    /// Something that can be turned in a program. `def` is what it is when nobody did.
    Knob {
        id: KnobId, name: String = String::new(), kind: String = "number".into(),
        min: Option<f64> = None, max: Option<f64> = None, unit: String = String::new(),
        def: Any, value: Option<Any> = None,
    }
    /// What the file of a program becomes while it is changed.
    CodeText { text: Option<String> = None => asleep, }

    /// How a surface looks. The names in `base` are those of [`crate::OPENPBR`], and the layers
    /// lie on top of it, the last one uppermost.
    Material {
        base: Kept<String, Any> = Kept::default(),
        layers: Vec<MaterialLayer> = vec![] => asleep,
        maps: Kept<String, Map> = Kept::default(), look: Option<DrawnLook> = None => asleep,
    }
    /// `in` is the layer that holds it, when that is a group. `blend` is `mix`, or `layer` when
    /// only the light that got through it reaches what is below.
    MaterialLayer {
        id: MaterialLayerId, name: String = String::new(), kind: String = String::new(),
        r#in as "in": Option<MaterialLayerId> = None, on: bool = true, locked: bool = false,
        weight: Value<f64> = Value::Fixed(1.0), blend: String = "mix".into(),
        values: Kept<String, Any> = Kept::default(),
        maps: Kept<String, Map> = Kept::default(), mask: Vec<LayerMask> = vec![],
        code: Option<CodeId> = None,
    }
    LayerMask {
        id: MaskId, kind: String = String::new(), r#in as "in": Option<MaskId> = None,
        on: bool = true, weight: Value<f64> = Value::Fixed(1.0), blend: String = "mix".into(),
        value: Json = empty(),
    }
    /// A picture that a value comes from, instead of what `base` says. `asset` is the SHA-256 of
    /// its file, and `name` what that was called. [`Map::WORDS`] has what `channel`, `space`,
    /// `repeat`, `lay` and `green` can be. No channel is all colors, or red for a number, and no
    /// space is what the file says. `size` is how large the picture is, where 1 is all of the
    /// shape, and it is turned by `turn` degrees around its middle and then moved. From the
    /// `sides`, it is in metres instead. `green` is where that points in a picture of normals.
    /// `way` is how the file is read: 1 as its points stand in it, 2 upright, as it says itself.
    /// It stays 1 where nothing is written, because such a picture may be turned by hand already.
    Map {
        asset: String = String::new(), name: String = String::new(), tiles: Vec<Tile> = vec![],
        uv: i64 = 0, channel: String = String::new(), space: String = String::new(),
        r#move as "move": Value<[f64; 2]> = Value::Fixed([0.0; 2]),
        size: Value<[f64; 2]> = Value::Fixed([1.0; 2]), turn: Value<f64> = Value::Fixed(0.0),
        repeat: String = "repeat".into(), lay: String = "uv".into(), green: String = "up".into(),
        way: i64 = 1,
    }
    /// `tile` is 1001 for the first one, one more to the right and ten more upwards.
    Tile { tile: i64, asset: String, }
    /// A drawn look: steps of light, and lines.
    DrawnLook {
        kind: String = String::new(), shades: Vec<Shade> = vec![], shadow: String = String::new(),
        lines: Lines = Lines::default(),
    }
    Shade { at: f64, color: Option<Json> = None, }
    Lines {
        outer: Option<DrawnLine> = None, crease: Option<DrawnLine> = None, material: Option<DrawnLine> = None,
        shadow: Option<DrawnLine> = None,
    }
    DrawnLine { width: Value<f64> = Value::Fixed(1.0), color: Option<Json> = None, taper: f64 = 0.0, }

    /// Drawings and when each is seen. `rate` is what a frame on the sheet is. Every palette has
    /// the same names of colors.
    DrawingBody {
        rate: [u32; 2] = [24, 1], drawings: Vec<Drawing> = vec![], sheet: Vec<Exposed> = vec![],
        palettes: Kept<String, BTreeMap<String, Json>> = Kept::default(),
        palette: String = String::new(),
    }
    /// One with many strokes has them in the asset.
    Drawing {
        id: DrawingId, name: String = String::new(), asset: String = String::new(),
        strokes: Vec<Stroke> = vec![],
    }
    /// The drawings one after another, each for `hold` frames, and all that `repeat` times. An
    /// empty text is nothing, and so are no drawings at all. The lines of one layer follow each
    /// other.
    Exposed {
        layer: String = String::new(), drawings: Vec<String> = vec![], hold: u32 = 1,
        repeat: u32 = 1, marks: Vec<Mark> = vec![],
    }
    /// About the frame `at` of its line on the sheet, counted from 0: `key`, `breakdown`,
    /// `inbetween` or `reverse`.
    Mark { at: i64, kind: String, }
    /// In meters around the middle of the picture, with y upwards.
    Stroke {
        layer: String = "line".into(), color: String = String::new(), width: f64 = 0.005,
        points: Vec<Dot> = vec![],
    }

    /// Something that was filmed or painted and stands behind or among what is made here.
    Plate {
        id: PlateId, name: String = String::new(), media: String = String::new(),
        r#in as "in": Time = Time::default(), rate: [u32; 2] = [24, 1],
        lens: PlateLens = PlateLens::default(), tracks: String = String::new(),
        solve: Option<Json> = None, ground: Option<Json> = None, light: Option<Json> = None,
    }
    PlateLens {
        fov: Option<f64> = None, k: Vec<f64> = vec![], found_fov as "foundFov": Option<f64> = None,
        found_k as "foundK": Vec<f64> = vec![],
    }
    /// What was calculated once and is kept: `physics`, `fire`, `crowd`, `shake`, `mouth`,
    /// `picture` or `light`. `step` is how far its samples are apart, `version` which formula
    /// made it, and `velocity` whether the asset also knows how fast things go, which slow motion
    /// needs.
    Calculated {
        id: ResultId, what: String = String::new(), owner: Target, range: [Time; 2],
        step: Option<Time> = None, inputs: Vec<Input> = vec![], version: i64 = 1, seed: i64 = 0,
        asset: String = String::new(), velocity: bool = false, keep: bool = false, stars: i64 = 0,
        fixes: Vec<Override> = vec![],
    }
    /// What it was calculated from, as it was then.
    Input { of: String, group: String = String::new(), hash: String = String::new(), }
}

impl Map {
    /// The words that some of its fields can have.
    pub const WORDS: [(&str, &[&str]); 5] = [
        ("channel", &["", "r", "g", "b", "a"]),
        ("space", &["", "srgb", "p3", "linear", "acescg", "data"]),
        ("repeat", &["repeat", "mirror", "edge"]),
        ("lay", &["uv", "sides"]),
        ("green", &["up", "down"]),
    ];

    /// Whether this is what a file can be called.
    #[must_use]
    pub fn is_asset(name: &str) -> bool {
        name.len() == 64 && name.bytes().all(|x| matches!(x, b'0'..=b'9' | b'a'..=b'f'))
    }

    /// Whether a picture can be so large, which it is divided by.
    #[must_use]
    pub fn is_size(x: f64) -> bool {
        x.is_finite() && (1.0 / x).is_finite()
    }

    /// Why it is not drawn as it is written, for the value with this name: `unknown`, `notYet`,
    /// `badValue`, or `changes`. Then only the place is the usual one.
    #[must_use]
    pub fn not_drawn(&self, name: &str) -> Option<&'static str> {
        let Some(known) = Property::named(name) else {
            return Some("unknown");
        };
        if !known.takes_picture() || !self.tiles.is_empty() {
            return Some("notYet");
        }
        let words = [
            &self.channel,
            &self.space,
            &self.repeat,
            &self.lay,
            &self.green,
        ];
        let mut words = words.into_iter().zip(Self::WORDS);
        let fine = |x: &f64| x.is_finite();
        let turned = self.turn.fixed().is_none_or(fine);
        let moved = self.r#move.fixed().is_none_or(|all| all.iter().all(fine));
        let size = self.size.fixed();
        let sized = size.is_none_or(|all| all.iter().all(|x| Self::is_size(*x)));
        if !words.all(|(is, (_, known))| known.contains(&is.as_str()))
            || !(turned && moved && sized)
        {
            return Some("badValue");
        }
        let changes =
            self.turn.fixed().is_none() || self.r#move.fixed().is_none() || size.is_none();
        changes.then_some("changes")
    }
}

/// One point of a stroke: x, y, how hard the pen pressed, the time in seconds, how far it leaned
/// to x and to y and how it was turned, in degrees. What is missing at the end is 0, and the
/// pressure 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dot(pub Vec<f64>);

impl Plain for Dot {
    called!("Dot" +);
    const WANTED: &str = "a list of 2 to 7 numbers";
    fn of(is: &Is) -> Option<Self> {
        let all = is.list()?.iter().map(|one| f64::of(&one.is));
        let all: Vec<f64> = all.collect::<Option<_>>()?;
        (2..=7).contains(&all.len()).then_some(Self(all))
    }
    fn to(&self) -> Is {
        Is::List(self.0.iter().map(Field::write).collect())
    }
}

/// The order in which edits are made, whatever the order somebody thought of them: the shape, its
/// expression, how skin bends, what corrects that, flesh, clothes, hair, and one moment alone.
pub const SLOTS: [&str; 8] = [
    "shape",
    "expression",
    "skin",
    "correct",
    "flesh",
    "wear",
    "hair",
    "moment",
];

/// So many bytes can the text of a program have.
pub const LONGEST_CODE: usize = 262_144;

/// The line on which a text gets longer than [`LONGEST_CODE`].
#[must_use]
pub fn too_long(code: &str) -> Option<u32> {
    let before = code.as_bytes().get(..LONGEST_CODE)?;
    let lines = before.iter().filter(|byte| **byte == b'\n').count() as u32;
    (code.len() > LONGEST_CODE).then_some(1 + lines)
}

impl Part {
    /// The name of the part that `body.` means where nobody says which one.
    pub const MAIN: &str = "main";
    /// The kinds that have a body which is understood here.
    pub const BODIES: [&str; 6] = ["shape", "light", "camera", "point", "group", "drawing"];
    /// The kinds that are something by themselves, of which most cannot be shown yet.
    pub const KINDS: [&str; 14] = [
        "model",
        "shape",
        "image",
        "text",
        "light",
        "camera",
        "sound",
        "group",
        "point",
        "effect",
        "drawing",
        "rig2d",
        "data",
        "character",
    ];
    /// The kinds that only hold or move others.
    pub const HOLDS: [&str; 5] = ["part", "bone", "slot", "expression", "control"];

    /// Whether it is something by itself, and not only a place that others hold on to.
    #[must_use]
    pub fn is_something(&self) -> bool {
        !Self::HOLDS.contains(&self.kind.as_str())
    }
}

impl Entity {
    /// Nothing is in it.
    pub const EMPTY: &str = "empty";

    /// Its parts that are something by themselves, `main` first and then by their names.
    pub fn bodies(&self) -> impl Iterator<Item = (&str, &Part)> {
        let main = self.parts.get_key_value(Part::MAIN).into_iter();
        let others = self.parts.iter().filter(|(name, _)| *name != Part::MAIN);
        let all = main.chain(others).filter(|(_, part)| part.is_something());
        all.map(|(name, part)| (name.as_str(), part))
    }

    /// One with only this in it.
    #[must_use]
    pub fn made_of(kind: &str, body: Body) -> Self {
        let main = Part {
            kind: kind.into(),
            body,
            ..Part::default()
        };
        let mut entity = Self::default();
        entity.parts.insert(Part::MAIN.into(), main);
        entity
    }

    /// What it is called for people: the kind of the first of those, or [`Entity::EMPTY`].
    #[must_use]
    pub fn kind(&self) -> &str {
        let first = self.bodies().next();
        first.map_or(Self::EMPTY, |(_, part)| &part.kind)
    }

    /// Whether something in it is of this kind.
    #[must_use]
    pub fn has_kind(&self, kind: &str) -> bool {
        self.bodies().any(|(_, part)| part.kind == kind)
    }

    /// The camera that it films with: the first one that is on.
    #[must_use]
    pub fn camera(&self) -> Option<(&str, &CameraBody)> {
        self.bodies().find_map(|(name, part)| match &part.body {
            Body::Camera(body) if part.on => Some((name, body)),
            _ => None,
        })
    }

    /// The scenes that are in it, each with the name of the part that says so.
    pub fn scenes(&self) -> impl Iterator<Item = (&str, SceneId)> {
        self.bodies().filter_map(|(name, part)| match &part.body {
            Body::Group(body) if part.on => Some((name, body.scene)),
            _ => None,
        })
    }

    /// The part that `body.` is about.
    #[must_use]
    pub fn main(&self) -> Option<&Part> {
        self.parts.get(Part::MAIN)
    }

    /// Whether a shape in it looks like this material.
    #[must_use]
    pub fn is_seen_as(&self, material: &str) -> bool {
        let mut all = self.parts.values();
        all.any(|part| part.material == material && part.body.origin().is_some())
    }

    /// An edit, and one before it that has to come later. Slots nobody knows can be anywhere.
    #[must_use]
    pub fn wrong_order(&self) -> Option<[&Edit; 2]> {
        let rank = |edit: &Edit| SLOTS.iter().position(|slot| *slot == edit.slot);
        let mut last: Option<(usize, &Edit)> = None;
        for edit in &self.edits {
            let Some(rank) = rank(edit) else { continue };
            match last {
                Some((before, later)) if rank < before => return Some([edit, later]),
                _ => last = Some((rank, edit)),
            }
        }
        None
    }

    /// What does nothing yet, though a field around it does something.
    pub(crate) fn asleep(&self) -> Vec<Vec<Json>> {
        let path = |names: &[&str]| -> Vec<Json> {
            let names = names.iter().map(|name| Is::Text((*name).into()));
            names.map(Json::from).collect()
        };
        let mut all = Vec::new();
        for (name, part) in self.parts.iter() {
            if !part.is_something() && part.kind != "part" {
                all.push(path(&["parts", name, "kind"]));
            }
            let unread = matches!(part.body, Body::Drawing(_) | Body::Other(_));
            if unread && part.body.write() != empty() {
                all.push(path(&["parts", name, "body"]));
            }
        }
        for (slot, material) in self.materials.iter() {
            for (name, value) in &material.base {
                let drawn = Property::named(name).is_some_and(|known| known.drawn);
                let counts = match value {
                    Value::Fixed(_) => true,
                    Value::Keys(_) => self.is_seen_as(slot),
                    _ => false,
                };
                if !drawn || !counts {
                    all.push(path(&["materials", slot, "base", name]));
                }
            }
            for (name, map) in &material.maps {
                if map.not_drawn(name).is_some() {
                    all.push(path(&["materials", slot, "maps", name]));
                }
            }
        }
        all
    }
}
