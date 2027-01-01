use kino_document::{
    Along, Change, Early, Facing, Field, Is, Json, Layer, LayerId, LookAt, Motion, Place,
    PlacementId, Point, Project, SceneId, Step, TakeId, TurnAxes, Value, range,
};
use kino_evaluate::{Looks, end_of, looks_from, moments_of, that_count, whereabouts};
use kino_math::Time;

use super::early::{self, looked_along};
use super::follow::stay_there;
use super::motion::{New, Spot, When, add_layer, points};
use crate::about::define;
use crate::args::{missing, within};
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
        /// Only for `along`: from when on, while its path has not begun. `start` is only when that
        /// begins, `always` from the beginning, and `here` from a moment on. `usual` is `always`
        /// for a path that begins at 0 of its own time, and else `start`.
        early: Option<String> where ["usual", "start", "always", "here"],
        /// Only for `early` `here`: the moment of the scene.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// Only for `at`: at what.
        target: Option<PlacementId>,
        /// Only for `at`: a part of that. So far it looks at the whole of it.
        part: Option<String>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
    }
}

impl SetFacing {
    /// It is turned by hand.
    pub fn stand(placement: PlacementId, into: Option<LayerId>) -> Self {
        Self {
            placement,
            kind: "stand".into(),
            reach: None,
            backwards: None,
            tilt: None,
            early: None,
            t: None,
            film_t: None,
            target: None,
            part: None,
            take: None,
            layer: None,
            into,
        }
    }
}

pub fn set_facing(work: &mut Work, args: SetFacing) -> Done {
    let id = args.placement;
    let scene = work.placement(id)?.0;
    let extra = [
        ("reach", args.reach.is_some(), "along"),
        ("backwards", args.backwards.is_some(), "along"),
        ("tilt", args.tilt.is_some(), "along"),
        ("early", args.early.is_some(), "along"),
        ("target", args.target.is_some(), "at"),
        ("part", args.part.is_some(), "at"),
    ];
    if let Some((name, _, kind)) = extra
        .into_iter()
        .find(|(_, there, kind)| *there && *kind != args.kind)
    {
        return Err(Refusal::bad(format!("\"{name}\" is only for {kind}")));
    }

    let says = says_early(work, &args)?;
    let at = Place::Motion(scene, id);
    let motion = work.project.motions.get(&(scene, id));
    let spot = Spot::into(motion, args.into)?;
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
            within(range::reach(along.reach))?;
            facing.along = Some(along);
        }
        _ => {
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
            None,
            [Time::default(); 2],
            new,
            (args.take, args.layer),
        );
    };
    if empty && motion.is_some_and(|motion| says_nothing_but(motion, &["facing"])) {
        return work.delete(at);
    }
    let path = [&spot.layer()[..], &[Step::Field("facing")]].concat();
    if empty {
        return work.change(Change::Set { at, path, to: None });
    }
    work.set(at, &path, &facing)?;
    match says {
        Some((spot, is)) => early::say(work, at, spot, is.as_ref()),
        None => Ok(()),
    }
}

/// From when on it looks along which path, when somebody says that.
fn says_early(work: &Work, args: &SetFacing) -> Done<Option<(Spot, Option<Early>)>> {
    let here = args.early.as_deref() == Some("here");
    if !here && (args.t.is_some() || args.film_t.is_some()) {
        return Err(Refusal::bad("a moment is only for \"early\" \"here\""));
    }
    let Some(early) = &args.early else {
        return Ok(None);
    };
    let early = match early.as_str() {
        "usual" => None,
        "here" => {
            let when = When::own(work, args.placement, args.t, args.film_t)?;
            when.placed()?;
            Some(Early::At(when.t))
        }
        word => Some(Early::Word(word.into())),
    };
    let scene = work.placement(args.placement)?.0;
    let motion = work.project.motions.get(&(scene, args.placement));
    let spot = Spot::into(motion, args.into)?;
    let path = motion.zip(spot);
    let path = path.and_then(|(motion, spot)| looked_along(motion, spot));
    let none =
        || Refusal::bad("it has no path that could begin").fix("motion.setPointAt makes one");
    let path = path.ok_or_else(none)?;
    let its = motion.and_then(|motion| path.is(motion)?.position.as_ref()?.path.as_ref());
    let starts = its.and_then(|path| looks_from(&work.project.settings.calc, path));
    if let (Some(Early::At(t)), Some([.., starts])) = (&early, starts)
        && *t >= starts
    {
        let why = "its path has begun by then, so it looks where that goes already";
        return Err(Refusal::bad(why).fix("say a moment before that"));
    }
    Ok(Some((path, early)))
}

