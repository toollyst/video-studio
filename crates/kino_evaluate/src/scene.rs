//! What stands in a scene, put into the words of the half that draws.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kino_document::{
    Along, Body, Calc, Entity, Motion, Place as At, Placement, PlacementId, Project, SceneId, Turn,
    Value, View,
};
use kino_frame::{
    Camera, Light, Maps, MeshKey, Moment, PaintKey, PictureKey, Place, Surface, Thing,
};
use kino_math::{Mat3, Quat, Time, subtract, unit};

use crate::color::{chosen_finish, grey, shown};
use crate::facing::{self, Axes, apply};
use crate::path::Path;
use crate::surface::{Picture, Pictured, surface_of};
use crate::way::{by_hand, is_whole, walk};

/// A scene at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneMoment {
    /// What is to be drawn. Of the lights it has only the sun, when one stands in the scene.
    pub moment: Moment,
    /// The one color behind everything, as a screen shows it, when the scene has that instead of
    /// a sky.
    pub sky: Option<[f32; 3]>,
    /// Which placement the number of a thing stands for: all of the scene, by id.
    pub numbers: Vec<PlacementId>,
    /// The shapes behind the keys of the things.
    pub shapes: BTreeMap<MeshKey, Shape>,
    /// The pictures behind those.
    pub pictures: BTreeMap<PictureKey, Picture>,
    /// From where it is seen. `None` when there is no such camera.
    pub camera: Option<View>,
    /// What is not in the moment as it should be, and why. A view that cannot be used has the
    /// id that is all zeros.
    pub left_out: Vec<(PlacementId, String)>,
    /// The middle of every grey box that stands for something of those.
    pub boxes: BTreeMap<PlacementId, [f64; 3]>,
}

impl SceneMoment {
    /// Notes which files the pictures are.
    pub(crate) fn need(&mut self, Pictured { maps, files, .. }: Pictured) -> Arc<Maps> {
        let files = files.into_iter().map(|file| (file.key(), file));
        self.pictures.extend(files);
        maps
    }
}

/// What a scene is seen through.
#[derive(Clone, Debug, PartialEq)]
pub enum Through {
    /// One of its placements. Without one that can be used, it is the usual camera at the
    /// origin.
    Camera(Option<PlacementId>),
    /// Nothing that stands there.
    View(View),
}

impl From<View> for Through {
    fn from(view: View) -> Self {
        Self::View(view)
    }
}

impl From<Option<PlacementId>> for Through {
    fn from(camera: Option<PlacementId>) -> Self {
        Self::Camera(camera)
    }
}

/// A shape by its measures, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Width, height and depth.
    Block([f64; 3]),
    /// The radius.
    Ball(f64),
    /// Along x and z.
    Plane([f64; 2]),
}

impl Shape {
    /// The same for the same shape, and another one as soon as a measure changes.
    pub(crate) fn key(self) -> MeshKey {
        let (kind, [a, b, c]) = match self {
            Self::Block(size) => (1, size),
            Self::Ball(radius) => (2, [radius, 0.0, 0.0]),
            Self::Plane([x, z]) => (3, [x, z, 0.0]),
        };
        // FNV-1a.
        let parts = [kind, a.to_bits(), b.to_bits(), c.to_bits()];
        let bytes = parts.into_iter().flat_map(u64::to_le_bytes);
        MeshKey(bytes.fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
            (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        }))
    }
}

/// Where one placement is at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whereabouts {
    /// In metres.
    pub p: [f64; 3],
    /// Which way its front looks, with length 1.
    pub facing: [f64; 3],
    /// In metres per second.
    pub speed: f64,
}

/// Everything in `scene` at `time`, as seen through the placement or view `through`.
///
/// Whatever is made by chance here may follow from the scene and its time, and never from the
/// shot: a shot that is cut in two shows the same pictures.
#[must_use]
pub fn evaluate_scene(
    project: &Project,
    scene: SceneId,
    through: impl Into<Through>,
    time: Time,
) -> SceneMoment {
    seen_through(project, scene, through.into(), time)
}

