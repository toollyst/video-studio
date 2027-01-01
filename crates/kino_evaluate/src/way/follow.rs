//! Where something is that goes after something else, or before it.
//!
//! Nothing here remembers the picture before. How late something comes is an average of how far
//! what it follows has gone, over moments that lie on a raster of the scene: the same at any frame
//! rate, and whichever moment one asks for first.

use std::rc::Rc;

use kino_document::{Follow, Layer, PlacementId, Position, Project, SceneId};
use kino_math::{FLICKS_PER_SECOND, Time, add, cross, length, subtract, tanh, unit};

use crate::frame::{Frame, undone};
use crate::kept::Kept;
use crate::layers::stack::{Laid, Now, places, stack, tells};
use crate::order::{AROUND, Grain, Needs, Order};
use crate::stand::{Found, Standing, front_of};
use crate::still::{Part, Slot, StillOne};
use crate::way::facing::apply;
use crate::way::rig::weights;

/// One placement at a moment: where it is, and with `true` also how it is turned.
pub(crate) type Moment = (SceneId, PlacementId, bool, Time);

/// More than these are not kept from one question to the next.
const MOST: usize = 65_536;
const UP: [f64; 3] = [0.0, 1.0, 0.0];

/// On which sides of something one can be. An empty one does not turn with it.
pub const SIDES: [&str; 5] = ["", "back", "front", "left", "right"];
/// When one is there.
pub const WHENS: [&str; 3] = ["late", "exact", "early"];

/// One that a layer follows now, or still a little.
pub struct Heard<'a> {
    /// The number of its span, and none for the one that is always so.
    pub span: Option<usize>,
    /// What and how.
    pub follow: &'a Follow,
    /// How far it has come in, from 0 to 1. The one before it is the rest.
    pub w: f64,
}

/// Whether a layer ever follows something, or stays somewhere after that.
#[must_use]
pub fn follows(layer: &Layer) -> bool {
    let position = layer.position.as_ref();
    position
        .is_some_and(|is| is.follow.is_some() || is.spans.iter().any(|one| one.follow.is_some()))
}

/// All that a layer ever follows.
pub(crate) fn all_of(position: &Position) -> Vec<&Follow> {
    let mut all: Vec<_> = position.follow.iter().collect();
    for span in &position.spans {
        all.extend(&span.follow);
    }
    all
}

/// What a layer follows at `time` of its own, the last one on top. What is covered by a later one is not
/// among them. Empty when its path counts alone, and the path is under a first one that has not
/// come in yet.
#[must_use]
pub fn heard(position: &Position, time: Time) -> Vec<Heard<'_>> {
    let base = position.follow.iter().map(|follow| Heard {
        span: None,
        follow,
        w: 1.0,
    });
    let mut all: Vec<Heard> = base.collect();
    let spans = position.spans.iter().enumerate();
    let spans = spans.filter_map(|(n, span)| Some((n, span, span.follow.as_ref()?)));
    let spans: Vec<_> = spans.collect();
    let never = Time::from_flicks(i64::MAX);
    let times = spans.iter().map(|(_, span, _)| {
        let (from, end) = (span.range.from, span.range.end.unwrap_or(never));
        (Some([from, end]), span.blend)
    });
    let weights = weights(&times.collect::<Vec<_>>(), time);
    for ((n, _, follow), w) in spans.into_iter().zip(weights) {
        if w == 1.0 {
            all.clear();
        }
        let span = Some(n);
        if w > 0.0 {
            all.push(Heard { span, follow, w });
        }
    }
    all
}

/// How far it comes to be from what it follows, without being late.
fn away(follow: &Follow) -> [f64; 3] {
    let far = follow.distance.unwrap_or_default();
    let way = match follow.side.as_str() {
        "back" => [0.0, 0.0, far],
        "front" => [0.0, 0.0, -far],
        "left" => [-far, 0.0, 0.0],
        "right" => [far, 0.0, 0.0],
        _ => [0.0; 3],
    };
    add(way, follow.offset.unwrap_or_default())
}

/// How far it can be from where it would be exactly, in metres.
#[must_use]
pub fn limit_of(follow: &Follow) -> f64 {
    follow.most.unwrap_or_else(|| 0.1 * length(away(follow)))
}

