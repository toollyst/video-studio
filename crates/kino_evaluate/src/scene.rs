//! What stands in a scene, put into the words of the half that draws.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use kino_document::{
    Body, Entity, Field, Layer, LookAt, Material, Names, Place as At, Placement, PlacementId,
    Project, SceneId, Turn, Value, View,
};
use kino_frame::{
    Camera, Light, Maps, MeshKey, Moment, PaintKey, PictureKey, Place, Surface, Thing,
};
use kino_math::{Mat3, Quat, Time, length, subtract, unit};

use crate::color::{chosen_finish, grey, shown};
use crate::facing::{self, Axes, Looks, apply};
use crate::keys::value_at;
use crate::layers::{hand, own_at};
use crate::path::SAME;
use crate::surface::{Picture, Pictured, surface_of};
use crate::way::{Track, Tracks, is_whole, points_of};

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
    let tracks = Tracks::of(project);
    let placements = project
        .placements
        .iter()
        .filter(|(_, (at, _))| *at == scene);
    for (number, (id, (_, placement))) in placements.enumerate() {
        all.numbers.push(*id);
        let stands = match stands(&tracks, scene, placement, time) {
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
    let placement = project.placements.get(&id).filter(|(at, _)| *at == scene);
    let (_, placement) = placement.ok_or("this camera is not in the scene")?;
    let stands = stands(&Tracks::of(project), scene, placement, time)?;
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
    let (scene, placement) = project.placements.get(&id).ok_or("it is not there")?;
    Ok(stands(&Tracks::of(project), *scene, placement, time)?.whereabouts)
}

/// Where a placement is and how it is turned. `None` when nobody can say.
pub(crate) fn stands_at(
    tracks: &Tracks,
    id: PlacementId,
    time: Time,
) -> Option<([f64; 3], [f64; 4])> {
    let (scene, placement) = tracks.project.placements.get(&id)?;
    let stands = stands(tracks, *scene, placement, time).ok()?;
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
    /// Whether the camera sees it.
    seen: bool,
    /// Whether keys say how large, long or bright it is.
    sized: bool,
    /// Why it stands still when it would move, or does not look where it would.
    say: Vec<String>,
}

pub(crate) enum What {
    /// And what is not as it should be, with whether it only stands for something of which nobody
    /// knows yet how it looks.
    Shape(Shape, Surface, Option<Pictured>, Option<(String, bool)>),
    Camera(Camera),
    /// How bright, in lux.
    Sun(f64),
}

/// Where a placement is, whichever way it looks. So two can look at each other.
struct Spot<'a> {
    p: [f64; 3],
    speed: f64,
    /// The layer that was made by hand and counts, unless its motion is broken.
    layer: Option<&'a Layer>,
    /// Its path, once it has begun and leads anywhere, and how far it is on it.
    on: Option<(Rc<Track<'a>>, f64)>,
    /// Why it stands still, when it would move.
    held: Option<String>,
}

fn spot<'a>(
    tracks: &Tracks<'a>,
    (layer, held): (Option<&'a Layer>, Option<String>),
    placement: &Placement,
    time: Time,
) -> Result<Spot<'a>, String> {
    let project = tracks.project;
    let mut spot = Spot {
        p: [0.0; 3],
        speed: 0.0,
        layer,
        on: None,
        held,
    };
    let path = layer.map(|layer| (layer, points_of(layer)));
    if let Some((layer, points)) = path.filter(|(_, points)| !points.is_empty()) {
        is_whole(layer)?;
        let track = tracks.track(placement.id, points);
        // A path without any moment does not move anything.
        if let Some((_, path, (s, speed))) = track.walk(&project.settings.calc, time) {
            (spot.p, spot.speed) = (path.place(s), speed);
            let first = points.iter().find_map(|point| point.t);
            // Before the path begins it is still turned as it stands.
            let goes = first <= Some(time) && path.length() > 0.0;
            spot.on = goes.then(|| (Rc::clone(&track), s));
            return Ok(spot);
        }
    }
    if let Some(Looks::At(_)) = spot.layer.map(Looks::of)
        && let Some(why) = spot.layer.and_then(|layer| is_whole(layer).err())
    {
        (spot.layer, spot.held) = (None, Some(why));
    }
    spot.p = *fixed(&placement.at.p, "position")?;
    Ok(spot)
}

