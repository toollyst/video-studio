//! What stands in a scene, put into the words of the half that draws.

use std::collections::BTreeMap;

use kino_document::{
    Along, Body, Entity, Json, Motion, Placement, PlacementId, Project, SceneId, Turn, Value,
};
use kino_frame::{Camera, Light, MeshKey, Moment, Place, Thing};
use kino_math::{Mat3, Quat, Time, subtract, unit};

use crate::facing::{self, Axes, apply};
use crate::film::{color, grey};
use crate::path::Path;
use crate::progress::progress;

/// A scene at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneMoment {
    /// What is to be drawn. Of the lights it has only the sun, when one stands in the scene.
    pub moment: Moment,
    /// How much light the one color behind everything gives, when the scene has that instead of
    /// a sky.
    pub sky: Option<[f32; 3]>,
    /// Which placement the number of a thing stands for: all of the scene, by id.
    pub numbers: Vec<PlacementId>,
    /// The shapes behind the keys of the things.
    pub shapes: BTreeMap<MeshKey, Shape>,
    /// What could not be calculated and is not in the moment, and why.
    pub left_out: Vec<(PlacementId, String)>,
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
    fn key(self) -> MeshKey {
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

/// Everything in `scene` at `time`, as seen by the placement `camera`. Without one that can be
/// used, the camera of the moment is the usual one at the origin.
#[must_use]
pub fn evaluate_scene(
    project: &Project,
    scene: SceneId,
    camera: Option<PlacementId>,
    time: Time,
) -> SceneMoment {
    let sky = project.scenes.get(&scene).map(|scene| &scene.sky);
    let sky = sky.filter(|sky| kind_of(sky) == Some("color"));
    let mut all = SceneMoment {
        sky: sky.map(|sky| color(sky).unwrap_or_else(|_| grey())),
        ..SceneMoment::default()
    };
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
        match stands.what {
            What::Shape(shape) => {
                all.shapes.insert(shape.key(), shape);
                all.moment.things.push(Thing {
                    number: number as u32,
                    mesh: shape.key(),
                    place: stands.place,
                    color: [0.5; 3],
                    seen: true,
                });
            }
            What::Camera(lens) if camera == Some(*id) => {
                let place = stands.place;
                all.moment.camera = Camera { place, ..lens };
                found = true;
            }
            What::Camera(_) => {}
            What::Sun(_) if !all.moment.lights.is_empty() => {
                all.left_out
                    .push((*id, "only one sun is drawn so far".into()));
            }
            What::Sun(lux) => all.moment.lights.push(Light::Sun {
                toward: stands.whereabouts.facing.map(|x| -x as f32),
                lux: lux as f32,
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
    all
}

/// Where the placement `id` is at `time`.
///
/// # Errors
/// When there is none, or it cannot be calculated yet. The text says why.
pub fn whereabouts(project: &Project, id: PlacementId, time: Time) -> Result<Whereabouts, String> {
    let (scene, placement) = project.placements.get(&id).ok_or("it is not there")?;
    Ok(stands(project, *scene, placement, time)?.whereabouts)
}

/// One placement at one moment.
struct Stands {
    what: What,
    place: Place,
    whereabouts: Whereabouts,
}

enum What {
    Shape(Shape),
    Camera(Camera),
    /// How bright, in lux.
    Sun(f64),
}

/// `day` or `color`, or what only a newer version knows. `None` when the scene does not say.
#[must_use]
pub fn kind_of(sky: &Json) -> Option<&str> {
    sky.get("kind")?.is.text()
}

fn stands(
    project: &Project,
    scene: SceneId,
    placement: &Placement,
    time: Time,
) -> Result<Stands, String> {
    let entity = project.entities.get(&placement.entity);
    let entity = entity.ok_or("its entity is not there")?;
    if placement.parent.is_some() {
        return Err("it goes along with something else, which is not calculated yet".into());
    }
    let what = what(entity)?;
    let is_shape = matches!(what, What::Shape(_));
    // A camera always looks along its own -z, and light goes along it.
    let front = if is_shape {
        unit(entity.forward).unwrap_or([0.0, 0.0, 1.0])
    } else {
        [0.0, 0.0, -1.0]
    };
    let Turn(still) = *fixed(&placement.at.q, "direction")?;
    let still = Quat(still).to_axes().ok_or("its direction is none")?;

    let motion = project.motions.get(&(scene, placement.id));
    let moves = motion.map_or(Ok(None), |motion| moves(motion, time))?;
    let (p, turn, speed) = match moves {
        Some(moves) => (
            moves.path.place(moves.s),
            moves.turn(front, &still),
            moves.speed,
        ),
        None => (*fixed(&placement.at.p, "position")?, still, 0.0),
    };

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
        whereabouts: Whereabouts { p, facing, speed },
    })
}

fn what(entity: &Entity) -> Result<What, String> {
    Ok(match &entity.body {
        Body::Box(body) => What::Shape(Shape::Block(*fixed(&body.params.size, "shape")?)),
        Body::Ball(body) => What::Shape(Shape::Ball(*fixed(&body.params.radius, "shape")?)),
        Body::Plane(body) => What::Shape(Shape::Plane(*fixed(&body.params.size, "shape")?)),
        Body::Camera(body) => What::Camera(Camera {
            focal_mm: *fixed(&body.lens, "lens")?,
            sensor_mm: body.sensor,
            ..Camera::default()
        }),
        Body::Sun(body) => What::Sun(*fixed(&body.params.power, "brightness")?),
        Body::Other(_) => {
            return Err(format!(
                "a \"{}\" of this sort cannot be shown yet",
                entity.kind
            ));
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
    along: Option<&'a Along>,
}

/// `None` when nothing moves it: a path without any moment does not.
fn moves(motion: &Motion, time: Time) -> Result<Option<Moves<'_>>, String> {
    let (Some(take), Some(layer)) = motion.hand_layer() else {
        return Ok(None);
    };
    let layer = &motion.takes[take].layers[layer];
    let path = layer.position.as_ref().and_then(|p| p.path.as_ref());
    let Some(points) = path.map(|path| &path.points).filter(|all| !all.is_empty()) else {
        return Ok(None);
    };
    if layer.mode != "over" {
        return Err("its path is added to another motion, which is not calculated yet".into());
    }
    let path = Path::through(&points.iter().map(|point| point.p).collect::<Vec<_>>());
    let mut stops: Vec<(Time, f64)> = Vec::new();
    for (point, far) in points.iter().zip(&path.stops) {
        // One that is not later than the one before it only bends the path.
        if let Some(t) = point.t
            && stops.last().is_none_or(|(last, _)| t > *last)
        {
            stops.push((t, *far));
        }
    }
    if stops.is_empty() {
        return Ok(None);
    }
    let (s, speed) = progress(&stops, time);
    let along = layer.facing.as_ref().and_then(|f| f.along.as_ref());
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