/// The moments around `time` whose average counts, each with how much of it does. They lie on a
/// raster that begins with the scene. Between two of them it goes straight on, and up to `time`
/// itself, which is not among them because it differs by nothing from where it is then. How much
/// counts rises and falls smoothly over the window, and is calculated exactly for these straight
/// lines: so no frame has a jump when one of them comes in or goes out. Nobody saw what was before
/// the scene, so everything counts as having stood there as it does when that begins.
fn window(follow: &Follow, time: Time) -> Vec<(Time, f64)> {
    let soft = (follow.soft * FLICKS_PER_SECOND as f64).min(4e18) as i64;
    let mut step = FLICKS_PER_SECOND / 120;
    for _ in 0..4 {
        if soft < step * 8 {
            step /= 2;
        }
    }
    if follow.when == "exact" || soft < step * 8 {
        return Vec::new();
    }
    while soft / step > 480 {
        step *= 2;
    }
    let (now, is_early) = (time.flicks(), follow.when == "early");
    let from = if is_early {
        now
    } else {
        now.saturating_sub(soft)
    };
    let end = from.saturating_add(soft);
    let raster = (from.div_euclid(step)..).map(|n| n.saturating_mul(step));
    let raster = raster.take_while(|at| *at < end.saturating_add(step) && *at < i64::MAX);
    // Whoever comes late never looks ahead, and whoever is early never back.
    let mut all: Vec<(i64, f64)> = raster
        .filter(|at| if is_early { *at > now } else { *at < now })
        .map(|at| (at, 0.0))
        .collect();
    all.insert(if is_early { 0 } else { all.len() }, (now, 0.0));
    // u²(1 - u)² from 0 to `u`, and `u` times that.
    let sums = |u: f64| {
        let three = u * u * u;
        let much = three * (1.0 / 3.0 - u * (0.5 - u * 0.2));
        [much, three * u * (0.25 - u * (0.4 - u / 6.0))]
    };
    for n in 1..all.len() {
        let place = |at: i64| (at - from) as f64 / soft as f64;
        let [a, b] = [all[n - 1].0, all[n].0].map(place);
        let [before, after] = [a, b].map(|u| sums(u.clamp(0.0, 1.0)));
        let much = after[0] - before[0];
        let later = (after[1] - before[1] - a * much) / (b - a);
        all[n].1 += later;
        all[n - 1].1 += much - later;
    }
    let before = all.iter().take_while(|(at, _)| *at < 0).count();
    if before > 0 {
        let w = all.drain(..before).map(|(_, w)| w).sum();
        all.insert(0, (now.min(0), w));
    }
    let all = all.into_iter().filter(|(at, _)| *at != now);
    all.map(|(at, w)| (Time::from_flicks(at), w)).collect()
}

/// Who follows, and how.
struct Goal<'a> {
    follow: &'a Follow,
    scene: SceneId,
    target: PlacementId,
    /// Which way that looks before anything turns it.
    front: [f64; 3],
    /// What the one that follows goes along with. It is as seen from there.
    parent: Option<PlacementId>,
}

impl Goal<'_> {
    /// Where it would be at `time`. Nobody hears the error when something has to be known first.
    fn exact(&self, kept: &mut Kept, time: Time) -> Result<[f64; 3], String> {
        let turns = !self.follow.side.is_empty();
        let is = kept.other((self.scene, self.target, turns, time));
        let within = self
            .parent
            .map(|id| kept.other((self.scene, id, true, time)));
        let is = is.ok_or_else(String::new)?;
        let no = |why: &String| format!("what it follows has no place, {why}");
        let to = *is.spot.as_ref().map_err(no)?;
        let mut way = away(self.follow);
        let goes = if turns {
            let turned = is.turned.as_ref().map_err(no)?;
            let ahead = ahead(&turned.frame, self.front);
            let [x, y, z] = way;
            let side = cross(ahead, UP);
            way = add(
                [0.0, y, 0.0],
                add(side.map(|i| i * x), ahead.map(|i| i * -z)),
            );
            add(to, way)
        } else {
            to
        };
        let seen = match within {
            None => goes,
            Some(within) => {
                let within = within.ok_or_else(String::new)?;
                let within = within.turned.as_ref().map_err(Clone::clone)?.frame;
                let back = undone(&within.axes()).ok_or("what it goes along with is flat")?;
                apply(&back, subtract(goes, within.p))
            }
        };
        Ok(if turns { seen } else { add(seen, way) })
    }
}

