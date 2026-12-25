//! What stands in a scene, put into the words of the half that draws.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use kino_document::{
    Body, Entity, Field, Material, Names, PlacementId, Project, SceneId, Value, View,
};
use kino_frame::{
    Camera, Light, Maps, MeshKey, Moment, PaintKey, PictureKey, Place, Surface, Thing,
};
use kino_math::{Quat, Time, subtract};

use crate::color::{chosen_finish, grey, shown as shown_color};
use crate::frame::Frame;
use crate::kept::Kept;
use crate::keys::value_at;
use crate::stand::{Standing, Stands};
use crate::still::Stills;
use crate::surface::{Picture, Pictured, surface_of};

/// A scene at one moment. Two are the same, and are written the same, when they show the same,
/// whatever of it stands still.
#[derive(Clone, Default)]
pub struct SceneMoment {
    /// What is to be drawn. Of the lights it has only the sun, when one stands in the scene.
    pub moment: Moment,
    /// The one color behind everything, as a screen shows it, when the scene has that instead of
    /// a sky.
    pub sky: Option<[f32; 3]>,
    /// Which placement the number of a thing stands for: all of the scene, by id. As long as no
    /// other ones stand there it is the same `Arc`.
    pub numbers: Arc<Vec<PlacementId>>,
    /// The shapes behind the keys of the things that may be different at another moment.
    pub shapes: BTreeMap<MeshKey, Shape>,
    /// The pictures behind those.
    pub pictures: BTreeMap<PictureKey, Picture>,
    /// The same for those that stand still, see [`Moment::still`].
    pub still: Arc<StillNeeds>,
    /// From where it is seen. `None` when there is no such camera.
    pub camera: Option<View>,
    /// What is not in the moment as it should be, and why. A view that cannot be used has the
    /// id that is all zeros.
    pub left_out: Vec<(PlacementId, String)>,
    /// The middle of every grey box that stands for something of those.
    pub boxes: BTreeMap<PlacementId, [f64; 3]>,
}

/// The shapes and the pictures behind the keys of some things.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(missing_docs)]
pub struct StillNeeds {
    pub shapes: BTreeMap<MeshKey, Shape>,
    pub pictures: BTreeMap<PictureKey, Picture>,
}

impl SceneMoment {
    /// Notes which files the pictures are.
    pub(crate) fn need(&mut self, Pictured { maps, files, .. }: Pictured) -> Arc<Maps> {
        let files = files.into_iter().map(|file| (file.key(), file));
        self.pictures.extend(files);
        maps
    }

    /// The shape behind the key of a thing.
    #[must_use]
    pub fn shape(&self, key: MeshKey) -> Option<&Shape> {
        let here = self.shapes.get(&key);
        here.or_else(|| self.still.shapes.get(&key))
    }

    /// The shapes behind the keys of all things, each once.
    pub fn all_shapes(&self) -> impl Iterator<Item = (&MeshKey, &Shape)> {
        let still = self.still.shapes.iter();
        let more = still.filter(|(key, _)| !self.shapes.contains_key(key));
        self.shapes.iter().chain(more)
    }

    /// The pictures behind those, each once.
    pub fn all_pictures(&self) -> impl Iterator<Item = &Picture> {
        let still = self.still.pictures.iter();
        let more = still.filter(|(key, _)| !self.pictures.contains_key(key));
        self.pictures.iter().chain(more).map(|(_, file)| file)
    }
}

impl fmt::Debug for SceneMoment {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Whoever adds a field has to say here what it looks like.
        let Self {
            moment,
            sky,
            numbers,
            shapes: _,
            pictures: _,
            still: _,
            camera,
            left_out,
            boxes,
        } = self;
        let pictures = self.all_pictures().map(|file| (file.key(), file));
        f.debug_struct("SceneMoment")
            .field("moment", moment)
            .field("sky", sky)
            .field("numbers", numbers)
            .field("shapes", &kino_math::map(self.all_shapes()))
            .field("pictures", &kino_math::map(pictures))
            .field("camera", camera)
            .field("left_out", left_out)
            .field("boxes", boxes)
            .finish()
    }
}

