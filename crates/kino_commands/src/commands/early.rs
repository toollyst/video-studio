//! From when on something looks along a path that has not begun.

use kino_document::{
    During, Early, Layer, LayerId, Motion, Path, Place, PlacementId, Point, Project, Step,
};
use kino_evaluate::{Looks, looks_from};
use kino_math::Time;

use super::motion::{BRIEF, Spot, points};
use crate::work::{Done, Work};

fn path(layer: &Layer) -> Option<&Path> {
    layer.position.as_ref()?.path.as_ref()
}

fn is(motion: &Motion, spot: Spot) -> Option<&Path> {
    spot.is(motion).and_then(path)
}

/// The layer with the path that something looks along where this one says so: its own, or the next
/// one below that covers.
pub fn looked_along(motion: &Motion, from: Spot) -> Option<Spot> {
    let below = Spot::all(motion)
        .take(from.number() + 1)
        .collect::<Vec<_>>();
    let counts = |spot: &Spot| {
        let layer = spot.is(motion);
        let here = spot.number() == from.number();
        layer.is_some_and(|is| !points(is).is_empty() && (here || is.on && is.mode == "over"))
    };
    below.into_iter().rev().find(counts)
}

/// Says from when on something looks along the path of this layer.
pub fn say(work: &mut Work, at: Place, spot: Spot, early: Option<&Early>) -> Done {
    let way = ["position", "path", "early"].map(Step::Field);
    work.set(at, &[&spot.layer()[..], &way].concat(), &early.cloned())
}

/// The paths by hand that something looks along, and from which moment of the scene on.
fn all(work: &Work, id: PlacementId) -> Vec<(Spot, Time)> {
    let Ok((scene, placement)) = work.placement(id) else {
        return Vec::new();
    };
    let motion = work.project.motions.get(&(*scene, id));
    let clock = &placement.clock;
    let Some(motion) = motion.filter(|_| !clock.runs_back()) else {
        return Vec::new();
    };
    let looks = |spot: &Spot| {
        let layers = &motion.takes[spot.take].layers;
        let mut along = layers.iter().map(Looks::of);
        along.any(|looks| matches!(looks, Looks::Along(_)))
    };
    let from = |spot: Spot| {
        let layer = spot.is(motion)?;
        let path = path(layer)?;
        // What somebody said about the beginning of a path goes along with that.
        let said = match &path.early {
            Some(Early::Word(word)) => word != Early::ALWAYS,
            _ => false,
        };
        if said || layer.locked || layer.from != "hand" {
            return None;
        }
        let [looks, ..] = looks_from(&work.project.settings.calc, path)?;
        let since = match path.early {
            // Also when it is later than the path by now: the path can come back.
            Some(Early::At(t)) => t,
            _ => looks,
        };
        let always = since == During::NO_BEGINNING;
        let seen = if always {
            Some(since)
        } else {
            clock.seen_at(since)
        };
        Some((spot, seen?))
    };
    Spot::every(motion).filter(looks).filter_map(from).collect()
}

/// Does what lets something begin at another moment. When that is later, it looks where it will
/// go from when it did before, instead of turning around as it begins. When it is earlier that is
/// remembered too, so that back again all is as it was.
pub fn keeps_looking(
    work: &mut Work,
    id: PlacementId,
    does: impl FnOnce(&mut Work) -> Done,
) -> Done {
    let was = all(work, id);
    does(work)?;
    for (spot, since) in was {
        let (scene, placement) = work.placement(id)?;
        let (at, clock) = (Place::Motion(*scene, id), &placement.clock);
        let path = work.project.motions.get(&(*scene, id));
        let path = path.and_then(|motion| is(motion, spot));
        let path = path.filter(|_| !clock.runs_back() && !clock.stands_still());
        let calc = &work.project.settings.calc;
        let Some((path, [_, usual, starts])) =
            path.and_then(|is| Some((is, looks_from(calc, is)?)))
        else {
            continue;
        };
        let early = if since == During::NO_BEGINNING {
            (usual != since).then(|| Early::Word(Early::ALWAYS.into()))
        } else {
            let own = clock.own_between(since);
            // While its time holds still that is a moment that came long before.
            let brief = Time::from_flicks(since.flicks().saturating_sub(BRIEF));
            let held = clock.seen_at(own).is_some_and(|t| t < brief);
            let from = own.flicks().saturating_add(held.into());
            let differs = from.abs_diff(starts.flicks()) > BRIEF.unsigned_abs();
            // One that begins at 0 now would be looked along from the beginning.
            let begins = clock.seen_at(starts);
            let waits = usual < starts && begins > Some(Time::default());
            let from = if differs {
                Time::from_flicks(from)
            } else {
                starts
            };
            (differs || waits).then_some(Early::At(from))
        };
        if early != path.early {
            say(work, at, spot, early.as_ref())?;
        }
    }
    Ok(())
}

/// What a new path says about that. One that begins at 0 of its own time would be looked along
/// from the beginning, also in shots before the one in which it was made.
pub fn begins_here(work: &Work, id: PlacementId, points: &[Point]) -> Option<Early> {
    let path = Path {
        points: points.to_vec(),
        ..Path::default()
    };
    let [_, usual, starts] = looks_from(&work.project.settings.calc, &path)?;
    let seen = work.placement(id).ok()?.1.clock.seen_at(starts)?;
    (usual != starts && seen > Time::default()).then_some(Early::At(starts))
}

/// How it is now for something that looks along its path where this layer says so, or the
/// uppermost by hand: `start`, `always`, or `here` with the moment of the scene.
#[must_use]
pub fn early_of(
    project: &Project,
    id: PlacementId,
    into: Option<LayerId>,
) -> Option<(&'static str, Option<Time>)> {
    let (scene, placement) = project.placements.get(&id)?;
    let motion = project.motions.get(&(*scene, id))?;
    let spot = looked_along(motion, Spot::into(Some(motion), into).ok()??)?;
    let [looks, _, starts] = looks_from(&project.settings.calc, is(motion, spot)?)?;
    Some(match looks {
        During::NO_BEGINNING => (Early::ALWAYS, None),
        _ if looks == starts => (Early::START, None),
        _ => ("here", placement.clock.seen_at(looks)),
    })
}