/// Which way something looks along the ground. One that looks straight up or down says it with
/// its side.
fn ahead(is: &Frame, front: [f64; 3]) -> [f64; 3] {
    let flat = |[x, _, z]: [f64; 3]| {
        let long = length([x, 0.0, z]);
        (long > 1e-9).then(|| [x / long, 0.0, z / long])
    };
    flat(apply(&is.turn, front)).unwrap_or_else(|| {
        let side = unit(cross(front, UP)).unwrap_or([1.0, 0.0, 0.0]);
        let side = flat(apply(&is.turn, side)).unwrap_or([1.0, 0.0, 0.0]);
        cross(UP, side)
    })
}

/// Where something is that follows, in what it goes along with, and how far that is from where it
/// would be exactly.
fn followed(
    kept: &mut Kept,
    project: &Project,
    (scene, id): (SceneId, PlacementId),
    follow: &Follow,
    time: Time,
) -> Result<([f64; 3], f64), String> {
    let Some(target) = follow.target.placement else {
        return Ok((follow.offset.unwrap_or_default(), 0.0));
    };
    for (is, known, name) in [
        (&follow.side, &SIDES[..], "side"),
        (&follow.when, &WHENS[..], "when"),
    ] {
        if !known.contains(&is.as_str()) {
            return Err(format!("nobody knows the {name} \"{is}\" here"));
        }
    }
    if target == id {
        return Err("it cannot follow itself".into());
    }
    let there = project.placements.get(&target);
    let there = there.filter(|(at, _)| *at == scene);
    let (_, is) = there.ok_or("what it follows is gone")?;
    let front = project.entities.get(&is.entity).map(front_of);
    let parent = project.placements.get(&id);
    let parent = parent.and_then(|(_, is)| is.parent.as_ref());
    let goal = Goal {
        follow,
        scene,
        target,
        front: front.ok_or("what it follows has no entity")?,
        parent: parent.map(|parent| parent.placement),
    };
    let now = goal.exact(kept, time);
    // All of them are asked for before anything is missing.
    let all = window(follow, time).into_iter();
    let all: Vec<_> = all.map(|(at, w)| (goal.exact(kept, at), w)).collect();
    let now = now?;
    let mut gone = [0.0; 3];
    for (at, w) in all {
        // All that counts together is a thirtieth.
        gone = add(gone, subtract(now, at?).map(|x| x * w * 30.0));
    }
    // What stands still is exactly there, because every difference is 0.
    let far = length(gone);
    let most = limit_of(follow);
    if !(far > 0.0 && most > 0.0) {
        return Ok((now, 0.0));
    }
    let late = most * tanh(far / most);
    Ok((subtract(now, gone.map(|x| x * (late / far))), late))
}

/// Where the ones that are heard have something. `before` is where the path has it, or whatever
/// is below, for the first of them. What is not as it says is noted in `say`.
pub(crate) fn lies(
    kept: &mut Kept,
    project: &Project,
    of: (SceneId, PlacementId),
    all: &[Heard],
    time: Time,
    before: impl FnOnce() -> Result<[f64; 3], String>,
    say: &mut Vec<String>,
) -> Result<[f64; 3], String> {
    let covered = all.first().is_none_or(|first| first.w < 1.0);
    let mut p = if covered { before()? } else { [0.0; 3] };
    let mut missing = None;
    for one in all {
        match followed(kept, project, of, one.follow, time) {
            Ok((x, _)) if one.w < 1.0 => {
                p = add(p, subtract(x, p).map(|x| x * one.w));
            }
            Ok((x, _)) => p = x,
            Err(why) => missing = missing.or(Some(why)),
        }
        let target = &one.follow.target;
        if target.placement.is_some() && (target.part.is_some() || !target.inside.is_empty()) {
            say.push("it follows the whole of it, and not the part yet".into());
        }
    }
    missing.map_or(Ok(p), Err)
}