impl PartialEq for SceneMoment {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            moment,
            sky,
            numbers,
            shapes: _,
            pictures: _,
            still: _,
            camera,
            left_out,
            boxes,
        } = self;
        let pictures = |of: &Self| kino_math::set(of.all_pictures().map(Picture::key));
        *moment == other.moment
            && *sky == other.sky
            && *numbers == other.numbers
            && kino_math::map(self.all_shapes()) == kino_math::map(other.all_shapes())
            && pictures(self) == pictures(other)
            && *camera == other.camera
            && *left_out == other.left_out
            && *boxes == other.boxes
    }
}

/// What there is to see of one placement.
#[derive(Clone)]
pub(crate) struct Shown {
    /// What is not as it should be.
    say: Vec<String>,
    is: Shows,
}

#[derive(Clone)]
enum Shows {
    Nothing,
    /// With what is behind its keys, and whether it only stands for something else. The number
    /// is not known yet.
    Thing(Thing, Shape, Vec<Picture>, bool),
    Camera(Camera, Option<View>),
    Sun(Light),
}

/// What some placements give to a moment.
#[derive(Default)]
pub(crate) struct Seen {
    pub things: Vec<Thing>,
    pub needs: StillNeeds,
    left_out: Vec<(PlacementId, String)>,
    boxes: BTreeMap<PlacementId, [f64; 3]>,
    /// Only the first of all counts.
    suns: Vec<(PlacementId, Light)>,
}

impl Seen {
    pub fn add(&mut self, number: usize, id: PlacementId, Shown { say, is }: Shown) {
        self.left_out.extend(say.into_iter().map(|why| (id, why)));
        match is {
            Shows::Thing(thing, shape, files, stands_for) => {
                if stands_for {
                    self.boxes.insert(id, thing.place.at);
                }
                self.needs.shapes.insert(thing.mesh, shape);
                let files = files.into_iter().map(|file| (file.key(), file));
                self.needs.pictures.extend(files);
                let number = number as u32;
                self.things.push(Thing { number, ..thing });
            }
            Shows::Sun(sun) => self.suns.push((id, sun)),
            Shows::Nothing | Shows::Camera(..) => {}
        }
    }