fn seen_through(project: &Project, scene: SceneId, through: Through, time: Time) -> SceneMoment {
    let (camera, view) = match through {
        Through::Camera(camera) => (camera, None),
        Through::View(view) => (None, Some(view)),
    };
    let sky = project.scenes.get(&scene).map(|scene| &scene.sky);
    let sky = sky.filter(|sky| sky.kind.as_deref() == Some("color"));
    let mut all = SceneMoment {
        sky: sky.map(|sky| shown(sky.color.as_ref()).unwrap_or_else(|_| grey())),
        ..SceneMoment::default()
    };
    // Whoever looks at a shot takes the one of its film instead.
    all.moment.finish = chosen_finish(project, None);
    let mut found = false;
    let placements = project
        .placements
        .iter()
        .filter(|(_, (at, _))| *at == scene);
    for (number, (id, (_, placement))) in placements.enumerate() {
        all.numbers.push(*id);
        let stands = match stands(project, scene, placement, time) {
            Ok(stands) => stands,
            Err(why) => {
                all.left_out.push((*id, why));
                continue;
            }
        };
        if let Some(why) = &stands.held {
            all.left_out.push((*id, why.clone()));
        }
        match stands.what {
            What::Shape(shape, surface, pictured, say) => {
                if let Some(why) = no_picture(shape, &stands.place) {
                    all.left_out.push((*id, why.into()));
                    continue;
                }
                if let Some((why, instead)) = say {
                    all.left_out.push((*id, why));
                    if instead {
                        all.boxes.insert(*id, stands.place.at);
                    }
                }
                all.shapes.insert(shape.key(), shape);
                let maps = pictured.map(|pictured| all.need(pictured));
                all.moment.things.push(Thing {
                    number: number as u32,
                    mesh: shape.key(),
                    place: stands.place,
                    surface,
                    maps,
                    paint: PaintKey::default(),
                    seen: true,
                });
            }
            What::Camera(lens) if camera == Some(*id) => {
                (all.moment.camera, all.camera) = seen_by(lens, &stands);
                found = true;
            }
            What::Camera(_) => {}
            What::Sun(_) if !all.moment.lights.is_empty() => {
                all.left_out
                    .push((*id, "only one sun is drawn so far".into()));
            }
            What::Sun(lux) => all.moment.lights.push(Light::Sun {
                toward: stands.whereabouts.facing.map(|x| -x as f32),
                lux: lux.clamp(-1e18, 1e18) as f32,
                color: [1.0; 3],
            }),
        }
    }
    if let Some(id) = camera.filter(|_| !found)
        && !all.left_out.iter().any(|(left, _)| *left == id)
    {
        all.left_out
            .push((id, "it is not a camera in this scene".into()));
    }
    if let Some(view) = view {
        match camera_of(&view) {
            Some(camera) => (all.moment.camera, all.camera) = (camera, Some(view)),
            None => {
                let why = "this view has no direction, or no lens";
                all.left_out.push((PlacementId::default(), why.into()));
            }
        }
    }
    let from = all.moment.camera.place.at;
    let (numbers, left_out, boxes) = (&all.numbers, &mut all.left_out, &mut all.boxes);
    all.moment.things.retain(|thing| {
        let near = subtract(thing.place.at, from).iter().all(|x| fits(*x));
        if !near {
            let id = numbers[thing.number as usize];
            boxes.remove(&id);
            left_out.push((id, "it is too far away to be drawn".into()));
        }
        near
    });
    all
}

/// A camera where it stands, and the same as a view.
fn seen_by(lens: Camera, stands: &Stands) -> (Camera, Option<View>) {
    let place = stands.place;
    let view = View {
        p: place.at,
        q: stands.q,
        lens: lens.focal_mm,
        sensor: lens.sensor_mm,
        ..View::default()
    };
    (Camera { place, ..lens }, Some(view))
}

/// A camera of `scene` at `time`, without the rest of the scene.
///
/// # Errors
/// When it is not there, or not a camera, or cannot be calculated yet. The text says why.
pub fn camera_at(
    project: &Project,
    scene: SceneId,
    id: PlacementId,
    time: Time,
) -> Result<Camera, String> {
    let placement = project.placements.get(&id).filter(|(at, _)| *at == scene);
    let (_, placement) = placement.ok_or("this camera is not in the scene")?;
    let stands = stands(project, scene, placement, time)?;
    match stands.what {
        What::Camera(lens) => Ok(seen_by(lens, &stands).0),
        _ => Err("it is not a camera".into()),
    }
}

/// The camera that sees what this view does. `None` when it has no direction or no lens.
#[must_use]
pub fn camera_of(view: &View) -> Option<Camera> {
    let place = Place {
        at: view.p,
        turn: Quat(view.q).to_mat3()?,
    };
    let camera = Camera {
        place,
        focal_mm: view.lens,
        sensor_mm: view.sensor,
        ..Camera::default()
    };
    camera.axes().map(|_| camera)
}