impl Kept {
    /// What another one is like at a moment. `None` when that is not known yet, and then it is
    /// asked for.
    fn other(&mut self, at: Moment) -> Option<Rc<StillOne>> {
        let is = self.moments.get(&at).map(Rc::clone);
        if is.is_none() {
            self.open.push(at);
        }
        is
    }

    /// Looks again as long as something else has to be known first. It never calls itself, because
    /// a chain of things that follow each other can be very long: inside of it whatever is missing
    /// is only noted.
    pub(crate) fn until_known<T>(
        &mut self,
        project: &Project,
        mut look: impl FnMut(&mut Self) -> T,
    ) -> T {
        self.catch_up(project);
        if self.inside {
            return look(self);
        }
        // Only before the first look, or what is missing could go away again and again.
        if self.moments.len() > MOST {
            self.moments.clear();
        }
        loop {
            let is = look(self);
            if self.open.is_empty() {
                return is;
            }
            self.inside = true;
            while let Some(at) = self.open.last().copied() {
                let before = self.open.len();
                let is = (!self.moments.contains_key(&at)).then(|| self.stood(project, at));
                if self.open.len() > before {
                    continue;
                }
                self.open.pop();
                if let Some(is) = is {
                    #[cfg(test)]
                    (self.looked += 1);
                    self.moments.insert(at, Rc::new(is));
                }
            }
            self.inside = false;
        }
    }

    /// One placement, from what others are like at the same moment. Whatever comes out counts only
    /// when nothing was missing.
    fn stood(&mut self, project: &Project, (scene, id, turn, time): Moment) -> StillOne {
        let no = |why: &str| StillOne {
            spot: Err(why.into()),
            turned: Err(why.into()),
        };
        let order = self.order(project, scene);
        let Some(number) = order.number(id) else {
            return no("it is not there");
        };
        let grain = |turn| Grain { number, turn };
        let is_around = |turn| order.around.contains(&grain(turn));
        if is_around(turn) {
            return no(AROUND);
        }
        let mut others: Vec<(PlacementId, bool)> = Vec::new();
        for (id, turn) in order.needs[number].1.at_once(turn) {
            // One that is not in this scene is not there for whoever asks for it either.
            if order.number(id).is_none() {
                continue;
            }
            match others.binary_search_by_key(&id, |one| one.0) {
                Ok(n) => others[n].1 |= turn,
                Err(n) => others.insert(n, (id, turn)),
            }
        }
        let mut slots = Vec::new();
        for (id, turn) in &others {
            slots.push(self.other((scene, *id, *turn, time)).map(Slot::Still));
        }
        let Some(mut slots) = slots.into_iter().collect::<Option<Vec<_>>>() else {
            return no("");
        };
        let mut needs: Vec<_> = others
            .into_iter()
            .map(|(id, _)| (id, Needs::default()))
            .collect();
        let own = needs.partition_point(|(one, _)| *one < id);
        needs.insert(own, (id, Needs::default()));
        slots.insert(own, Slot::Here(0));
        let small = Order {
            needs,
            ..Order::default()
        };
        let row = [false, true].map(|turn| (Grain { number: 0, turn }, is_around(turn)));
        let part = Part {
            slots,
            here: vec![own],
            row: row[..1 + usize::from(turn)].to_vec(),
        };
        let mut found = |_| Found::of(project, scene, id);
        let mut is = Standing::new(self, (project, scene), (&small, &part), time, &mut found);
        let known = is.known().next();
        known.map_or_else(|| no(""), |(spot, turned)| StillOne { spot, turned })
    }
}

/// What the layer `at` of a placement says at `time` of the scene about where that is, in what it
/// goes along with, or else what is below it. `layer` is what stands there instead.
///
/// # Errors
/// When it cannot be calculated. The text says why.
pub fn said_at(
    project: &Project,
    id: PlacementId,
    (at, layer): (usize, &Layer),
    time: Time,
) -> Result<[f64; 3], String> {
    said(&mut Kept::default(), project, id, (at, layer), time)
}

