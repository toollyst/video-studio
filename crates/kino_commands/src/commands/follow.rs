//! What goes where something else goes, a little late, exactly or before it.

use kino_document::{
    Change, During, Field, Follow, Layer, LayerId, Place, PlacementId, Position, PositionSpan,
    SceneId, Step, TakeId, Target,
};
use kino_evaluate::{Now, SIDES, WHENS, follows, heard, offset_for, said_at};
use kino_math::Time;

use super::facing::says_nothing_but;
use super::motion::{BRIEF, New, Spot, When, add_layer, points};
use crate::about::define;
use crate::args::{missing, within};
use crate::envelope::Refusal;
use crate::shape::OrNull;
use crate::work::{Done, Work, there, tidy};

/// Over how many seconds something comes late when nobody says it. With a car, somebody who walks
/// and somebody who runs to and fro, a camera behind them shook the least with this, of all that
/// kept them within a tenth of the picture from where they should be.
const SOFT: f64 = 0.5;
/// How long it takes to change over to something at another place, in flicks.
const BLEND: i64 = kino_math::FLICKS_PER_SECOND / 2;

define! {
    /// Lets something go where something else goes, or stay in the world from a moment on. Only
    /// what is said changes. Without a side, a distance and an offset it is where it was at that
    /// moment, and goes along from there.
    Command "camera.follow" => follow, Edit, Quick,
        ["따라가기", "Follow something"] when ["placement"],
    FollowIt {
        /// What follows: a camera, or anything else.
        placement: PlacementId,
        /// `follow`, which it is without this, `world` to follow nothing from here on, and `off`
        /// to take away what it follows there.
        kind: Option<String> where ["follow", "world", "off"],
        /// What it follows. Needed for the first time.
        target: Option<PlacementId>,
        /// Which part of that. So far it follows the whole of it.
        part: Option<String>,
        /// On which side of that it is, as seen from there. An empty one does not turn with it.
        side: Option<String> where ["", "back", "front", "left", "right"],
        /// How far away on that side, in meters.
        distance: Option<f64> => ["6"],
        /// How much further it is, in meters: to the right, up and back with a side, and along
        /// the axes it stands in without one.
        offset: Option<[f64; 3]> => ["[0,1.5,0]"],
        /// Over how many seconds it comes after that, or before.
        soft: Option<f64> => ["1"],
        /// A little too late, exactly there, or ahead of it.
        when: Option<String> where ["late", "exact", "early"],
        /// How many meters it can be too late at most. `null` is a tenth of how far it is away.
        limit: Option<OrNull<f64>> => ["0.3"],
        /// `true` lets it do so from the moment on, and leaves what is before that as it is. While
        /// its own time holds still, that is as soon as it goes on.
        from_here as "fromHere": Option<bool>,
        /// Or which of those that begin at a moment is changed, from 0. Without both what it
        /// always follows.
        span: Option<i64>,
        /// The moment of the scene at which it stays where it is. Without one the beginning.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// How long it takes to change over to it.
        blend: Option<Time>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
    }
}

/// Which of the things that a layer follows.
#[derive(Clone, Copy)]
enum Which {
    Always,
    Span(usize),
    /// One that is not there yet, before this one.
    New(usize),
}