/// Whether the card can still calculate with it. Its numbers end at 3.4e38.
fn fits(x: f64) -> bool {
    x.abs() < 1e38
}

/// Why nothing would be seen of a shape, though all of it can be calculated.
fn no_picture(shape: Shape, place: &Place) -> Option<&'static str> {
    let size = match shape {
        Shape::Block(size) => size,
        Shape::Ball(radius) => [radius; 3],
        Shape::Plane([x, z]) => [x, 1.0, z],
    };
    let columns = place.turn.columns();
    if !size.iter().chain(columns.as_flattened()).all(|x| fits(*x)) {
        return Some("it is too large to be drawn");
    }
    let flat = size.iter().any(|x| *x as f32 <= 0.0) || place.turn.determinant() == 0.0;
    flat.then_some("it has no thickness in one direction")
}

/// Where the placement `id` is at `time`.
///
/// # Errors
/// When there is none, or it cannot be calculated yet. The text says why.
pub fn whereabouts(project: &Project, id: PlacementId, time: Time) -> Result<Whereabouts, String> {
    let (scene, placement) = project.placements.get(&id).ok_or("it is not there")?;
    Ok(stands(project, *scene, placement, time)?.whereabouts)
}

/// Where a placement is and how it is turned. `None` when nobody can say.
pub(crate) fn stands_at(
    project: &Project,
    id: PlacementId,
    time: Time,
) -> Option<([f64; 3], [f64; 4])> {
    let (scene, placement) = project.placements.get(&id)?;
    let stands = stands(project, *scene, placement, time).ok()?;
    Some((stands.whereabouts.p, stands.q))
}

/// These kinds have no shape of their own, so a box would say something wrong.
const NOTHING_TO_SEE: [&str; 5] = ["camera", "light", "sound", "group", "point"];

/// One placement at one moment.
struct Stands {
    what: What,
    place: Place,
    /// How it is turned, to the last digit of what stands in the file when nothing turns it.
    q: [f64; 4],
    whereabouts: Whereabouts,
    /// Why it stands still, when it would move.
    held: Option<String>,
}

pub(crate) enum What {
    /// And what is not as it should be, with whether it only stands for something of which nobody
    /// knows yet how it looks.
    Shape(Shape, Surface, Option<Pictured>, Option<(String, bool)>),
    Camera(Camera),
    /// How bright, in lux.
    Sun(f64),
}

fn stands(
    project: &Project,
    scene: SceneId,
    placement: &Placement,
    time: Time,
) -> Result<Stands, String> {
    let stops = |at| project.stops(at).map(|broken| broken.say.clone());
    if let Some(why) = stops(At::Placement(scene, placement.id)) {
        return Err(why);
    }
    let entity = project.entities.get(&placement.entity);
    let entity = entity.ok_or("its entity is not there")?;
    if let Some(parent) = &placement.parent {
        let why = stops(At::Placement(scene, parent.placement));
        let why = why.unwrap_or_else(|| "which is not calculated yet".into());
        return Err(format!("it goes along with something else, {why}"));
    }
    let what = what(entity)?;
    let is_shape = matches!(what, What::Shape(..));
    // A camera always looks along its own -z, and light goes along it.
    let front = if is_shape {
        unit(entity.forward).unwrap_or([0.0, 0.0, 1.0])
    } else {
        [0.0, 0.0, -1.0]
    };
    let Turn(q) = *fixed(&placement.at.q, "direction")?;
    let still = Quat(q).to_axes().ok_or("its direction is none")?;

    let held = stops(At::Motion(scene, placement.id));
    let motion = project.motions.get(&(scene, placement.id));
    let motion = motion.filter(|_| held.is_none());
    let moves = motion.map_or(Ok(None), |motion| {
        moves(&project.settings.calc, motion, time)
    })?;
    let (p, turn, speed) = match moves {
        Some(moves) => (
            moves.path.place(moves.s),
            moves.turn(front, &still),
            moves.speed,
        ),
        None => (*fixed(&placement.at.p, "position")?, still, 0.0),
    };

    let turned = Some(turn).filter(|turn| *turn != still);
    let q = turned
        .and_then(Quat::from_axes)
        .map_or(q, |turned| turned.0);

    let size = fixed(&placement.at.s, "size")?.map(|x| x * entity.scale);
    let size = if is_shape { size } else { [1.0; 3] };
    let axes: Axes = [0, 1, 2].map(|i| turn[i].map(|x| x * size[i]));
    let place = Place {
        at: subtract(p, apply(&axes, entity.pivot)),
        turn: Mat3(axes.map(|axis| axis.map(|x| x as f32))),
    };
    let facing = apply(&turn, front);
    let numbers = p.iter().chain(&place.at).chain(&facing).chain([&speed]);
    let sizes = place.turn.0.as_flattened();
    if !(numbers.into_iter().all(|x| x.is_finite()) && sizes.iter().all(|x| x.is_finite())) {
        return Err("a number in it is too large".into());
    }
    if let What::Camera(lens) = what
        && (Camera { place, ..lens }).axes().is_none()
    {
        return Err("its lens or its sensor has no size".into());
    }
    Ok(Stands {
        what,
        place,
        q,
        whereabouts: Whereabouts { p, facing, speed },
        held,
    })
}

