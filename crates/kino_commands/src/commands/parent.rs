use std::ptr;

use kino_document::{
    At, Field, Follow, Layer, Motion, Parent, Place, Placement, PlacementId, Position, Project,
    SceneId, Step, Take, Turn, Value,
};
use kino_evaluate::{
    Axes, Frame, Heard, Kept, Now, Turning, angles_at, apart, apply, fit, follows, has_no_size,
    heard, in_order, leaning, limit_of, moved_with, offset_for, on_rig_at, said_at, swapped,
    that_count, times, under_rig, undone,
};
use kino_math::{Quat, Time, add, length, subtract};

use super::facing::is_in;
use super::follow::way_to;
use super::gap::look_along;
use super::motion::{Rounding, Spot, When, carried};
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
    /// turned otherwise then, when it goes along with something that leans. The answer says so,
    /// and what goes along with it stays where it is.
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

pub(super) fn set_parent(work: &mut Work, args: SetParent) -> Done {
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
        return by_themselves(work, &[id], from, t);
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
    let (seen, held) = seen_from(work, (*scene, is), frames, Some(&parent), t, None)?;
    let mut all = others(work, *scene, &[id], t);
    let looks = looking(work.project, *scene, &[id], t);
    all.push((id, held));
    put(work, at, seen, Some(parent))?;
    hold(work, &all, t)?;
    look_as_before(work, &looks, t)
}

/// Something that sees or shines, or looks where its path goes, as it is before what it goes along
/// with is another one.
struct Looks {
    id: PlacementId,
    /// In what it stands, and where it looks. Not needed of what is attached itself.
    within: Option<(Axes, [f64; 3])>,
    /// What goes along with it stands in there.
    frame: Option<Frame>,
    /// Whether it can be turned by that, because it looks where its path goes.
    turns: bool,
}

/// These, and all that go along with them, as far as they see or shine or look where their path
/// goes. What is made uneven by two
/// sizes can have been turned in many ways, and only these show which one it is.
fn looking(project: &Project, scene: SceneId, these: &[PlacementId], t: Time) -> Vec<Looks> {
    let mut kept = Kept::default();
    let along = moved_with(project, scene, these);
    let sees = |id: PlacementId| {
        let is = project.placements.get(&id);
        let entity = is.and_then(|(_, is)| project.entities.get(&is.entity));
        entity.is_some_and(has_no_size)
    };
    let goes = |id: PlacementId| {
        let motion = project.motions.get(&(scene, id));
        motion.is_some_and(|motion| look_along(&motion.takes))
    };
    let all = these.iter().copied().chain(along);
    let all = all.filter_map(|id| {
        let turns = goes(id);
        (turns || sees(id)).then_some((id, turns))
    });
    let looks = all.map(|(id, turns)| {
        let mut within = || {
            let is = kept.whereabouts(project, id, t).ok()?;
            Some((is.within?.turn, is.facing))
        };
        let other = !is_in(these, id) && sees(id);
        let within = other.then(&mut within).flatten();
        let needed = turns || along_with(project, id).next().is_some();
        let frame = needed.then(|| kept.frame_at(project, id, t).ok()).flatten();
        Looks {
            id,
            within,
            frame,
            turns,
        }
    });
    looks.collect()
}

/// What goes along with this one, and with nothing between them.
fn along_with(project: &Project, id: PlacementId) -> impl Iterator<Item = PlacementId> {
    let all = project.placements.iter();
    let goes = move |one: &Placement| one.parent.as_ref().is_some_and(|p| p.placement == id);
    all.filter(move |(_, (_, one))| goes(one))
        .map(|(id, _)| *id)
}

/// Lets them look where they did, although what they stand in is said to be turned otherwise. What
/// goes along with them stays where it is. They are not slanted themselves, but that is.
fn look_as_before(work: &mut Work, all: &[Looks], t: Time) -> Done {
    for Looks {
        id,
        within,
        frame,
        turns,
    } in all
    {
        if let Some((was, facing)) = within {
            look_there(work, *id, (was, *facing), t);
        }
        if let Some(frame) = frame {
            if *turns {
                is_turned(work, *id, frame, t);
            }
            stay_with(work, *id, *frame, t)?;
        }
    }
    Ok(())
}

fn differ(is: &Axes, was: &Axes) -> bool {
    (0..3).any(|i| length(subtract(is[i], was[i])) > 1e-9)
}