fn follow(work: &mut Work, args: FollowIt) -> Done {
    let id = args.placement;
    let (scene, clock) = (work.placement(id)?.0, work.placement(id)?.1.clock.clone());
    let kind = args.kind.as_deref().unwrap_or("follow");
    if !["follow", "world", "off"].contains(&kind) {
        return Err(Refusal::bad(format!("nothing is \"{kind}\" here")).fix("follow, world or off"));
    }
    let is_then = args.t.is_some() || args.film_t.is_some();
    let when = is_then.then(|| When::own(work, id, args.t, args.film_t));
    let when = when.transpose()?;
    let motion = work.project.motions.get(&(scene, id));
    let spot = Spot::into(motion, args.into)?;
    let layer = motion.zip(spot).and_then(|(motion, spot)| spot.is(motion));
    if layer.is_some_and(|layer| layer.mode != "over") {
        let why = "this layer adds to what is below it, so it cannot follow anything";
        return Err(Refusal::bad(why).fix("choose a layer that covers"));
    }
    let position = layer.and_then(|layer| layer.position.clone());
    let position = position.unwrap_or_default();
    let is_from_here = args.from_here == Some(true);
    // When its own moment is seen first.
    let begins = |own: Time| {
        if clock.runs_back() || clock.stands_still() {
            return Now::by(&clock, own).scene;
        }
        let [from, _] = clock.during([own, Time::from_flicks(i64::MAX)]);
        Time::from_flicks(from.max(0))
    };
    let apart = |a: Time, b: Time| a.flicks().abs_diff(b.flicks());
    let near = BRIEF.unsigned_abs();
    // Where one begins that is new. What is said while its own time holds still, or waits for a
    // frame, begins right after that, or it would change what was before.
    let from = when.as_ref().map_or(Time::default(), |when| {
        let [t, since] = [when.now().scene, begins(when.t)].map(Time::flicks);
        let waits = t.saturating_sub(since) > BRIEF;
        Time::from_flicks(when.t.flicks().saturating_add(waits.into()))
    });
    let which = match (args.span, is_from_here) {
        (Some(_), true) => return Err(Refusal::bad("either \"span\" or \"fromHere\", not both")),
        (Some(n), false) => {
            let n = usize::try_from(n)
                .ok()
                .filter(|n| *n < position.spans.len());
            Which::Span(there(n, "span", args.span.unwrap_or_default())?)
        }
        (None, true) => {
            let when = when.as_ref().ok_or_else(|| missing("t"))?;
            when.placed()?;
            if clock.runs_back() {
                let why = "its own time runs back, so what begins from here on would end here";
                return Err(Refusal::bad(why).fix("let its time go forward first: clock.set"));
            }
            // Nor is one the same that begins on the other side of where it holds still.
            let is_here = |span: &PositionSpan| {
                let is = span.range.from;
                let seen = apart(begins(is), begins(from)) as f64 * clock.times();
                when.is(is) && seen <= (apart(is, from) + near) as f64
            };
            let here = position.spans.iter().position(is_here);
            let before = |span: &&PositionSpan| span.range.from <= from;
            let next = position.spans.iter().take_while(before).count();
            here.map_or(Which::New(next), Which::Span)
        }
        (None, false) => Which::Always,
    };
    let was = match which {
        Which::Always => position.follow.as_ref(),
        Which::Span(n) => position.spans[n].follow.as_ref(),
        Which::New(_) => None,
    };
    if kind == "off" {
        let (Some(motion), Some(spot), Some(_)) = (motion, spot, was) else {
            return Err(Refusal::unknown("it does not follow anything there"));
        };
        let motion = motion.clone();
        return take_away(work, (scene, id), &motion, spot, which);
    }
    if kind == "world" && matches!(which, Which::Always) {
        let why = "it only stays in the world from a moment on";
        return Err(Refusal::bad(why).fix("say \"fromHere\", or \"off\" to follow nothing at all"));
    }

    let mut is = was.cloned().unwrap_or_else(|| Follow {
        soft: SOFT,
        ..Follow::default()
    });
    let target = match (kind, args.target) {
        ("world", None) => None,
        ("world", Some(_)) => return Err(Refusal::bad("the world has no \"target\"")),
        (_, None) if was.is_none() => return Err(missing("target")),
        (_, None) => is.target.placement,
        (_, target) => target,
    };
    if let Some(target) = args.target {
        if target == id {
            return Err(Refusal::bad("it cannot follow itself"));
        }
        if work.placement(target)?.0 != scene {
            return Err(Refusal::bad(format!("{target} stands in another scene")));
        }
    }
    let is_other = was.is_none() || target != is.target.placement;
    if is_other {
        is.target = Target {
            placement: target,
            ..Target::default()
        };
    }
    is.target.part = args.part.or(is.target.part);
    for (name, said, known, to) in [
        ("side", &args.side, &SIDES[..], &mut is.side),
        ("when", &args.when, &WHENS[..], &mut is.when),
    ] {
        let Some(said) = said else { continue };
        if !known.contains(&said.as_str()) {
            let known: Vec<_> = known.iter().map(|name| format!("\"{name}\"")).collect();
            let why = format!("nobody knows the {name} \"{said}\"");
            return Err(Refusal::bad(why).fix(known.join(", ")));
        }
        to.clone_from(said);
    }
    let is_placed = args.side.is_some() || args.distance.is_some() || args.offset.is_some();
    is.distance = args.distance.or(is.distance);
    is.offset = args.offset.map(tidy).or(is.offset);
    is.soft = args.soft.unwrap_or(is.soft);
    if let Some(limit) = args.limit {
        is.most = limit.0;
    }
    within(kino_document::range::follow(&is))?;

    // At which moment nothing changes, and what it did up to then.
    let at = layer
        .zip(motion)
        .and_then(|(layer, motion)| motion.layers().iter().position(|one| one.id == layer.id));
    let at = at.unwrap_or_else(|| motion.map_or(0, |motion| motion.layers().len()));
    if is_other && !is_placed {
        let first = || match which {
            Which::Always => Time::default(),
            Which::Span(n) => begins(position.spans[n].range.from),
            Which::New(_) => begins(from),
        };
        let said = when.as_ref().filter(|_| !is_from_here);
        let t = said.map_or_else(first, |when| when.now().scene);
        let mut before = position.clone();
        before.spans.truncate(match which {
            Which::Always => 0,
            Which::Span(n) => n + 1,
            Which::New(n) => n,
        });
        let only = |position| Layer {
            position: Some(position),
            ..Layer::default()
        };
        let p = said_at(work.project, id, (at, &only(before)), t).map_err(Refusal::bad)?;
        (is.side, is.distance, is.offset) = (String::new(), None, None);
        let follow = Some(is.clone());
        let alone = only(Position {
            follow,
            ..Position::default()
        });
        let offset = offset_for(work.project, id, (at, &alone), t, p).map_err(Refusal::bad)?;
        is.offset = Some(tidy(offset));
    }

    let to = Place::Motion(scene, id);
    let was_kept = was.is_some_and(|was| was.side.is_empty() && was.distance.is_none());
    let position = match which {
        Which::Always => {
            if args.blend.is_some() {
                let why = "what it always follows does not change over from anything";
                return Err(Refusal::bad(why).fix("say \"fromHere\" or \"span\""));
            }
            Position {
                follow: Some(is),
                ..position
            }
        }
        Which::Span(n) => {
            let mut position = position;
            let span = &mut position.spans[n];
            let is_moved = is_placed && was_kept && span.blend == Time::default();
            let blend = args.blend.or(is_moved.then_some(Time::from_flicks(BLEND)));
            span.blend = blend.unwrap_or(span.blend);
            span.follow = Some(is);
            position
        }
        Which::New(n) => {
            let blend = if is_placed { BLEND } else { 0 };
            let span = PositionSpan {
                range: During { from, end: None },
                blend: args.blend.unwrap_or(Time::from_flicks(blend)),
                follow: Some(is),
                ..PositionSpan::default()
            };
            let mut position = position;
            position.spans.insert(n, span);
            position
        }
    };
    if position
        .spans
        .iter()
        .any(|span| span.blend < Time::default())
    {
        return Err(Refusal::range("\"blend\" is no less than no time"));
    }
    let Some(spot) = spot.filter(|_| layer.is_some()) else {
        let layer = Layer {
            position: Some(position),
            ..Layer::default()
        };
        let range = [Time::default(); 2];
        let new = New::of(motion);
        return add_layer(work, to, layer, None, range, new, (args.take, args.layer));
    };
    let path = |rest: &[Step]| [&spot.layer()[..], &[Step::Field("position")], rest].concat();
    if layer.is_some_and(|layer| layer.position.is_none()) {
        return work.set(to, &path(&[]), &position);
    }
    match which {
        Which::Always => work.set(to, &path(&[Step::Field("follow")]), &position.follow),
        Which::Span(n) => {
            let rest = [Step::Field("spans"), Step::At(n)];
            work.set(to, &path(&rest), &position.spans[n])
        }
        Which::New(index) => work.change(Change::Insert {
            at: to,
            path: path(&[Step::Field("spans")]),
            index,
            is: position.spans[index].write(),
        }),
    }
}