fn said(
    kept: &mut Kept,
    project: &Project,
    id: PlacementId,
    (at, layer): (usize, &Layer),
    time: Time,
) -> Result<[f64; 3], String> {
    let (scene, is) = project.placements.get(&id).ok_or("it is not there")?;
    let (of, now) = ((*scene, id), Now::of(&is.clock, time));
    let written = || is.at.p.fixed().copied();
    let written = || written().ok_or_else(|| "its place changes with time".to_string());
    let below = project.motions.get(&of);
    let below = below.map(|motion| stack(motion, now.own, false, &mut Vec::new()));
    let below: Vec<_> = below.into_iter().flatten().collect();
    let below = below.into_iter().filter(|laid| laid.at < at);
    let below: Vec<Laid> = below.collect();
    let below = places(kept, project, of, &below, now, &written, None)?.p;
    let below = || below.map_or_else(written, Ok);
    let laid = [Laid { at, layer, w: 1.0 }];
    let mut is = places(kept, project, of, &laid, now, &below, None)?;
    match is.say.pop() {
        Some(why) if is.p.is_none() => Err(why),
        _ => is.p.map_or_else(below, Ok),
    }
}

/// The `offset` that what a layer follows at `time` needs, so that the layer says `p` then.
///
/// # Errors
/// When there is none. The text says why.
pub fn offset_for(
    project: &Project,
    id: PlacementId,
    (at, layer): (usize, &Layer),
    time: Time,
    p: [f64; 3],
) -> Result<[f64; 3], String> {
    let kept = &mut Kept::default();
    let mut layer = layer.clone();
    let position = layer.position.clone().unwrap_or_default();
    let (_, is) = project.placements.get(&id).ok_or("it is not there")?;
    let now = heard(&position, is.clock.own(time))
        .pop()
        .ok_or("it follows nothing then")?;
    let (span, mut offset) = (now.span, now.follow.offset.unwrap_or_default());
    let mut seen = |offset| {
        let position = layer.position.get_or_insert_default();
        let follow = match span {
            Some(n) => position.spans[n].follow.as_mut(),
            None => position.follow.as_mut(),
        };
        if let Some(follow) = follow {
            follow.offset = Some(offset);
        }
        said(kept, project, id, (at, &layer), time)
    };
    let mut is = seen(offset)?;
    for _ in 0..4 {
        // What a little more in each direction does. It can be turned, stretched and come in only
        // a part of the way, and with how far away it is it can also be later.
        let mut by = [[0.0; 3]; 3];
        for (axis, by) in by.iter_mut().enumerate() {
            let mut more = offset;
            more[axis] += 1e-3;
            *by = subtract(seen(more)?, is).map(|x| x * 1e3);
        }
        let why = "it has only begun to follow that, so its place does not say much yet";
        let little = by.iter().any(|by| length(*by) < 1e-3);
        let back = undone(&by).filter(|_| !little).ok_or(why)?;
        for _ in 0..4 {
            let far = subtract(p, is);
            if length(far) <= 1e-7 {
                return Ok(offset);
            }
            offset = add(offset, apply(&back, far));
            is = seen(offset)?;
        }
    }
    if length(subtract(p, is)) <= 1e-6 {
        Ok(offset)
    } else {
        Err("nobody knows from where it would have to follow that to be there".into())
    }
}

/// What a layer follows at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct FollowNow {
    /// The number of its span, and none for the one that is always so.
    pub span: Option<usize>,
    /// How far it is from where it would be exactly, in metres. Before that is less than 0.
    pub late: f64,
}

impl Kept {
    /// What a layer follows at `time`. `None` when it does not follow anything then.
    ///
    /// # Errors
    /// When it cannot be calculated. The text says why.
    pub fn follow_now(
        &mut self,
        project: &Project,
        id: PlacementId,
        layer: &Layer,
        time: Time,
    ) -> Result<Option<FollowNow>, String> {
        let (this, project) = self.all_in(project);
        let now = layer.position.as_ref().filter(|_| tells(layer, "position"));
        let Some((scene, is)) = project.placements.get(&id) else {
            return Ok(None);
        };
        let now = now.and_then(|position| heard(position, is.clock.own(time)).pop());
        let Some(now) = now else {
            return Ok(None);
        };
        let look = |kept: &mut Self| followed(kept, project, (*scene, id), now.follow, time);
        let (_, late) = this.until_known(project, look)?;
        let late = if now.follow.when == "early" {
            -late
        } else {
            late
        };
        let span = now.span;
        Ok(Some(FollowNow { span, late }))
    }
}