/// What looks where its path goes does so as seen from what it goes along with. When that leans,
/// it is turned otherwise, and nobody can help that.
fn is_turned(work: &mut Work, id: PlacementId, was: &Frame, t: Time) {
    let is = Kept::default().frame_at(work.project, id, t);
    let far = |is: &Frame| {
        let (is, was) = (is.axes(), was.axes());
        (0..3).any(|i| length(subtract(is[i], was[i])) > 1e-4 * length(was[i]))
    };
    if is.is_ok_and(|is| far(&is)) {
        let why = "it looks where its path goes, and where it goes along with something that leans, that is another way round";
        work.left(id, "turn", why);
    }
}

fn look_there(work: &mut Work, id: PlacementId, (was, facing): (&Axes, [f64; 3]), t: Time) {
    let within = |work: &Work| {
        let is = Kept::default().whereabouts(work.project, id, t).ok()?;
        Some((is.within?.turn, is.facing))
    };
    let Some((is, _)) = within(work).filter(|(is, _)| differ(is, was)) else {
        return;
    };
    let by = Quat::from_axes(times(&swapped(&is), was));
    if by.is_none_or(|by| turn_inside(work, id, by).is_err())
        || within(work).is_none_or(|(_, now)| length(subtract(now, facing)) > 1e-4)
    {
        let why = "it looks elsewhere now, because uneven sizes slant what it goes along with";
        work.left(id, "turn", why);
    }
}

/// Lets all that go along with something stay where they are at `t`. They stood in `was`.
fn stay_with(work: &mut Work, id: PlacementId, was: Frame, t: Time) -> Done {
    let Ok(is) = Kept::default().frame_at(work.project, id, t) else {
        return Ok(());
    };
    if !differ(&is.axes(), &was.axes()) && length(subtract(is.p, was.p)) <= 1e-9 {
        return Ok(());
    }
    let all: Vec<_> = along_with(work.project, id).collect();
    let mut held = others(work, work.placement(id)?.0, &all, t);
    for id in all {
        let (scene, one) = work.placement(id)?;
        let (at, parent) = (Place::Placement(*scene, id), one.parent.clone());
        let frames = [Some(was), Some(is)];
        let seen = seen_from(work, (*scene, one), frames, parent.as_ref(), t, None);
        let done = seen.and_then(|(seen, follows)| {
            put(work, at, seen, parent)?;
            held.push((id, follows));
            Ok(())
        });
        if done.is_err() {
            let why = "it is elsewhere now, because uneven sizes slant what it goes along with";
            work.left(id, "place", why);
        }
    }
    hold(work, &held, t)
}

/// Turns it at every moment, as seen from what it stands in.
fn turn_inside(work: &mut Work, id: PlacementId, by: Quat) -> Done {
    let (scene, is) = work.placement(id)?;
    let (at, scene) = (Place::Placement(*scene, id), *scene);
    let written = *is.at.q.fixed().ok_or_else(not_fixed)?;
    let new = written.changed_to(by * Quat(written.q()));
    let motion = work.project.motions.get(&(scene, id));
    let mut takes = motion.map_or_else(Vec::new, |motion| motion.takes.clone());
    let to = |q: Quat| by * q;
    let mut turns = false;
    for axes in angles_in(&mut takes) {
        let was = Turning {
            axes,
            still: &written,
        };
        *axes = fit(was, axes.order, &new, &to).ok_or_else(too_far)?;
        turns = true;
    }
    work.set(
        at,
        &[Step::Field("at"), Step::Field("q")],
        &Value::Fixed(new),
    )?;
    if turns {
        let motion = Place::Motion(scene, id);
        work.set(motion, &[Step::Field("takes")], &takes)?;
    }
    Ok(())
}

/// Which moment of the scene is meant. Without any it is the beginning.
pub fn moment(work: &Work, t: Option<Time>, film: Option<Time>) -> Done<Time> {
    if t.is_none() && film.is_none() {
        return Ok(Time::default());
    }
    When::of(work, t, film).map(|when| when.t)
}

/// How a placement stands, and its takes when they say where it is.
type Seen = (At, Option<Vec<Take>>);

/// Something that it follows at a moment, and where that has to have it then.
struct Held {
    spot: Spot,
    span: Option<usize>,
    /// Whether others see that, or it is switched off or in another take.
    counts: bool,
    p: [f64; 3],
}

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

/// A layer in which it only follows that.
fn only(follow: &Follow) -> Layer {
    let position = Position {
        follow: Some(follow.clone()),
        ..Position::default()
    };
    Layer {
        position: Some(position),
        ..Layer::default()
    }
}