/// Where to look for what `at` is about, and what is not as it says. Without a place it looks
/// nowhere.
fn aim(
    tracks: &Tracks,
    scene: SceneId,
    own: PlacementId,
    at: &LookAt,
    time: Time,
) -> (Option<[f64; 3]>, Option<String>) {
    let target = &at.target;
    let say = |why: &str| Some(format!("it is turned as it stands: {why}"));
    let there = target
        .placement
        .and_then(|id| tracks.project.placements.get(&id));
    let Some((_, other)) = there.filter(|(stands_in, _)| *stands_in == scene) else {
        let gone = "what it looks at is gone";
        return match (target.placement, target.p) {
            (None, None) => (None, say("what it looks at cannot be found yet")),
            (Some(_), None) => (None, say(gone)),
            (None, p) => (p, None),
            (_, p) => (p, Some(gone.into())),
        };
    };
    if other.id == own {
        return (None, say("it cannot look at itself"));
    }
    let stands = entity_of(tracks.project, scene, other);
    let hand = || hand(tracks.project, scene, other.id);
    match stands.and_then(|_| spot(tracks, hand(), other, time)) {
        Ok(is) => {
            let part = target.part.as_ref();
            let part = part.map(|_| "it looks at the whole of it, and not at the part yet");
            (Some(is.p), part.map(String::from))
        }
        Err(why) => (None, say(&format!("what it looks at has no place, {why}"))),
    }
}

/// The entity of a placement that can be calculated at all.
fn entity_of<'a>(
    project: &'a Project,
    scene: SceneId,
    is: &Placement,
) -> Result<&'a Entity, String> {
    let stops = |at| project.stops(at).map(|broken| broken.say.clone());
    if let Some(why) = stops(At::Placement(scene, is.id)) {
        return Err(why);
    }
    let entity = project.entities.get(&is.entity);
    let entity = entity.ok_or("its entity is not there")?;
    if let Some(parent) = &is.parent {
        let why = stops(At::Placement(scene, parent.placement));
        let why = why.unwrap_or_else(|| "which is not calculated yet".into());
        return Err(format!("it goes along with something else, {why}"));
    }
    Ok(entity)
}

fn stands(
    tracks: &Tracks,
    scene: SceneId,
    placement: &Placement,
    time: Time,
) -> Result<Stands, String> {
    let entity = entity_of(tracks.project, scene, placement)?;
    let (hand, mut say) = (hand(tracks.project, scene, placement.id), Vec::new());
    let is = (placement, entity);
    let keyed = own_at(tracks.project, scene, is, hand.0, time, &mut say);
    let (placement, body, materials, sized) = match keyed.as_deref() {
        Some((own, sized)) => (&*own.placement, &*own.body, &*own.materials, *sized),
        None => (placement, &entity.body, &entity.materials, false),
    };
    let sized = sized || placement.at.s.fixed().is_none() || !measured(&entity.body);
    let mut what = what(entity, body, materials, time)?;
    // Handles can lead below any lens and any light. What is written down like that stays.
    match &mut what {
        What::Camera(lens) if sized => *lens = lens.with_some_lens(),
        What::Sun(lux) if sized => *lux = lux.max(0.0),
        _ => {}
    }
    let is_shape = matches!(what, What::Shape(..));
    // A camera always looks along its own -z, and light goes along it.
    let front = if is_shape {
        unit(entity.forward).unwrap_or([0.0, 0.0, 1.0])
    } else {
        [0.0, 0.0, -1.0]
    };
    let Turn(q) = *fixed(&placement.at.q, "direction")?;
    let still = Quat(q).to_axes().ok_or("its direction is none")?;

    let is = spot(tracks, hand, placement, time)?;
    let (p, speed) = (is.p, is.speed);
    say.extend(is.held);
    let turn = match is.layer.map_or(Looks::Still, Looks::of) {
        Looks::Still => None,
        Looks::Along(along) => is.on.and_then(|(track, s)| {
            let calc = &tracks.project.settings.calc;
            let (_, path, _) = track.walk(calc, time)?;
            facing::on_path(calc.way("facing"), path, s, along, front, Quat(q))
        }),
        Looks::At(at) => {
            let (to, why) = aim(tracks, scene, placement.id, at, time);
            say.extend(why);
            let way = to.map(|to| subtract(to, p));
            let way = way.filter(|way| length(*way) >= SAME).and_then(unit);
            way.map(|way| facing::turn(front, way, &still))
        }
    };
    let turn = turn.unwrap_or(still);

    let turned = Some(turn).filter(|turn| *turn != still);
    let q = turned
        .and_then(Quat::from_axes)
        .map_or(q, |turned| turned.0);

    let size = now(&placement.at.s, "size", time)?.map(|x| x * entity.scale);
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
        seen: placement.show.picture,
        sized,
        say,
    })
}

/// Whether the measures of a shape, a lens or a light are written down as they are.
fn measured(body: &Body) -> bool {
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

fn fixed<'a, T>(value: &'a Value<T>, name: &str) -> Result<&'a T, String> {
    value.fixed().ok_or_else(|| not_yet(name))
}

fn now<T: Field + Default + Clone>(value: &Value<T>, name: &str, time: Time) -> Result<T, String> {
    value_at(value, time).ok_or_else(|| not_yet(name))
}

fn not_yet(name: &str) -> String {
    format!("its {name} changes with time or is calculated, which is not done yet")
}