/// Whether a record has no other fields than these. What is as usual is not written.
fn says_only(is: &Json, names: &[&str]) -> bool {
    matches!(&is.is, Is::Object(all) if all.iter().all(|(name, _)| names.contains(&name.as_str())))
}

/// Whether nothing at all would be left of a motion without these fields of its only layer.
pub fn says_nothing_but(motion: &Motion, names: &[&str]) -> bool {
    let [take] = &motion.takes[..] else {
        return false;
    };
    let [layer] = &take.layers[..] else {
        return false;
    };
    says_only(&layer.write(), &[&["id"], names].concat())
        && says_only(&take.write(), &["id", "range", "layers"])
}

/// All others that look at one of these, in its scene. These are in the order of their ids.
#[must_use]
pub fn looking_at(project: &Project, these: &[PlacementId]) -> Vec<PlacementId> {
    let mut all = Vec::new();
    for (scene, own, motion) in others(project, these) {
        let mut one = false;
        looks(motion, &mut |id, _| {
            one |= is_in(these, id) && stands_in(project, id, scene);
        });
        if one {
            all.push(own);
        }
    }
    all
}

/// Those of these that somebody else looks at or follows.
pub fn looked_at(project: &Project, these: &[PlacementId]) -> Vec<PlacementId> {
    those(these, |found| {
        for (scene, _, motion) in others(project, these) {
            let mut found = |id| {
                if stands_in(project, id, scene) {
                    found(id);
                }
            };
            looks(motion, &mut |id, _| found(id));
            for layer in motion.takes.iter().flat_map(|take| &take.layers) {
                let Some(position) = &layer.position else {
                    continue;
                };
                let spans = position.spans.iter().map(|span| &span.follow);
                for follow in spans.chain([&position.follow]).flatten() {
                    follow.target.placement.map(&mut found);
                }
            }
        }
    })
}

/// Those of these that are found on one way through everything.
pub fn those(
    these: &[PlacementId],
    look: impl FnOnce(&mut dyn FnMut(PlacementId)),
) -> Vec<PlacementId> {
    let mut is = vec![false; these.len()];
    look(&mut |id| {
        if let Ok(at) = these.binary_search(&id) {
            is[at] = true;
        }
    });
    let all = these.iter().zip(is).filter(|(_, is)| *is);
    all.map(|(id, _)| *id).collect()
}

pub fn is_in(these: &[PlacementId], id: PlacementId) -> bool {
    these.binary_search(&id).is_ok()
}

fn others<'a>(
    project: &'a Project,
    these: &[PlacementId],
) -> impl Iterator<Item = (SceneId, PlacementId, &'a Motion)> {
    let all = project.motions.iter();
    let all = all.filter(|((_, own), _)| !is_in(these, *own));
    all.map(|((scene, own), motion)| (*scene, *own, motion))
}

fn stands_in(project: &Project, id: PlacementId, scene: SceneId) -> bool {
    project.placements.get(&id).is_some_and(|is| is.0 == scene)
}

/// Where in a motion something looks at this one.
fn ways_to(motion: &Motion, id: PlacementId) -> Vec<Vec<Step>> {
    let mut all = Vec::new();
    looks(motion, &mut |at, way| {
        if at == id {
            all.push(way.concat());
        }
    });
    all
}

