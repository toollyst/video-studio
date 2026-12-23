use kino_document::{At, EntityId, Place, Placement, PlacementId, SceneId, Step, Turn, Value};
use kino_math::{Quat, add, subtract};

use super::motion::{carry, has_path};
use crate::args::Args;
use crate::envelope::Refusal;
use crate::work::{Done, Work, at_the_end, tidy};

pub const POSITION: [Step; 2] = [Step::Field("at"), Step::Field("p")];
const DIRECTION: [Step; 2] = [Step::Field("at"), Step::Field("q")];

pub fn drop(work: &mut Work, args: &mut Args) -> Done {
    let id: PlacementId = args.take("id")?;
    let (scene, entity): (SceneId, EntityId) = (args.take("scene")?, args.take("entity")?);
    work.scene(scene)?;
    work.entity(entity)?;
    let mut at = At::default();
    if let Some(p) = args.maybe("p")? {
        at.p = Value::Fixed(tidy(p));
    }
    if let Some(q) = args.maybe("q")? {
        at.q = Value::Fixed(Turn(direction(q)?.0));
    }
    if let Some(s) = args.maybe::<[f64; 3]>("s")? {
        if s.contains(&0.0) {
            return Err(Refusal::range("\"s\" cannot be 0 in any direction"));
        }
        at.s = Value::Fixed(s);
    }
    let all = work.project.placements.values();
    let here = all.filter(|(stands_in, _)| *stands_in == scene);
    let placement = Placement {
        id,
        entity,
        order: at_the_end(here.map(|(_, placement)| &placement.order))?,
        at,
        ..Placement::default()
    };
    work.create(Place::Placement(scene, id), &placement)
}

/// Moves it with everything it does: its path comes along as a whole.
pub fn go_to(work: &mut Work, args: &mut Args) -> Done {
    let (id, p) = (args.take("placement")?, tidy(args.take("p")?));
    let (scene, placement) = work.placement(id)?;
    let (scene, old) = (*scene, placement.at.p.fixed().copied());
    if has_path(work, scene, id) {
        let way = subtract(p, old.ok_or_else(not_fixed)?);
        carry(work, scene, id, |point| add(point, way))?;
    }
    work.set(Place::Placement(scene, id), &POSITION, &p)
}

/// Turns it, and its path around it.
pub fn rotate(work: &mut Work, args: &mut Args) -> Done {
    let (id, new) = (args.take("placement")?, direction(args.take("q")?)?);
    let (scene, placement) = work.placement(id)?;
    let (scene, at) = (*scene, placement.at.clone());
    if has_path(work, scene, id) {
        let middle = *at.p.fixed().ok_or_else(not_fixed)?;
        let old = at.q.fixed().ok_or_else(not_fixed)?;
        let turn = new * Quat(old.0).back();
        let turned = |point| add(middle, turn.turn(subtract(point, middle)));
        carry(work, scene, id, turned)?;
    }
    work.set(Place::Placement(scene, id), &DIRECTION, &new.0)
}

pub fn delete(work: &mut Work, args: &mut Args) -> Done {
    let id: PlacementId = args.take("placement")?;
    let scene = work.placement(id)?.0;
    let project = &work.project;
    let shots = project.shots.iter();
    let shots = shots.filter(|(_, (_, shot))| shot.camera == Some(id));
    let shots: Vec<Place> = shots
        .map(|(id, (film, _))| Place::Shot(*film, *id))
        .collect();
    let all = project.placements.iter();
    let along = all.filter(|(_, (_, one))| one.parent.as_ref().is_some_and(|p| p.placement == id));
    let along: Vec<Place> = along
        .map(|(id, (scene, _))| Place::Placement(*scene, *id))
        .collect();
    for shot in shots {
        work.clear(shot, "camera")?;
    }
    for placement in along {
        work.clear(placement, "parent")?;
    }
    if work.project.motions.contains_key(&(scene, id)) {
        work.delete(Place::Motion(scene, id))?;
    }
    work.delete(Place::Placement(scene, id))
}

/// The direction with length 1. One that has it already stays as it is, to the last digit.
fn direction(q: [f64; 4]) -> Done<Quat> {
    let unit = Quat(q)
        .unit()
        .ok_or_else(|| Refusal::range("\"q\" needs a length to be a direction"))?;
    let near = unit.0.iter().zip(&q).all(|(a, b)| (a - b).abs() <= 1e-6);
    Ok(if near { Quat(q) } else { unit })
}

pub fn not_fixed() -> Refusal {
    Refusal::bad("its place or direction changes with time, so its path cannot follow")
}