    /// What there was of those that still stand as they did. `now` gives the numbers of those.
    pub fn take_over(&mut self, was: &Stills, now: impl Fn(PlacementId) -> Option<usize>) {
        for thing in was.things.iter() {
            let Some(number) = now(was.numbers[thing.number as usize]) else {
                continue;
            };
            let shape = was.needs.shapes.get(&thing.mesh);
            let shape = shape.map(|shape| (thing.mesh, *shape));
            self.needs.shapes.extend(shape);
            let files = thing.maps.iter().flat_map(|maps| &maps.pictures);
            let files = files.filter_map(|(key, _)| was.needs.pictures.get_key_value(key));
            let files = files.map(|(key, file)| (*key, file.clone()));
            self.needs.pictures.extend(files);
            let (number, thing) = (number as u32, thing.clone());
            self.things.push(Thing { number, ..thing });
        }
        let stays = |id: PlacementId| now(id).is_some();
        let (said, boxes, suns) = (&was.seen.left_out, &was.seen.boxes, &was.seen.suns);
        let said = said.iter().filter(|(id, _)| stays(*id));
        self.left_out.extend(said.cloned());
        let boxes = boxes.iter().filter(|(id, _)| stays(**id));
        self.boxes.extend(boxes.map(|(id, at)| (*id, *at)));
        self.suns.extend(suns.iter().filter(|(id, _)| stays(*id)));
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
        let stills = self.stills(project, scene);
        let standing = Standing::with(self, project, scene, &stills, time);
        seen_through(&standing, &stills, through.into())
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

/// The last two steps, for one of those that a part calculates.
pub(crate) fn shown(standing: &Standing, at: usize) -> Shown {
    let stands = match standing.stands(at) {
        Ok(stands) => stands,
        Err(why) => {
            let (say, is) = (vec![why], Shows::Nothing);
            return Shown { say, is };
        }
    };
    let mut say = stands.say.clone();
    let is = match stands.what {
        What::Shape(shape, surface, pictured, instead) => {
            if let Some(why) = no_picture(shape, &stands.place) {
                // What keys make so small for a while is as somebody wants it.
                say.extend((stands.seen && !stands.sized).then(|| why.into()));
                let is = Shows::Nothing;
                return Shown { say, is };
            }
            let instead = instead.filter(|(_, stands_for)| stands.seen || !stands_for);
            let stands_for = instead.as_ref().is_some_and(|(_, stands_for)| *stands_for);
            say.extend(instead.map(|(why, _)| why));
            let (maps, files) = pictured.map(|is| (is.maps, is.files)).unzip();
            let thing = Thing {
                number: 0,
                mesh: shape.key(),
                place: stands.place,
                surface,
                maps,
                paint: PaintKey::default(),
                seen: stands.seen,
            };
            Shows::Thing(thing, shape, files.unwrap_or_default(), stands_for)
        }
        What::Camera(lens) => {
            let (camera, view) = seen_by(lens, &stands);
            Shows::Camera(camera, view)
        }
        What::Sun(lux) => Shows::Sun(Light::Sun {
            toward: stands.whereabouts.facing.map(|x| -x as f32),
            lux: lux.clamp(-1e18, 1e18) as f32,
            color: [1.0; 3],
        }),
    };
    Shown { say, is }
}

/// Everything that moves, put together with what stands still.
fn seen_through(standing: &Standing, stills: &Stills, through: Through) -> SceneMoment {
    let (project, scene) = (standing.project, standing.scene);
    let (camera, view) = match through {
        Through::Camera(camera) => (camera, None),
        Through::View(view) => (None, Some(view)),
    };
    let sky = project.scenes.get(&scene).map(|scene| &scene.sky);
    let sky = sky.filter(|sky| sky.kind.as_deref() == Some("color"));
    let mut all = SceneMoment {
        sky: sky.map(|sky| shown_color(sky.color.as_ref()).unwrap_or_else(|_| grey())),
        numbers: Arc::clone(&stills.numbers),
        still: Arc::clone(&stills.needs),
        ..SceneMoment::default()
    };
    // Whoever looks at a shot takes the one of its film instead.
    all.moment.finish = chosen_finish(project, None);
    all.moment.still = Arc::clone(&stills.things);
    // A camera never counts as standing still.
    let mut seen_from = None;
    let mut seen = Seen::default();
    for (at, (number, id)) in standing.ids().enumerate() {
        let shown = shown(standing, at);
        if camera == Some(id) {
            seen_from = Some(shown.is.clone());
        }
        seen.add(number, id, shown);
    }
    all.moment.things = seen.things;
    (all.shapes, all.pictures) = (seen.needs.shapes, seen.needs.pictures);
    (all.left_out, all.boxes) = (seen.left_out, seen.boxes);

    // By their ids, no matter which of them stand still.
    all.left_out.extend(stills.seen.left_out.iter().cloned());
    all.boxes
        .extend(stills.seen.boxes.iter().map(|(id, at)| (*id, *at)));
    let mut suns = seen.suns;
    suns.extend(&stills.seen.suns);
    kino_math::sort_by(&mut suns, |(a, _), (b, _)| a.cmp(b));
    let mut suns = suns.into_iter();
    all.moment.lights.extend(suns.next().map(|(_, sun)| sun));
    let others = suns.map(|(id, _)| (id, "only one sun is drawn so far".into()));
    all.left_out.extend(others);
    kino_math::sort_by(&mut all.left_out, |(a, _), (b, _)| a.cmp(b));

    if let Some(Shows::Camera(camera, view)) = seen_from {
        (all.moment.camera, all.camera) = (camera, view);
    } else if let Some(id) = camera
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
    all.leave_out_what_is_far(stills.far);
    all
}

impl SceneMoment {
    /// None of the things that stand still is further than `far` from the origin along any axis.
    fn leave_out_what_is_far(&mut self, far: f64) {
        let from = self.moment.camera.place.at;
        let is_near = |thing: &Thing| subtract(thing.place.at, from).iter().all(|x| fits(*x));
        let mut away: Vec<u32> = Vec::new();
        self.moment.things.retain(|thing| {
            let near = is_near(thing);
            away.extend((!near).then_some(thing.number));
            near
        });
        // Not even looked at, because it is hardly ever so far.
        let most = from.iter().fold(far, |sum, x| sum + x.abs());
        if !fits(most * 2.0) && !self.moment.still.iter().all(is_near) {
            let still = self.moment.still.iter().cloned();
            let (near, others): (Vec<_>, Vec<_>) = still.partition(is_near);
            away.extend(others.iter().map(|thing| thing.number));
            self.moment.still = Arc::new(near);
        }
        kino_math::sort_by(&mut away, Ord::cmp);
        for number in away {
            let id = self.numbers[number as usize];
            self.boxes.remove(&id);
            self.left_out
                .push((id, "it is too far away to be drawn".into()));
        }
    }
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