/// Goes through all that a motion looks at, with the way to it in two parts.
fn looks(motion: &Motion, found: &mut dyn FnMut(PlacementId, [&[Step]; 2])) {
    for (take, is) in motion.takes.iter().enumerate() {
        for (layer, is) in is.layers.iter().enumerate() {
            let field = Step::Field;
            let to = [
                field("takes"),
                Step::At(take),
                field("layers"),
                Step::At(layer),
            ];
            let mut look = |at: Option<&LookAt>, way: &[Step]| {
                if let Some(id) = at.and_then(|at| at.target.placement) {
                    found(id, [&to, way]);
                }
            };
            let at = is.facing.as_ref().and_then(|facing| facing.at.as_ref());
            look(at, &[field("facing"), field("at")]);
            for (n, part) in is.rig.iter().flat_map(|rig| &rig.head).enumerate() {
                let way = [field("rig"), field("head"), Step::At(n), field("at")];
                look(part.at.as_ref(), &way);
            }
            for (n, part) in is.focus.iter().enumerate() {
                if let Some(id) = part.target.as_ref().and_then(|target| target.placement) {
                    found(id, [&to, &[field("focus"), Step::At(n)]]);
                }
            }
        }
    }
}

/// The moments of its own time at which something leaves a point, or keys say how large it is, how
/// it is turned, or how much of a layer counts.
fn ends(motion: &Motion) -> impl Iterator<Item = Time> {
    let layers = || that_count(motion);
    let weights = layers().filter_map(|layer| match &layer.weight {
        Value::Keys(all) => Some(all.keys.iter().map(|key| key.t)),
        _ => None,
    });
    let rows = layers().flat_map(|layer| &layer.channels);
    let rows = rows.filter(|row| row.field == "at.s");
    let rows = rows.flat_map(|row| &row.keys).map(|key| key.t);
    let points = layers().flat_map(points).filter_map(Point::leaves);
    let angles = layers().filter_map(Layer::turning);
    let angles = angles.flat_map(TurnAxes::moments);
    points.chain(rows).chain(weights.flatten()).chain(angles)
}

/// The moments of a scene at which keys that stand with something itself say how large it is.
fn sizes(project: &Project, scene: SceneId) -> impl Iterator<Item = Time> {
    let all = project.placements.values();
    let all = all.filter(move |(at, _)| *at == scene);
    let all = all.filter_map(|(_, is)| match &is.at.s {
        Value::Keys(all) => Some((&is.clock, &all.keys)),
        _ => None,
    });
    all.flat_map(|(clock, keys)| keys.iter().filter_map(|key| clock.seen_at(key.t)))
}

/// Before this one goes away: whoever looks at it goes on looking where it was last.
pub fn look_there(work: &mut Work, scene: SceneId, id: PlacementId) -> Done {
    let project = &*work.project;
    // Whatever it goes along with moves it too, and that can look at what moves as well. So this
    // is when everything in the scene has come to its end.
    let last = moments_of(project, scene, ends);
    let last = last.chain(sizes(project, scene)).max();
    let last = last.unwrap_or_default().max(end_of(project, scene));
    stay_there(work, scene, id, last)?;
    let project = &*work.project;
    let last = whereabouts(project, id, last).map(|is| is.p);
    let placed = project.placements.get(&id).map(|(_, one)| one);
    let placed = placed.filter(|one| one.parent.is_none());
    let placed = placed.and_then(|one| one.at.p.fixed().copied());
    let Some(p) = last.ok().or(placed) else {
        return Ok(());
    };
    for from in looking_at(project, &[id]) {
        for at in ways_to(&work.project.motions[&(scene, from)], id) {
            let path = [&at[..], &["target", "p"].map(Step::Field)].concat();
            work.set(Place::Motion(scene, from), &path, &p)?;
        }
    }
    Ok(())
}