/// Its path counts again, or what it followed before.
fn take_away(
    work: &mut Work,
    (scene, id): (SceneId, PlacementId),
    motion: &kino_document::Motion,
    spot: Spot,
    which: Which,
) -> Done {
    let at = Place::Motion(scene, id);
    let layer = spot.is(motion);
    let position = layer.and_then(|layer| layer.position.as_ref());
    let is_all = position.is_some_and(|position| {
        let all = position.spans.len() + usize::from(position.follow.is_some());
        all == 1 && position.path.is_none() && position.axes.is_none() && position.raw.is_none()
    });
    let mut path = [&spot.layer()[..], &[Step::Field("position")]].concat();
    if is_all {
        if says_nothing_but(motion, &["position"]) {
            return work.delete(at);
        }
        return work.change(Change::Set { at, path, to: None });
    }
    if let Which::Span(index) = which {
        path.push(Step::Field("spans"));
        return work.change(Change::Remove { at, path, index });
    }
    path.push(Step::Field("follow"));
    work.change(Change::Set { at, path, to: None })
}

/// The way to one that a layer follows.
pub fn way_to(spot: Spot, span: Option<usize>) -> Vec<Step> {
    let mut path = [&spot.layer()[..], &[Step::Field("position")]].concat();
    if let Some(n) = span {
        path.extend([Step::Field("spans"), Step::At(n)]);
    }
    path.push(Step::Field("follow"));
    path
}