/// All that it follows at `t`, and where each has it then in what it goes along with.
fn heard_at(project: &Project, is: &Placement, motion: &Motion, t: Time) -> Vec<Held> {
    let own = is.clock.own(t);
    let mut all = Vec::new();
    for spot in Spot::every(motion) {
        let Some(layer) = spot.is(motion).filter(|layer| layer.mode == "over") else {
            continue;
        };
        let Some(position) = &layer.position else {
            continue;
        };
        let counts = that_count(motion).any(|one| ptr::eq(one, layer));
        let mut heard = heard(position, own);
        heard.retain(|one| one.follow.target.placement.is_some());
        for Heard { span, follow, .. } in heard {
            // Without a place there is nowhere to stay.
            if let Ok(p) = said_at(project, is.id, (spot.number(), &only(follow)), t) {
                all.push(Held {
                    spot,
                    span,
                    counts,
                    p,
                });
            }
        }
    }
    all
}

/// All others whose place waits for one of these, and where what they follow has them at `t`. How
/// late they are is another distance as soon as those came there in another way.
fn others(
    work: &Work,
    scene: SceneId,
    these: &[PlacementId],
    t: Time,
) -> Vec<(PlacementId, Vec<Held>)> {
    let project = &work.project;
    let motion = |id| project.motions.get(&(scene, id));
    let takes = project.motions.values().flat_map(|motion| &motion.takes);
    // Mostly there is nothing to look for.
    if !takes.flat_map(|take| &take.layers).any(follows) {
        return Vec::new();
    }
    let all = moved_with(project, scene, these).into_iter();
    let all = all.filter_map(|id| {
        let held = heard_at(project, &project.placements.get(&id)?.1, motion(id)?, t);
        (!held.is_empty()).then_some((id, held))
    });
    all.collect()
}

/// All that it follows at `t`, and where each has to have it in the new frame so that it stays.
/// `place` leads there. What a camera stands on is said anew before, and also moved by `shift`.
fn followed(
    project: &Project,
    is: &Placement,
    [was, new]: [&Motion; 2],
    (place, shift): (&dyn Fn([f64; 3]) -> [f64; 3], [f64; 3]),
    t: Time,
) -> Vec<Held> {
    let now = Now::of(&is.clock, t);
    let mut all = heard_at(project, is, was, t);
    // How much of that is left with what a camera stands on. Nobody sees it when nothing is.
    let under = |p| under_rig(project, is.id, now.own, [p; 3], true);
    if all.is_empty() {
        return all;
    }
    let (Some(none), Some(whole)) = (under(0.0), under(1.0)) else {
        return Vec::new();
    };
    let more = whole[0] - none[0] - 1.0;
    // Stretched to one side only, an arm does not end at the same place any more, and what a layer
    // adds is not as far on its way.
    let on_rig = |motion: &Motion, p| {
        let mut motion = motion.clone();
        let layers = motion.takes.iter_mut().flat_map(|take| &mut take.layers);
        let layers = layers.filter(|layer| layer.mode == "over");
        layers.for_each(|layer| layer.position = None);
        on_rig_at(project, is.id, &motion, p, now)
    };
    let p = is.at.p.fixed().copied().unwrap_or_default();
    let ends = on_rig(was, p).zip(on_rig(new, place(p)));
    let aside = ends.map_or([0.0; 3], |(was, is)| subtract(place(was), is));
    let aside = add(aside, subtract(aside, shift).map(|x| x * more));
    for held in &mut all {
        held.p = add(place(held.p), aside);
    }
    all
}

/// Lets what they follow have them where they have to be at `t`. How late they are is another
/// distance in there. What cannot be calculated stays as it is. They can follow each other, so
/// each comes after what it follows, and what does not count after all that does.
fn hold(work: &mut Work, all: &[(PlacementId, Vec<Held>)], t: Time) -> Done {
    let Some((first, _)) = all.iter().find(|(_, held)| !held.is_empty()) else {
        return Ok(());
    };
    let row = in_order(work.project, work.placement(*first)?.0);
    let rows = [true, false].map(|counts| row.iter().map(move |id| (id, counts)));
    for (id, counts) in rows.into_iter().flatten() {
        let held = all.iter().filter(|(one, _)| one == id);
        let held = held.flat_map(|(_, held)| held);
        for one in held.filter(|one| one.counts == counts) {
            if let Some(offset) = offset_then(work.project, *id, one, t) {
                let path = [&way_to(one.spot, one.span)[..], &[Step::Field("offset")]].concat();
                let at = Place::Motion(work.placement(*id)?.0, *id);
                work.set(at, &path, &offset)?;
            }
        }
    }
    Ok(())
}

