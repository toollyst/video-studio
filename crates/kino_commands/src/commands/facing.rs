use kino_document::{
    Along, Change, Facing, Field, Is, Json, Layer, LayerId, LookAt, Motion, Place, PlacementId,
    Project, SceneId, Step, TakeId,
};
use kino_evaluate::{Looks, by_hand, whereabouts};
use kino_math::Time;

use super::motion::{New, Spot, add_layer};
use crate::about::define;
use crate::args::missing;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Says which way something looks: as it was turned by hand, where its path goes, or at
    /// something else that stands in the scene. Only one of these counts at a time.
    Command "motion.setFacing" => set_facing, Edit, Quick, ["어디를 보나", "Which way it looks"],
    SetFacing {
        /// What looks there.
        placement: PlacementId,
        /// `stand` is as it was turned by hand, `along` where its path goes, and `at` at `target`.
        kind: String where ["stand", "along", "at"],
        /// Only for `along`: over how many meters of the path it turns. Without it as before, or
        /// 2.5.
        reach: Option<f64>,
        /// Only for `along`: whether it goes backwards.
        backwards: Option<bool>,
        /// Only for `along`: whether it looks up and down with the path.
        tilt: Option<bool>,
        /// Only for `at`: at what.
        target: Option<PlacementId>,
        /// Only for `at`: a part of that. So far it looks at the whole of it.
        part: Option<String>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
    }
}

fn set_facing(work: &mut Work, args: SetFacing) -> Done {
    let id = args.placement;
    let scene = work.placement(id)?.0;
    let extra = [
        ("reach", args.reach.is_some(), "along"),
        ("backwards", args.backwards.is_some(), "along"),
        ("tilt", args.tilt.is_some(), "along"),
        ("target", args.target.is_some(), "at"),
        ("part", args.part.is_some(), "at"),
    ];
    if let Some((name, _, kind)) = extra
        .into_iter()
        .find(|(_, there, kind)| *there && *kind != args.kind)
    {
        return Err(Refusal::bad(format!("\"{name}\" is only for {kind}")));
    }

    let at = Place::Motion(scene, id);
    let motion = work.project.motions.get(&(scene, id));
    let spot = motion.and_then(Spot::of);
    let there = motion.zip(spot);
    let there = there.and_then(|(motion, spot)| Some((spot, spot.is(motion)?)));
    let was = there.and_then(|(_, layer)| layer.facing.clone());
    // What another version wrote there stays.
    let mut facing = Facing {
        along: None,
        at: None,
        keys: Vec::new(),
        raw: None,
        spans: Vec::new(),
        ..was.unwrap_or_default()
    };
    match args.kind.as_str() {
        "stand" => {}
        "along" => {
            let mut along = match there.map(|(_, layer)| Looks::of(layer)) {
                Some(Looks::Along(along)) => along.clone(),
                _ => Along::default(),
            };
            along.reach = args.reach.unwrap_or(along.reach);
            along.backwards = args.backwards.unwrap_or(along.backwards);
            along.tilt = args.tilt.unwrap_or(along.tilt);
            if !(along.reach >= 0.0 && along.reach.is_finite()) {
                return Err(Refusal::range("\"reach\" is a length of 0 or more"));
            }
            facing.along = Some(along);
        }
        "at" => {
            let target = args.target.ok_or_else(|| missing("target"))?;
            if target == id {
                return Err(Refusal::bad("it cannot look at itself"));
            }
            if work.placement(target)?.0 != scene {
                return Err(Refusal::bad(format!("{target} stands in another scene")));
            }
            let mut at = LookAt::default();
            (at.target.placement, at.target.part) = (Some(target), args.part);
            facing.at = Some(at);
        }
        kind => {
            let why = format!("there is no \"{kind}\"");
            return Err(Refusal::bad(why).fix("stand, along or at"));
        }
    }

    let empty = says_only(&facing.write(), &[]);
    let Some((spot, _)) = there else {
        if empty {
            return Ok(());
        }
        let layer = Layer {
            facing: Some(facing),
            ..Layer::default()
        };
        let new = New::of(motion);
        return add_layer(
            work,
            at,
            layer,
            [Time::default(); 2],
            new,
            (args.take, args.layer),
        );
    };
    if empty && motion.is_some_and(says_nothing_else) {
        return work.delete(at);
    }
    let path = [&spot.layer()[..], &[Step::Field("facing")]].concat();
    if empty {
        return work.change(Change::Set { at, path, to: None });
    }
    work.set(at, &path, &facing)
}

/// Whether a record has no other fields than these. What is as usual is not written.
fn says_only(is: &Json, names: &[&str]) -> bool {
    matches!(&is.is, Is::Object(all) if all.iter().all(|(name, _)| names.contains(&name.as_str())))
}

/// Whether nothing at all would be left of a motion without the way it looks.
fn says_nothing_else(motion: &Motion) -> bool {
    let [take] = &motion.takes[..] else {
        return false;
    };
    let [layer] = &take.layers[..] else {
        return false;
    };
    says_only(&layer.write(), &["id", "facing"])
        && says_only(&take.write(), &["id", "range", "layers"])
}

/// All that look at this one, in its scene.
#[must_use]
pub fn looking_at(project: &Project, id: PlacementId) -> Vec<PlacementId> {
    let mut all = Vec::new();
    let scene = project.placements.get(&id).map(|(scene, _)| *scene);
    for ((at, own), motion) in &project.motions {
        if Some(*at) == scene && *own != id && !ways_to(motion, id).is_empty() {
            all.push(*own);
        }
    }
    all
}

/// Where in a motion something looks at this one.
fn ways_to(motion: &Motion, id: PlacementId) -> Vec<[Step; 4]> {
    let mut all = Vec::new();
    for (take, is) in motion.takes.iter().enumerate() {
        for (layer, is) in is.layers.iter().enumerate() {
            let at = is.facing.as_ref().and_then(|facing| facing.at.as_ref());
            if at.is_some_and(|at| at.target.placement == Some(id)) {
                let [takes, layers] = ["takes", "layers"].map(Step::Field);
                all.push([takes, Step::At(take), layers, Step::At(layer)]);
            }
        }
    }
    all
}

/// Before this one goes away: whoever looks at it goes on looking where it was last.
pub fn look_there(work: &mut Work, scene: SceneId, id: PlacementId) -> Done {
    let project = &*work.project;
    let motion = project.motions.get(&(scene, id)).and_then(by_hand);
    let points = motion.into_iter().flat_map(|(_, points)| points);
    let last = points.filter_map(kino_document::Point::leaves).max();
    let last = whereabouts(project, id, last.unwrap_or_default()).map(|is| is.p);
    let placed = project.placements.get(&id);
    let placed = placed.and_then(|(_, one)| one.at.p.fixed().copied());
    let Some(p) = last.ok().or(placed) else {
        return Ok(());
    };
    for from in looking_at(project, id) {
        for layer in ways_to(&work.project.motions[&(scene, from)], id) {
            let to = ["facing", "at", "target", "p"].map(Step::Field);
            let path = [layer, to].concat();
            work.set(Place::Motion(scene, from), &path, &p)?;
        }
    }
    Ok(())
}
