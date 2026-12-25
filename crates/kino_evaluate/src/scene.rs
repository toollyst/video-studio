//! What stands in a scene, put into the words of the half that draws.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use kino_document::{
    Body, Entity, Field, Material, Names, PlacementId, Project, SceneId, Value, View,
};
use kino_frame::{
    Camera, Light, Maps, MeshKey, Moment, PaintKey, PictureKey, Place, Surface, Thing,
};
use kino_math::{Quat, Time, subtract};

use crate::color::{chosen_finish, grey, shown};
use crate::frame::Frame;
use crate::kept::Kept;
use crate::keys::value_at;
use crate::stand::{Standing, Stands};
use crate::surface::{Picture, Pictured, surface_of};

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
    /// In metres per second, along its own path.
    pub speed: f64,
    /// What its own place is in, when it goes along with something.
    pub within: Option<Frame>,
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
    Kept::default().evaluate_scene(project, scene, through, time)
}

impl Kept {
    /// See [`evaluate_scene`].
    pub fn evaluate_scene(
        &mut self,
        project: &Project,
        scene: SceneId,
        through: impl Into<Through>,
        time: Time,
    ) -> SceneMoment {
        let order = self.order(project, scene);
        let standing = Standing::new(self, project, scene, &order, time, None);
        seen_through(&standing, through.into())
    }

    /// See [`whereabouts`].
    ///
    /// # Errors
    /// The same.
    pub fn whereabouts(
        &mut self,
        project: &Project,
        id: PlacementId,
        time: Time,
    ) -> Result<Whereabouts, String> {
        self.stands(project, id, time).map(|is| is.whereabouts)
    }

    /// See [`camera_at`].
    ///
    /// # Errors
    /// The same.
    pub fn camera_at(
        &mut self,
        project: &Project,
        scene: SceneId,
        id: PlacementId,
        time: Time,
    ) -> Result<Camera, String> {
        let there = project.placements.get(&id).filter(|(at, _)| *at == scene);
        there.ok_or("this camera is not in the scene")?;
        let stands = self.stands(project, id, time)?;
        match stands.what {
            What::Camera(lens) => Ok(seen_by(lens, &stands).0),
            _ => Err("it is not a camera".into()),
        }
    }
}

/// The last two steps, for everything that stands there.
fn seen_through(standing: &Standing, through: Through) -> SceneMoment {
    let (project, scene) = (standing.project, standing.scene);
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
    for (number, id) in standing.ids().enumerate() {
        all.numbers.push(*id);
        let stands = match standing.stands(number) {
            Ok(stands) => stands,
            Err(why) => {
                all.left_out.push((*id, why));
                continue;
            }
        };
        let say = stands.say.iter().map(|why| (*id, why.clone()));
        all.left_out.extend(say);
        match stands.what {
            What::Shape(shape, surface, pictured, say) => {
                if let Some(why) = no_picture(shape, &stands.place) {
                    // What keys make so small for a while is as somebody wants it.
                    if stands.seen && !stands.sized {
                        all.left_out.push((*id, why.into()));
                    }
                    continue;
                }
                if let Some((why, instead)) = say.filter(|(_, instead)| stands.seen || !instead) {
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
                    seen: stands.seen,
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
    Kept::default().camera_at(project, scene, id, time)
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
        Shape::Plane([x, z]) => [x, 0.0, z],
    };
    let columns = place.turn.columns();
    if !size.iter().chain(columns.as_flattened()).all(|x| fits(*x)) {
        return Some("it is too large to be drawn");
    }
    // As flat as a photo it can be seen, and as thin as a line it cannot.
    let none = |axis: &usize| size[*axis] as f32 <= 0.0 || columns[*axis] == [0.0; 3];
    let flat = (0..3).filter(none).count() > 1;
    flat.then_some("it has no size in two directions")
}

/// Where the placement `id` is at `time`.
///
/// # Errors
/// When there is none, or it cannot be calculated yet. The text says why.
pub fn whereabouts(project: &Project, id: PlacementId, time: Time) -> Result<Whereabouts, String> {
    Kept::default().whereabouts(project, id, time)
}

/// These kinds have no shape of their own, so a box would say something wrong.
const NOTHING_TO_SEE: [&str; 5] = ["camera", "light", "sound", "group", "point"];

pub(crate) enum What {
    /// And what is not as it should be, with whether it only stands for something of which nobody
    /// knows yet how it looks.
    Shape(Shape, Surface, Option<Pictured>, Option<(String, bool)>),
    Camera(Camera),
    /// How bright, in lux.
    Sun(f64),
}

/// Whether the measures of a shape, a lens or a light are written down as they are.
pub(crate) fn measured(body: &Body) -> bool {
    match body {
        Body::Box(body) => body.params.size.fixed().is_some(),
        Body::Ball(body) => body.params.radius.fixed().is_some(),
        Body::Plane(body) => body.params.size.fixed().is_some(),
        Body::Camera(body) => body.lens.fixed().is_some(),
        Body::Sun(body) => body.params.power.fixed().is_some(),
        _ => true,
    }
}

/// The keys of all shapes that the entities of a project have now.
#[must_use]
pub fn shapes_in(project: &Project) -> BTreeSet<MeshKey> {
    let all = project.entities.values();
    let what = |is: &Entity| what(is, &is.body, &is.materials, Time::default());
    kino_math::set(all.filter_map(|entity| match what(entity) {
        Ok(What::Shape(shape, ..)) => Some(shape.key()),
        _ => None,
    }))
}

/// What an entity is at `time` with this body and these materials.
pub(crate) fn what(
    entity: &Entity,
    body: &Body,
    materials: &Names<Material>,
    time: Time,
) -> Result<What, String> {
    // What goes below 0 between two keys is gone for a while.
    let some = |x: f64| x.max(0.0);
    let shape = |shape| {
        let (surface, is_read, pictured) = surface_of(materials, time);
        let say = (!is_read).then(|| ("its color cannot be read, so it is grey".into(), false));
        What::Shape(shape, surface, pictured, say)
    };
    Ok(match body {
        Body::Box(body) => shape(Shape::Block(
            now(&body.params.size, "shape", time)?.map(some),
        )),
        Body::Ball(body) => shape(Shape::Ball(some(now(&body.params.radius, "shape", time)?))),
        Body::Plane(body) => shape(Shape::Plane(
            now(&body.params.size, "shape", time)?.map(some),
        )),
        Body::Camera(body) => What::Camera(Camera {
            focal_mm: now(&body.lens, "lens", time)?,
            sensor_mm: body.sensor,
            ..Camera::default()
        }),
        Body::Sun(body) => What::Sun(now(&body.params.power, "brightness", time)?),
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

pub(crate) fn fixed<'a, T>(value: &'a Value<T>, name: &str) -> Result<&'a T, String> {
    value.fixed().ok_or_else(|| not_yet(name))
}

pub(crate) fn now<T: Field + Default + Clone>(
    value: &Value<T>,
    name: &str,
    time: Time,
) -> Result<T, String> {
    value_at(value, time).ok_or_else(|| not_yet(name))
}

fn not_yet(name: &str) -> String {
    format!("its {name} changes with time or is calculated, which is not done yet")
}
