use kino_document::{At, EntityId, Place, Placement, PlacementId, SceneId, Step, Turn, Value};
use kino_evaluate::turned_aside;
use kino_math::{Quat, Time, add, atan2, subtract};

use super::facing::look_there;
use super::motion::{carry, has_path};
use super::parent::let_go;
use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work, between, tidy};

pub const POSITION: [Step; 2] = [Step::Field("at"), Step::Field("p")];
const DIRECTION: [Step; 2] = [Step::Field("at"), Step::Field("q")];
const SIZE: [Step; 2] = [Step::Field("at"), Step::Field("s")];

define! {
    /// Puts an entity into a scene. The same one can stand in it many times.
    Command "placement.drop" => drop, Edit, Quick, ["씬에 떨구기", "Put into a scene"] when [],
    Drop {
        /// What stands there from now on.
        id: PlacementId = new,
        /// The scene.
        scene: SceneId,
        /// What is put there.
        entity: EntityId,
        /// Where, in meters. Without it in the middle.
        p: Option<[f64; 3]>,
        /// Its direction, as a quaternion.
        q: Option<[f64; 4]>,
        /// How many times bigger it is. Below 0 is mirrored.
        s: Option<[f64; 3]>,
    }

    /// Moves something that stands in a scene. Its path comes along as a whole. When it goes along
    /// with something else, `p` is as seen from there.
    Command "placement.move" => go_to, Edit, Quick, ["옮기기", "Move"],
    Move {
        /// What is moved.
        placement: PlacementId,
        /// Where it goes, in meters.
        p: [f64; 3],
    }

    /// Turns something that stands in a scene. Its path turns around it to the left and right,
    /// and stays where it is when it leans.
    Command "placement.rotate" => rotate, Edit, Quick, ["돌리기", "Turn"],
    Rotate {
        /// What is turned.
        placement: PlacementId,
        /// Its new direction, as a quaternion.
        q: [f64; 4],
        /// Whether its path stays as it is. While it looks where that goes, only how it leans
        /// shows then, and while it looks at something, nothing does.
        alone: Option<bool>,
    }

    /// Makes something in a scene bigger or smaller. Its path stays as it is.
    Command "placement.scale" => scale, Edit, Quick, ["크기 바꾸기", "Resize"],
    Scale {
        /// What gets another size.
        placement: PlacementId,
        /// How many times bigger it is than the entity. Below 0 is mirrored.
        s: [f64; 3],
    }

    /// Takes something out of its scene, with its motion. The entity stays. What looked at it goes
    /// on looking where it was last. What went along with it goes by itself, from where that is.
    Command "placement.delete" => delete, Delete, Quick, ["씬에서 빼기", "Take out of the scene"],
    Remove {
        /// What goes away.
        placement: PlacementId,
        /// The moment of the scene at which nothing else moves by this. Without one the beginning.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }
}

fn drop(work: &mut Work, args: Drop) -> Done {
    let Drop {
        id,
        scene,
        entity,
        p,
        q,
        s,
    } = args;
    work.scene(scene)?;
    work.entity(entity)?;
    let mut at = At::default();
    if let Some(p) = p {
        at.p = Value::Fixed(tidy(p));
    }
    if let Some(q) = q {
        at.q = Value::Fixed(Turn(direction(q)?.0));
    }
    if let Some(s) = s {
        at.s = Value::Fixed(size(s)?);
    }
    put(work, id, scene, entity, at)
}

pub fn put(work: &mut Work, id: PlacementId, scene: SceneId, entity: EntityId, at: At) -> Done {
    let placement = Placement {
        id,
        entity,
        order: between(work.project.end(Some(scene)), None)?,
        at,
        ..Placement::default()
    };
    work.create(Place::Placement(scene, id), &placement)
}

fn go_to(work: &mut Work, Move { placement: id, p }: Move) -> Done {
    let p = tidy(p);
    let (scene, placement) = work.placement(id)?;
    let (scene, old) = (*scene, placement.at.p.fixed().copied());
    if has_path(work, scene, id, false) {
        let way = subtract(p, old.ok_or_else(not_fixed)?);
        carry(work, scene, id, &|point| add(point, way), true)?;
    }
    work.set(Place::Placement(scene, id), &POSITION, &p)
}

fn rotate(work: &mut Work, args: Rotate) -> Done {
    let Rotate {
        placement: id,
        q,
        alone,
    } = args;
    let new = direction(q)?;
    let (scene, placement) = work.placement(id)?;
    let (scene, at) = (*scene, placement.at.clone());
    if alone != Some(true) && has_path(work, scene, id, true) {
        let old = Quat(at.q.fixed().ok_or_else(not_fixed)?.0);
        let turn = turned_aside(old, new);
        let [_, y, _, w] = turn.0;
        // Less is rounding, and would get into the points.
        if atan2(y.abs(), w.abs()) * 2.0 > 1e-9 {
            let middle = *at.p.fixed().ok_or_else(not_fixed)?;
            let turned = |point| add(middle, turn.turn(subtract(point, middle)));
            carry(work, scene, id, &turned, false)?;
        }
    }
    work.set(Place::Placement(scene, id), &DIRECTION, &new.0)
}

fn scale(work: &mut Work, Scale { placement: id, s }: Scale) -> Done {
    let s = size(s)?;
    let scene = work.placement(id)?.0;
    work.set(Place::Placement(scene, id), &SIZE, &s)
}

fn delete(work: &mut Work, args: Remove) -> Done {
    let id = args.placement;
    let scene = work.placement(id)?.0;
    let project = &work.project;
    let shots = project.shots.iter();
    let shots = shots.filter(|(_, (_, shot))| shot.camera == Some(id));
    let shots: Vec<Place> = shots
        .map(|(id, (film, _))| Place::Shot(*film, *id))
        .collect();
    look_there(work, scene, id)?;
    for shot in shots {
        work.clear(shot, "camera")?;
    }
    let_go(work, id, args.t, args.film_t)?;
    if work.project.motions.contains_key(&(scene, id)) {
        work.delete(Place::Motion(scene, id))?;
    }
    work.delete(Place::Placement(scene, id))
}

/// Below 0 is mirrored.
fn size(s: [f64; 3]) -> Done<[f64; 3]> {
    if s.contains(&0.0) {
        return Err(Refusal::range("\"s\" cannot be 0 in any direction"));
    }
    Ok(s)
}

/// The direction with length 1. One that has it already stays as it is, to the last digit.
pub fn direction(q: [f64; 4]) -> Done<Quat> {
    let unit = Quat(q)
        .unit()
        .ok_or_else(|| Refusal::range("\"q\" needs a length to be a direction"))?;
    let length = q.iter().map(|x| x * x).sum::<f64>().sqrt();
    let near = (length - 1.0).abs() <= 1e-6;
    Ok(if near { Quat(q) } else { unit })
}

pub fn not_fixed() -> Refusal {
    Refusal::bad("its place or direction changes with time, so its path cannot follow")
}
