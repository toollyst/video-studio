use kino_document::{
    At, EntityId, Place, Placement, PlacementId, SceneId, Step, Turn, TurnAxes, Value,
};
use kino_evaluate::{angles_of, only_follows, order_of, that_lean, turned_aside};
use kino_math::{AxisOrder, Quat, Time, add, atan2, subtract};

use super::facing::{is_in, look_there, looked_at, those};
use super::motion::{carry, has_path};
use super::parent::let_go;
use super::turning::{change_angles, covers_with_angles, order_named, too_far};
use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work, between, tidy};

pub const POSITION: [Step; 2] = [Step::Field("at"), Step::Field("p")];
pub const DIRECTION: [Step; 2] = [Step::Field("at"), Step::Field("q")];
pub const SIZE: [Step; 2] = [Step::Field("at"), Step::Field("s")];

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
    /// and stays where it is when it leans. What looks where its path goes goes on doing so
    /// however far it leans: past half a turn, `backwards` changes with it when nobody wrote down
    /// how far it is turned to the side. Its angles over time are turned as far as it is. What
    /// follows something and has no path turns where it is.
    Command "placement.rotate" => rotate, Edit, Quick, ["돌리기", "Turn"],
    Rotate {
        /// What is turned.
        placement: PlacementId,
        /// Its new direction, as a quaternion. This or `e`.
        q: Option<[f64; 4]>,
        /// The same as degrees around x, y and z. They stay as they are given, also when they go
        /// around more than once.
        e: Option<[f64; 3]>,
        /// In which order these turn it, the outermost axis first. Without it as before, or YXZ:
        /// first around z, then x, then y.
        order: Option<String> where ["XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"],
        /// Whether its path stays as it is. While it looks where that goes, only how it leans
        /// shows then, and while it looks at something, nothing does.
        alone: Option<bool>,
    }

    /// Makes something in a scene bigger or smaller. Its path stays as it is.
    Command "placement.scale" => scale, Edit, Quick, ["크기 바꾸기", "Resize"],
    Scale {
        /// What gets another size.
        placement: PlacementId,
        /// How many times bigger it is than the entity. Below 0 is mirrored. Without it as before.
        s: Option<[f64; 3]> => ["[2,2,2]"],
        /// Makes it its own mirror image along this axis after that. Twice is as before.
        flip: Option<String> where ["x", "y", "z"],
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
        at.q = Value::Fixed(Turn::Quat(direction(q)?.0));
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

pub fn go_to(work: &mut Work, Move { placement: id, p }: Move) -> Done {
    let p = tidy(p);
    let (scene, placement) = work.placement(id)?;
    let (scene, old) = (*scene, placement.at.p.fixed().copied());
    if has_path(work, scene, id, false) {
        let way = subtract(p, old.ok_or_else(not_fixed)?);
        carry(work, scene, id, &|point| add(point, way), true)?;
    }
    work.set(Place::Placement(scene, id), &POSITION, &p)
}

pub fn rotate(work: &mut Work, args: Rotate) -> Done {
    let Rotate {
        placement: id,
        q,
        e,
        order,
        alone,
    } = args;
    let (scene, placement) = work.placement(id)?;
    let (scene, at) = (*scene, placement.at.clone());
    let old = at.q.fixed().copied();
    let order = order.as_deref().map(order_named).transpose()?;
    let new = match (q, e) {
        (Some(q), None) if order.is_none() => {
            let q = direction(q)?;
            old.map_or(Turn::Quat(q.0), |old| old.changed_to(q))
        }
        (None, Some(e)) => {
            if e.iter().any(|angle| angle.abs() > TurnAxes::FAR) {
                return Err(too_far());
            }
            let motion = work.project.motions.get(&(scene, id));
            let is = || order_of(&old.unwrap_or_default(), motion);
            Turn::Angles(e, order.unwrap_or_else(is))
        }
        _ => {
            let why =
                "either \"q\" or \"e\" says how it is turned, and \"order\" is only for \"e\"";
            return Err(Refusal::bad(why));
        }
    };
    // How far it turns to the side, and whether what looks along its path would look back then.
    let aside = old.map(|old| {
        let (turn, around) = turned_aside(Quat(old.q()), Quat(new.q()));
        let Turn::Angles([_, y, _], order) = new else {
            return (turn, around);
        };
        let was = angles_of(work.project, id, Some(order));
        match was.filter(|_| order.turns_aside_last()) {
            Some(([_, was, _], _)) => {
                let around = around && order != AxisOrder::default();
                (order.turn([0.0, y - was, 0.0]), around)
            }
            None => (turn, around),
        }
    });
    let motion = work.project.motions.get(&(scene, id));
    // Whoever only follows something has no path, and would go around that instead of turning.
    let alone = alone == Some(true) || motion.is_some_and(only_follows);
    if !alone && has_path(work, scene, id, true) {
        let (turn, _) = aside.ok_or_else(not_fixed)?;
        let [_, y, _, w] = turn.0;
        // Less is rounding, and would get into the points.
        if atan2(y.abs(), w.abs()) * 2.0 > 1e-9 {
            let middle = *at.p.fixed().ok_or_else(not_fixed)?;
            let turned = |point| add(middle, turn.turn(subtract(point, middle)));
            carry(work, scene, id, &turned, false)?;
        }
    }
    if aside.is_some_and(|(_, around)| around) {
        look_the_other_way(work, scene, id)?;
    }
    if let Some(old) = old {
        turn_keys(work, scene, id, &old, &new)?;
    }
    work.set(Place::Placement(scene, id), &DIRECTION, &new)
}

/// Turns what the angles are over time as far as the direction itself. So the whole of it comes
/// along, like a path does.
fn turn_keys(work: &mut Work, scene: SceneId, id: PlacementId, old: &Turn, new: &Turn) -> Done {
    let mut other = None;
    let motion = work.project.motions.get(&(scene, id));
    if let (Turn::Angles(_, order), Some(motion)) = (new, motion) {
        let layers = motion.takes.iter().flat_map(|take| &take.layers);
        let layers = layers.filter(|layer| covers_with_angles(layer));
        let mut axes = layers.filter_map(|layer| layer.turning());
        // Angles in another order have nothing to do with these.
        other = axes
            .find(|axes| axes.order != *order)
            .map(|axes| (axes.order, *order));
    }
    if let Some((is, asked)) = other {
        let (is, asked) = (is.name(), asked.name());
        let why = format!("its angles over time are in the order {is}, not {asked}");
        return Err(Refusal::bad(why).fix("motion.setRotationOrder changes the order"));
    }
    let shown = angles_of(work.project, id, None);
    change_angles(work, scene, id, &|axes| {
        let was = match shown {
            Some((e, order)) if order == axes.order => e,
            _ => old.angles(axes.order),
        };
        let to = match new {
            Turn::Angles(e, _) => *e,
            Turn::Quat(q) => axes.order.near(Quat(*q), was),
        };
        let mut axes = axes.clone();
        for (i, axis) in axes.all_mut().into_iter().enumerate() {
            axis.keys.iter_mut().for_each(|key| key.v += to[i] - was[i]);
        }
        Ok((to != was).then_some(axes))
    })
}

/// Whatever looks where its path goes looks back from there now, or ahead again.
pub fn look_the_other_way(work: &mut Work, scene: SceneId, id: PlacementId) -> Done {
    let motion = work.project.motions.get(&(scene, id));
    // Older formulas do not show how it leans, so nothing has to be made up for.
    let Some(motion) = motion.filter(|_| work.project.settings.calc.way("facing") >= 3) else {
        return Ok(());
    };
    let mut all = Vec::new();
    for (take, is) in motion.takes.iter().enumerate() {
        for (layer, along) in that_lean(&is.layers) {
            all.push(([Step::At(take), Step::At(layer)], !along.backwards));
        }
    }
    for ([take, layer], backwards) in all {
        let [takes, layers] = ["takes", "layers"].map(Step::Field);
        let to = ["facing", "along", "backwards"].map(Step::Field);
        let path = [&[takes, take, layers, layer][..], &to].concat();
        work.set(Place::Motion(scene, id), &path, &backwards)?;
    }
    Ok(())
}

fn scale(work: &mut Work, args: Scale) -> Done {
    let Scale {
        placement: id,
        s,
        flip,
    } = args;
    if s.is_none() && flip.is_none() {
        return Err(Refusal::bad(
            "neither \"s\" nor \"flip\" is there, so nothing would change",
        ));
    }
    let &(scene, ref one) = work.placement(id)?;
    let is = || {
        let is = one.at.s.fixed().copied();
        is.ok_or_else(|| Refusal::bad("its size changes with time, so \"s\" has to be there too"))
    };
    let mut s = s.map_or_else(is, size)?;
    if let Some(at) = flip.and_then(|axis| ["x", "y", "z"].iter().position(|is| *is == axis)) {
        s[at] = -s[at];
    }
    work.set(Place::Placement(scene, id), &SIZE, &s)
}

fn delete(work: &mut Work, args: Remove) -> Done {
    work.placement(args.placement)?;
    take_out(work, &[args.placement], args.t, args.film_t)
}

/// Takes all of these away, and leaves everything else as it is at that moment. The project is
/// only looked through once for all of them, because there can be thousands. They come in the order
/// of their ids.
pub fn take_out(work: &mut Work, all: &[PlacementId], t: Option<Time>, film: Option<Time>) -> Done {
    let project = &*work.project;
    let looked = looked_at(project, all);
    let shots = project.shots.iter().filter_map(|(id, (film, shot))| {
        let filmed = shot.camera.is_some_and(|camera| is_in(all, camera));
        filmed.then_some(Place::Shot(*film, *id))
    });
    let shots: Vec<Place> = shots.collect();
    let on = those(all, |found| {
        for (id, (_, one)) in &project.placements {
            if let Some(parent) = &one.parent
                && !is_in(all, *id)
            {
                found(parent.placement);
            }
        }
    });
    // A moment of the film says nothing about scenes that are not on screen then.
    let seen = work.seen.and_then(|shot| project.shots.get(&shot));
    let seen = seen.and_then(|(_, shot)| shot.scene);
    for id in looked {
        look_there(work, work.placement(id)?.0, id)?;
    }
    for shot in shots {
        work.clear(shot, "camera")?;
    }
    for id in on {
        let here = seen.is_none_or(|seen| work.project.placements[&id].0 == seen);
        let_go(work, id, all, t, film.filter(|_| here))?;
    }
    for id in all {
        let scene = work.placement(*id)?.0;
        if work.project.motions.contains_key(&(scene, *id)) {
            work.delete(Place::Motion(scene, *id))?;
        }
        work.delete(Place::Placement(scene, *id))?;
    }
    Ok(())
}

/// Below 0 is mirrored.
pub fn size(s: [f64; 3]) -> Done<[f64; 3]> {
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