/// The keys of all shapes that the entities of a project have now.
#[must_use]
pub fn shapes_in(project: &Project) -> BTreeSet<MeshKey> {
    let all = project.entities.values();
    kino_math::set(all.filter_map(|entity| match what(entity) {
        Ok(What::Shape(shape, ..)) => Some(shape.key()),
        _ => None,
    }))
}

pub(crate) fn what(entity: &Entity) -> Result<What, String> {
    let shape = |shape| {
        let (surface, is_read, pictured) = surface_of(entity);
        let say = (!is_read).then(|| ("its color cannot be read, so it is grey".into(), false));
        What::Shape(shape, surface, pictured, say)
    };
    Ok(match &entity.body {
        Body::Box(body) => shape(Shape::Block(*fixed(&body.params.size, "shape")?)),
        Body::Ball(body) => shape(Shape::Ball(*fixed(&body.params.radius, "shape")?)),
        Body::Plane(body) => shape(Shape::Plane(*fixed(&body.params.size, "shape")?)),
        Body::Camera(body) => What::Camera(Camera {
            focal_mm: *fixed(&body.lens, "lens")?,
            sensor_mm: body.sensor,
            ..Camera::default()
        }),
        Body::Sun(body) => What::Sun(*fixed(&body.params.power, "brightness")?),
        Body::Drawing(_) | Body::Other(_) => {
            let kind = &entity.kind;
            if NOTHING_TO_SEE.contains(&kind.as_str()) {
                return Err(format!("a \"{kind}\" of this sort cannot be shown yet"));
            }
            let why = match Entity::KINDS.contains(&kind.as_str()) {
                true => format!("a \"{kind}\" cannot be shown yet, so it is a grey box"),
                false => format!("\"{kind}\" is not known here, so it is a grey box"),
            };
            What::Shape(
                Shape::Block([1.0; 3]),
                Surface::default(),
                None,
                Some((why, true)),
            )
        }
    })
}

fn fixed<'a, T>(value: &'a Value<T>, name: &str) -> Result<&'a T, String> {
    let why = || format!("its {name} changes with time or is calculated, which is not done yet");
    value.fixed().ok_or_else(why)
}

/// How far something has come on its path.
struct Moves<'a> {
    path: Path,
    s: f64,
    speed: f64,
    /// Nothing before the path begins. Then it is still turned as it stands.
    along: Option<&'a Along>,
}

/// `None` when nothing moves it: a path without any moment does not.
fn moves<'a>(calc: &Calc, motion: &'a Motion, time: Time) -> Result<Option<Moves<'a>>, String> {
    let Some((layer, points)) = by_hand(motion).filter(|(_, all)| !all.is_empty()) else {
        return Ok(None);
    };
    is_whole(layer)?;
    let Some((_, path, (s, speed))) = walk(calc, points, time) else {
        return Ok(None);
    };
    let first = points.iter().find_map(|point| point.t);
    let along = layer.facing.as_ref().and_then(|f| f.along.as_ref());
    let along = along.filter(|_| first <= Some(time));
    Ok(Some(Moves {
        path,
        s,
        speed,
        along,
    }))
}

impl Moves<'_> {
    /// How it is turned: along the path when it is told to, and otherwise as it stands.
    fn turn(&self, front: [f64; 3], still: &Axes) -> Axes {
        let along = self.along.filter(|_| self.path.length() > 0.0);
        let way = along.and_then(|along| facing::way(&self.path, self.s, along));
        way.map_or(*still, |way| facing::turn(front, way, still))
    }
}
