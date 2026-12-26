//! The answer to `motion.follow`: what something follows, and how late it is.

use std::cell::RefCell;

use kino_commands::Refusal;
use kino_commands::others::FollowOf;
use kino_document::{Field, Follow, Is, Json, Project};
use kino_evaluate::{Kept, layer_of, limit_of};
use kino_math::{Time, length, subtract};

use crate::ask::there;
use crate::outline::{object, or_nothing, text};

pub fn follow_of(project: &Project, kept: &RefCell<Kept>, args: FollowOf) -> Result<Json, Refusal> {
    let (id, t) = (args.placement, args.t);
    there(project, id)?;
    let scene = project.placements[&id].0;
    let motion = project.motions.get(&(scene, id));
    let layer = motion.and_then(|motion| layer_of(motion, args.into));
    let position = layer.and_then(|layer| layer.position.as_ref());
    let is_gone = |follow: &Follow| {
        let target = follow.target.placement;
        let stands_in = |id| project.placements.get(&id).map(|(scene, _)| *scene);
        target.is_some_and(|id| stands_in(id) != Some(scene))
    };
    let one = |follow: &Follow, from: Option<Time>, end: Option<Time>, blend: Time| {
        object([
            ("from", from.write()),
            ("end", end.write()),
            ("blend", blend.write()),
            ("target", or_nothing(follow.target.placement)),
            ("targetGone", is_gone(follow).write()),
            ("part", or_nothing(follow.target.part.as_ref())),
            ("side", text(&follow.side)),
            ("distance", follow.distance.unwrap_or_default().write()),
            ("offset", follow.offset.unwrap_or_default().write()),
            ("soft", follow.soft.write()),
            ("when", text(&follow.when)),
            ("limit", follow.most.write()),
            ("limitIs", limit_of(follow).write()),
        ])
    };
    let always = position.and_then(|position| position.follow.as_ref());
    let spans = position.into_iter().flat_map(|position| &position.spans);
    let rows = spans.clone().enumerate().filter_map(|(n, span)| {
        let from = (!span.range.never_begins()).then_some(span.range.from);
        let is = one(span.follow.as_ref()?, from, span.range.end, span.blend);
        Some(object([("span", (n as i64).write()), ("is", is)]))
    });
    let rows = Is::List(rows.collect());

    let mut kept = kept.borrow_mut();
    let now = layer.map(|layer| kept.follow_now(project, id, layer, t));
    let (now, why) = match now {
        Some(Ok(now)) => (now, None),
        Some(Err(why)) => (None, Some(why)),
        None => (None, None),
    };
    let follow = now.as_ref().and_then(|now| match now.span {
        Some(n) => spans.clone().nth(n)?.follow.as_ref(),
        None => always,
    });
    let target = follow.and_then(|follow| follow.target.placement);
    let away = target.and_then(|target| {
        let [is, target] = [id, target].map(|id| kept.whereabouts(project, id, t));
        Some(length(subtract(is.ok()?.p, target.ok()?.p)))
    });
    let number = now.as_ref().map(|now| now.span.map_or(-1, |n| n as i64));
    Ok(object([
        ("now", number.write()),
        (
            "always",
            always.map_or(Is::Nothing.into(), |is| {
                one(is, None, None, Time::default())
            }),
        ),
        ("spans", rows.into()),
        ("away", away.write()),
        ("late", now.map_or(0.0, |now| now.late).write()),
        ("why", or_nothing(why)),
    ]))
}