/// The other `offset` that lets it be there. Nothing when it is there, or nobody knows one.
fn offset_then(project: &Project, id: PlacementId, held: &Held, t: Time) -> Option<[f64; 3]> {
    let (scene, is) = project.placements.get(&id)?;
    let motion = project.motions.get(&(*scene, id))?;
    let position = held.spot.is(motion)?.position.as_ref()?;
    let mut heard = heard(position, is.clock.own(t)).into_iter();
    let follow = heard.find(|one| one.span == held.span)?.follow;
    let at = held.spot.number();
    let is = said_at(project, id, (at, &only(follow)), t);
    if is.is_ok_and(|p| length(subtract(p, held.p)) <= 1e-7) {
        return None;
    }
    let was = follow.offset.unwrap_or_default();
    let solved = |offset, part| {
        let (offset, soft) = (Some(offset), follow.soft * part);
        let is = Follow {
            offset,
            soft,
            ..follow.clone()
        };
        offset_for(project, id, (at, &only(&is)), t, held.p).ok()
    };
    // Beside something that turns a lot, not every way leads there. Then it begins around where
    // it would be without being late.
    let around = || {
        let offset = solved(was, 0.0)?;
        let far = limit_of(&Follow {
            offset: Some(offset),
            ..follow.clone()
        });
        let mut corners = [[-far, -far], [-far, far], [far, -far], [far, far]].into_iter();
        corners.find_map(|[x, z]| solved(add(offset, [x, 0.0, z]), 1.0))
    };
    let offset = solved(was, 1.0).or_else(around)?;
    (offset != was).then_some(offset)
}

/// How this one has to stand in the second frame, to be at `t` where it is in the first one.
/// Without a frame it is seen from the world. `still` is how it stands there without keys, and
/// where, when that is not how this one does. What it follows then can only have it there once all that is so.
fn seen_from(
    work: &Work,
    (scene, is): (SceneId, &Placement),
    [from, to]: [Option<Frame>; 2],
    parent: Option<&Parent>,
    t: Time,
    still: Option<(&Turn, [f64; 3])>,
) -> Done<(Seen, Vec<Held>)> {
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
    let (mut shift, mut held) = ([0.0; 3], Vec::new());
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
            stands: [p, still.map_or_else(|| place(p), |(_, p)| p)],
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
            let [_, stands] = rounding.stands;
            rounding.stands = [stands, still.map_or_else(|| add(stands, shift), |_| stands)];
            carried(takes, &|p| add(p, shift), &rounding)?;
        }
        held = followed(project, is, [motion, &now], (&place, shift), t);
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
            *axes =
                fit(was, axes.order, still.map_or(&new, |(q, _)| q), &to).ok_or_else(too_far)?;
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
    Ok(((at, takes), held))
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
    let still = to.at.q.fixed().zip(to.at.p.fixed().copied());
    let still = still.ok_or_else(not_fixed)?;
    let parent = to.parent.as_ref();
    let ((_, takes), _) = seen_from(work, (scene, is), frames, parent, t, Some(still))?;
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

/// From now on they go along with nothing, and stay where they are at that moment. When nobody can
/// say where that is, they only go by themselves: something broken holds nothing.
fn by_themselves(work: &mut Work, all: &[PlacementId], from: Option<Frame>, t: Time) -> Done {
    let mut stay = Vec::new();
    for id in all {
        let (scene, is) = work.placement(*id)?;
        let seen =
            from.and_then(|_| seen_from(work, (*scene, is), [from, None], None, t, None).ok());
        stay.push((*id, Place::Placement(*scene, *id), seen));
    }
    // Only when all of them do is it known how late one of them comes after another.
    let scene = all.first().and_then(|id| work.placement(*id).ok());
    let mut held = scene.map_or_else(Vec::new, |(scene, _)| others(work, *scene, all, t));
    let looks = scene.map_or_else(Vec::new, |(scene, _)| looking(work.project, *scene, all, t));
    for (id, at, seen) in stay {
        let Some((seen, follows)) = seen else {
            work.clear(at, "parent")?;
            continue;
        };
        put(work, at, seen, None)?;
        held.push((id, follows));
    }
    hold(work, &held, t)?;
    look_as_before(work, &looks, t)
}

/// Before this one goes away: whatever goes along with it goes by itself, but for `gone`, which
/// goes away too.
pub fn let_go(
    work: &mut Work,
    id: PlacementId,
    gone: &[PlacementId],
    t: Option<Time>,
    film: Option<Time>,
) -> Done {
    let along = along_with(work.project, id).filter(|id| !is_in(gone, *id));
    let along: Vec<_> = along.collect();
    if along.is_empty() {
        return Ok(());
    }
    let t = moment(work, t, film).unwrap_or_default();
    let from = Kept::default().frame_at(work.project, id, t).ok();
    by_themselves(work, &along, from, t)
}