/// When the layer follows something then, it follows that from elsewhere now, so that the layer
/// says `p` then. Says whether it does.
pub fn pull(
    work: &mut Work,
    (scene, id): (SceneId, PlacementId),
    spot: Option<Spot>,
    now: Now,
    p: impl FnOnce(&Work, &Layer) -> Done<[f64; 3]>,
) -> Done<bool> {
    let motion = work.project.motions.get(&(scene, id));
    let Some((motion, spot)) = motion.zip(spot) else {
        return Ok(false);
    };
    let Some(layer) = spot.is(motion).filter(|layer| layer.mode == "over") else {
        return Ok(false);
    };
    let is = layer.position.as_ref();
    let is = is.and_then(|position| Some(heard(position, now.own).pop()?.span));
    let Some(span) = is else {
        return Ok(false);
    };
    let at = motion.layers().iter().position(|one| one.id == layer.id);
    let at = (at.unwrap_or_default(), layer);
    let p = p(work, layer)?;
    let offset = offset_for(work.project, id, at, now.scene, p).map_err(Refusal::bad)?;
    let path = [&way_to(spot, span)[..], &[Step::Field("offset")]].concat();
    work.set(Place::Motion(scene, id), &path, &tidy(offset))?;
    Ok(true)
}

/// Before this one goes away: whoever follows it stays where it was in the end, or by the time
/// when it would have followed something else.
pub fn stay_there(work: &mut Work, scene: SceneId, id: PlacementId, last: Time) -> Done {
    let mut all = Vec::new();
    for ((at, own_id), motion) in &work.project.motions {
        if *at != scene || *own_id == id {
            continue;
        }
        for spot in Spot::every(motion) {
            let Some((n, layer)) = spot.is(motion).map(|layer| (spot.number(), layer)) else {
                continue;
            };
            let Some(position) = layer.position.as_ref().filter(|_| follows(layer)) else {
                continue;
            };
            let spans = position.spans.iter().enumerate();
            let spans = spans.filter_map(|(n, span)| Some((Some(n), span.follow.as_ref()?)));
            let base = position.follow.iter().map(|follow| (None, follow));
            for (span, follow) in base.chain(spans) {
                if follow.target.placement != Some(id) {
                    continue;
                }
                let after = span.map_or(0, |n| n + 1);
                let next = position.spans.get(after).map(|span| span.range.from);
                let range = span.map(|n| position.spans[n].range);
                let ends = [range.and_then(|range| range.end), next];
                let end = ends.into_iter().flatten().min();
                // When that is in the scene, also of one whose own time runs back.
                let from = range.map_or(i64::MIN, |range| range.from.flicks());
                let own = [from, end.map_or(i64::MAX, Time::flicks)].map(Time::from_flicks);
                let Some((_, stands)) = work.project.placements.get(own_id) else {
                    continue;
                };
                let until = Time::from_flicks(stands.clock.during(own)[1]);
                // When it comes late, it is there only after what it follows has stopped.
                let soft = (follow.soft * kino_math::FLICKS_PER_SECOND as f64) as i64;
                let last = Time::from_flicks(last.flicks().saturating_add(soft));
                let time = last.min(until);
                let alone = Layer {
                    position: Some(Position {
                        follow: Some(follow.clone()),
                        ..Position::default()
                    }),
                    ..Layer::default()
                };
                let p = said_at(work.project, *own_id, (n, &alone), time);
                let stood = || stands.at.p.fixed().copied();
                let offset = p.ok().or_else(stood).map(tidy);
                let new = Follow {
                    target: Target::default(),
                    side: String::new(),
                    offset,
                    ..follow.clone()
                };
                all.push((*own_id, way_to(spot, span), new));
            }
        }
    }
    let mut all = all.into_iter();
    all.try_for_each(|(own, path, is)| work.set(Place::Motion(scene, own), &path, &is))
}

/// All that something follows in its motion, whichever layer says so.
pub fn all_of(layer: &mut Layer) -> impl Iterator<Item = &mut Follow> {
    let position = layer.position.iter_mut();
    position.flat_map(|position| {
        let spans = position.spans.iter_mut();
        let spans = spans.filter_map(|span| span.follow.as_mut());
        position.follow.iter_mut().chain(spans)
    })
}

/// Whether a layer says where something is: with a path, with keys along an axis, or because it
/// follows something.
pub fn says_where(layer: &Layer) -> bool {
    !points(layer).is_empty() || layer.going().is_some() || follows(layer)
}
