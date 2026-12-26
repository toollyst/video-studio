use kino_document::{
    At, Field, Follow, Motion, Parent, Place, Placement, PlacementId, SceneId, Step, Take, Turn,
    Value,
};
use kino_evaluate::{
    Axes, Frame, Kept, Now, Turning, angles_at, apart, apply, fit, has_no_size, leaning, on_rig_at,
    swapped, times, undone,
};
use kino_math::{Quat, Time, add, length, subtract};

use super::motion::{Rounding, When, carried};
use super::placement::not_fixed;
use super::turning::{angles_in, too_far};
use crate::about::define;
use crate::envelope::Refusal;
use crate::shape::OrNull;
use crate::work::{Done, Work};

const PARENT: Step = Step::Field("parent");

define! {
    /// Lets something go along with something else in its scene, or by itself again. At the
    /// moment this is done nothing looks different: its place, its direction and its size, and
    /// its path, are said anew as seen from there. Only what looks where its path goes can be
    /// turned otherwise then, when it goes along with something that leans.
    Command "placement.setParent" => set_parent, Edit, Quick, ["붙이기", "Attach"],
    SetParent {
        /// What goes along.
        placement: PlacementId,
        /// With what. `null`, or nothing at all, lets it go by itself.
        parent: Option<OrNull<PlacementId>>,
        /// With which part of that. So far it goes along with the whole of it.
        part: Option<String>,
        /// Whether the size of that stretches it too. Without this it is as before, or yes.
        inherit_scale as "inheritScale": Option<bool>,
        /// The moment of the scene at which it stays where it is. Without one the beginning.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }
}

fn set_parent(work: &mut Work, args: SetParent) -> Done {
    let id = args.placement;
    let (scene, is) = work.placement(id)?;
    let (at, was) = (Place::Placement(*scene, id), is.parent.clone());
    let Some(placement) = args.parent.and_then(|parent| parent.0) else {
        if was.is_none() {
            return Ok(());
        }
        is.at.p.fixed().and(is.at.q.fixed()).ok_or_else(not_fixed)?;
        let t = moment(work, args.t, args.film_t)?;
        let from = frame_of(work, was.as_ref(), t).ok().flatten();
        return by_itself(work, id, from, t);
    };
    if work.placement(placement)?.0 != *scene {
        let why = format!("{placement} stands in another scene");
        return Err(Refusal::unknown(why));
    }
    let same = was.clone().filter(|was| was.placement == placement);
    let as_before = same.as_ref().map(|was| was.inherit_scale);
    let mut parent = same.unwrap_or_default();
    parent.placement = placement;
    parent.part = args.part.or(parent.part);
    parent.inherit_scale = args.inherit_scale.unwrap_or(parent.inherit_scale);
    if as_before == Some(parent.inherit_scale) {
        return work.set(at, &[PARENT], &parent);
    }
    let t = moment(work, args.t, args.film_t)?;
    let frames = [
        frame_of(work, was.as_ref(), t)?,
        frame_of(work, Some(&parent), t)?,
    ];
    let seen = seen_from(work, (*scene, is), frames, Some(&parent), t, None)?;
    put(work, at, seen, Some(parent))
}

/// Which moment of the scene is meant. Without any it is the beginning.
fn moment(work: &Work, t: Option<Time>, film: Option<Time>) -> Done<Time> {
    if t.is_none() && film.is_none() {
        return Ok(Time::default());
    }
    When::of(work, t, film).map(|when| when.t)
}

/// How a placement stands, and its takes when they say where it is.
type Seen = (At, Option<Vec<Take>>);

fn put(work: &mut Work, at: Place, (stands, takes): Seen, parent: Option<Parent>) -> Done {
    if let (Some(takes), Place::Placement(scene, id)) = (takes, at) {
        work.set(Place::Motion(scene, id), &[Step::Field("takes")], &takes)?;
    }
    work.set(at, &[Step::Field("at")], &stands)?;
    match parent {
        Some(parent) => work.set(at, &[PARENT], &parent),
        None => work.clear(at, "parent"),
    }
}

/// How this one has to stand in the second frame, to be at `t` where it is in the first one.
/// Without a frame it is seen from the world. `still` is how it stands there without keys, when
/// that is not how this one does.
fn seen_from(
    work: &Work,
    (scene, is): (SceneId, &Placement),
    [from, to]: [Option<Frame>; 2],
    parent: Option<&Parent>,
    t: Time,
    still: Option<&Turn>,
) -> Done<Seen> {
    let project = &work.project;
    let mut at = is.at.clone();
    let p = *at.p.fixed().ok_or_else(not_fixed)?;
    let written = *at.q.fixed().ok_or_else(not_fixed)?;
    let own = Quat(written.q()).to_axes();
    let own = own.ok_or_else(|| Refusal::bad("its direction is none"))?;
    let flat = || {
        let why = "its new parent has no size in some direction at that moment";
        Refusal::range(why).fix("attach it at another moment, or give that a size first")
    };

    // Where: through the first frame into the world, and from there into the second one.
    let into = to
        .map(|to| undone(&to.axes()).ok_or_else(flat))
        .transpose()?;
    let place = |p: [f64; 3]| {
        let p = from.map_or(p, |from| from.place(p));
        to.zip(into)
            .map_or(p, |(to, into)| apply(&into, subtract(p, to.p)))
    };
    let near = |x: f64, to: f64| if (x - to).abs() < 1e-12 { to } else { x };
    let longer = |frames: [Option<Frame>; 2]| {
        let [was, is] = frames.map(|frame| frame.map_or(1.0, |frame| frame.metre()));
        near(was / is, 1.0)
    };
    let motion = project.motions.get(&(scene, is.id));
    let mut takes = motion.map(|motion| motion.takes.clone());
    let mut shift = [0.0; 3];
    if let (Some(motion), Some(takes)) = (motion, &mut takes) {
        let stretch = to.map_or(1.0, |to| {
            to.axes().map(length).into_iter().fold(0.0, f64::max)
        });
        let mut rounding = Rounding {
            // In something large a whole micrometer would be a lot.
            round: |p| p,
            same: 1e-5 / stretch,
            longer: longer([from, to]),
            shifts: false,
        };
        carried(takes, &place, &rounding)?;
        let own = Now::of(&is.clock, t);
        // Whatever it follows is as seen from what it goes along with only once that is so.
        let there = |motion: &Motion, p| {
            let mut motion = motion.clone();
            let layers = motion.takes.iter_mut().flat_map(|take| &mut take.layers);
            for position in layers.filter_map(|layer| layer.position.as_mut()) {
                let goes = |is: &Follow| is.target.placement.is_some();
                position.follow = position.follow.take().filter(|is| !goes(is));
                let spans = &mut position.spans;
                spans.retain(|span| !span.follow.as_ref().is_some_and(goes));
            }
            on_rig_at(project, is.id, &motion, p, own)
        };
        let now = Motion {
            takes: takes.clone(),
            ..motion.clone()
        };
        // Stretched to one side only, a path is not halfway at the same time any more.
        if let (Some(was), Some(is)) = (there(motion, p), there(&now, place(p))) {
            shift = subtract(place(was), is);
            (rounding.longer, rounding.shifts) = (1.0, true);
            carried(takes, &|p| add(p, shift), &rounding)?;
        }
    }
    at.p = Value::Fixed(add(place(p), shift));

    // How: the same with its turn and its lean. Its size comes before both.
    let inherits = |parent: Option<&Parent>| parent.is_some_and(|parent| parent.inherit_scale);
    let turned = |own: &Axes| {
        let own = from.map_or(*own, |from| times(&from.turn, own));
        to.map_or(own, |to| times(&swapped(&to.turn), &own))
    };
    let lean = leaning(at.k);
    let unstretched = to.and_then(|to| to.stretch).filter(|_| inherits(parent));
    let unstretched = unstretched.map(|by| undone(&by).ok_or_else(flat));
    let unstretched = unstretched.transpose()?;
    let shaped = |own: &Axes| {
        let mut shape = times(own, &lean);
        if let Some(from) = from {
            shape = times(&from.turn, &shape);
            if let Some(stretch) = from.stretch.filter(|_| inherits(is.parent.as_ref())) {
                shape = times(&stretch, &shape);
            }
        }
        if let Some(to) = to {
            if let Some(undone) = unstretched {
                shape = times(&undone, &shape);
            }
            shape = times(&swapped(&to.turn), &shape);
        }
        shape
    };
    let entity = project.entities.get(&is.entity);
    // What it sees or lights is the same only when its turn is, whatever that does to the size
    // of what goes along with it.
    let no_size = entity.is_some_and(has_no_size);
    let front = entity.map_or([0.0, 0.0, 1.0], |entity| entity.forward);
    let anew = |own: &Axes, front| apart(&shaped(own), front).filter(|_| !no_size);
    let mut grow = [1.0; 3];
    let turn = match anew(&own, front) {
        _ if no_size => {
            let from = from.filter(|_| inherits(is.parent.as_ref()));
            grow = [longer([from, to.filter(|_| inherits(parent))]); 3];
            turned(&own)
        }
        Some((turn, lean, size)) => {
            at.k = lean.map(|x| near(x, 0.0));
            grow = size.map(|x| near(x, 1.0));
            turn
        }
        // What was pressed flat in the old one gets its own size back.
        None => turned(&own),
    };
    let turn = Quat::from_axes(turn).ok_or_else(|| Refusal::bad("its direction is none"))?;
    let new = written.changed_to(turn);
    // Its angles over time go the same way, mirrored in the same direction at every moment.
    let front = grow.map(|x| if x < 0.0 { 0.0 } else { 1.0 });
    let to = |q: Quat| {
        let own = q.to_axes().unwrap_or(own);
        let new = anew(&own, front).map_or_else(|| turned(&own), |(turn, ..)| turn);
        Quat::from_axes(new).unwrap_or(q)
    };
    for axes in takes.iter_mut().flat_map(|takes| angles_in(takes)) {
        let was = Turning {
            axes,
            still: &written,
        };
        if turns_anything(was, &to) {
            *axes = fit(was, axes.order, still.unwrap_or(&new), &to).ok_or_else(too_far)?;
        }
    }
    at.q = Value::Fixed(new);
    if grow != [1.0; 3] {
        sized(&mut at.s, grow);
        let layers = takes.iter_mut().flatten().flat_map(|take| &mut take.layers);
        // How many times as large one makes it stays that.
        let layers = layers.filter(|layer| layer.mode == "over");
        let rows = layers.flat_map(|layer| &mut layer.channels);
        for row in rows.filter(|row| row.field == "at.s" && row.is_about(is.id)) {
            for key in &mut row.keys {
                let handles = [&mut key.r#in, &mut key.out].into_iter().flatten();
                let all = [&mut key.v].into_iter().chain(handles.map(|is| &mut is.v));
                // What cannot be read does nothing, and stays as it is.
                for json in all {
                    if let Ok(size) = json.clone().to::<[f64; 3]>() {
                        *json = [0, 1, 2].map(|i| size[i] * grow[i]).write();
                    }
                }
            }
        }
    }
    Ok((at, takes))
}

/// How something has to move that goes along with something else than this one does, to be where
/// this one is. That is so at `t`, and always when neither of what they go along with moves. Also
/// whether what is up for the one is not so for the other.
pub fn takes_for(
    work: &Work,
    (scene, is): (SceneId, &Placement),
    to: &Placement,
    t: Time,
) -> Done<(Vec<Take>, bool)> {
    let [from, into] = [&is.parent, &to.parent].map(|parent| frame_of(work, parent.as_ref(), t));
    let frames = [from?, into?];
    let still = to.at.q.fixed().ok_or_else(not_fixed)?;
    let parent = to.parent.as_ref();
    let (_, takes) = seen_from(work, (scene, is), frames, parent, t, Some(still))?;
    let [from, into] = frames.map(|frame| {
        frame.map_or([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], |is| {
            is.turn
        })
    });
    let up = apply(&swapped(&into), apply(&from, [0.0, 1.0, 0.0]));
    let leans = length(subtract(up, [0.0, 1.0, 0.0])) > 1e-9;
    Ok((takes.unwrap_or_default(), leans))
}

/// A place in what one goes along with, as seen from what another one goes along with.
pub fn carried_over(
    work: &Work,
    from: &Placement,
    to: &Placement,
    t: Time,
    p: [f64; 3],
) -> Done<[f64; 3]> {
    let [from, into] = [from, to].map(|is| frame_of(work, is.parent.as_ref(), t));
    let p = from?.map_or(p, |from| from.place(p));
    let Some(into) = into? else {
        return Ok(p);
    };
    let back = undone(&into.axes()).ok_or_else(|| {
        Refusal::range("what it goes along with has no size in some direction at that moment")
    })?;
    Ok(apply(&back, subtract(p, into.p)))
}

/// Whether `to` makes another direction of any at which it has a key.
fn turns_anything(is: Turning, to: &dyn Fn(Quat) -> Quat) -> bool {
    let all = is.axes.moments().map(|t| {
        let q = is.axes.order.turn(angles_at(is.axes, is.still, t, false));
        let Quat([x, y, z, w]) = to(q) * q.back();
        length([x, y, z]) > 1e-9 * w.abs()
    });
    all.into_iter().any(|turned| turned)
}

/// So many times as large in each direction, at any moment.
fn sized(size: &mut Value<[f64; 3]>, by: [f64; 3]) {
    let grow = |s: &mut [f64; 3]| *s = [0, 1, 2].map(|i| s[i] * by[i]);
    match size {
        Value::Fixed(s) => grow(s),
        Value::Keys(all) => {
            for key in &mut all.keys {
                grow(&mut key.v);
                let handles = [&mut key.r#in, &mut key.out].into_iter().flatten();
                handles.for_each(|handle| grow(&mut handle.v));
            }
        }
        Value::Formula(_) | Value::Rule(_) => {}
    }
}

fn frame_of(work: &Work, parent: Option<&Parent>, t: Time) -> Done<Option<Frame>> {
    let Some(Parent { placement, .. }) = parent else {
        return Ok(None);
    };
    let frame = Kept::default().frame_at(work.project, *placement, t);
    let why = |why| Refusal::bad(format!("nobody knows where {placement} is then: {why}"));
    frame.map(Some).map_err(why)
}

/// From now on it goes along with nothing, and stays where it is at that moment. When nobody can
/// say where that is, it only goes by itself: something broken holds nothing.
fn by_itself(work: &mut Work, id: PlacementId, from: Option<Frame>, t: Time) -> Done {
    let (scene, is) = work.placement(id)?;
    let (scene, at) = (*scene, Place::Placement(*scene, id));
    let stays = from.and_then(|_| seen_from(work, (scene, is), [from, None], None, t, None).ok());
    match stays {
        Some(stays) => put(work, at, stays, None),
        None => work.clear(at, "parent"),
    }
}

/// Before this one goes away: whatever goes along with it goes by itself.
pub fn let_go(work: &mut Work, id: PlacementId, t: Option<Time>, film: Option<Time>) -> Done {
    let all = work.project.placements.iter();
    let along = all.filter(|(_, (_, one))| one.parent.as_ref().is_some_and(|p| p.placement == id));
    let along: Vec<_> = along.map(|(id, _)| *id).collect();
    if along.is_empty() {
        return Ok(());
    }
    let t = moment(work, t, film).unwrap_or_default();
    let from = Kept::default().frame_at(work.project, id, t).ok();
    let mut along = along.into_iter();
    along.try_for_each(|id| by_itself(work, id, from, t))
}
