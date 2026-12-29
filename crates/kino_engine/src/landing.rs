//! Where something comes to be that a hand lets go of in a picture.

use std::cell::RefCell;

use kino_commands::Refusal;
use kino_commands::others::{LandingOf, SnapOf, StepOf};
use kino_document::{Field, Is, Json, Project};
use kino_evaluate::{Kept, LetGo, SnapTo, StepTo, apply, undone};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};

use crate::ask::there;
use crate::outline::{object, or_nothing, text};
use crate::pick::Which;

/// The answer to `view.landing`.
pub fn answer_landing(
    project: &Project,
    kept: &RefCell<Kept>,
    args: LandingOf,
) -> Result<Json, Refusal> {
    let kept = &mut *kept.borrow_mut();
    let how = LetGo {
        point: args.point,
        aspect: args.aspect,
        air: args.air.unwrap_or_default(),
        without: args.without,
        turn: args.turn.unwrap_or_default(),
        size: args.size.unwrap_or_default(),
        seed: args.seed.unwrap_or_default(),
    };
    if how.aspect <= 0.0 {
        return Err(Refusal::bad("\"aspect\" is not more than 0"));
    }
    if !(0.0..1.0).contains(&how.size) {
        return Err(Refusal::bad(
            "\"size\" is a part of its size: 0 or more, and below 1",
        ));
    }
    if !project.entities.contains_key(&args.entity) {
        return Err(Refusal::unknown(format!(
            "there is no entity {}",
            args.entity
        )));
    }
    args.camera.map_or(Ok(()), |id| there(project, id))?;
    let which = Which {
        film: (args.film, args.n),
        scene: (args.scene, args.t),
        shot: args.shot,
        through: Which::through(args.camera, args.view),
    };
    let is = which.at(project, kept)?.at;
    let to = kept.landing(project, &is, args.entity, &how);
    let to = to.map_err(Refusal::bad)?;
    Ok(object([
        ("p", to.p.write()),
        ("q", to.q.0.write()),
        ("s", [to.s; 3].write()),
        ("on", or_nothing(to.on)),
        ("side", text(to.side)),
    ]))
}

/// The answer to `view.step`.
pub fn answer_step(project: &Project, kept: &RefCell<Kept>, args: StepOf) -> Result<Json, Refusal> {
    let kept = &mut *kept.borrow_mut();
    let id = args.placement;
    if args.aspect <= 0.0 {
        return Err(Refusal::bad("\"aspect\" is not more than 0"));
    }
    there(project, id)?;
    args.camera.map_or(Ok(()), |id| there(project, id))?;
    let which = Which {
        film: (args.film, args.n),
        scene: (args.scene, args.t),
        shot: args.shot,
        through: Which::through(args.camera, args.view),
    };
    let seen = which.at(project, kept)?;
    let (scene, entity) = (project.placements[&id].0, project.placements[&id].1.entity);
    if seen.scene != Some(scene) {
        return Err(Refusal::bad(format!("{id} is not in this scene")));
    }
    let (kept, project) = kept.in_shot(project, seen.shot);
    let within = kept
        .whereabouts(project, id, seen.t)
        .map_err(Refusal::bad)?
        .within;
    let how = StepTo {
        point: args.point,
        aspect: args.aspect,
        nth: usize::try_from(args.nth.unwrap_or_default()).unwrap_or_default(),
        from: args.from.map(|p| within.map_or(p, |frame| frame.place(p))),
    };
    let to = kept.step(project, (scene, seen.t, &seen.at), id, &how);
    let to = to.map_err(Refusal::bad)?;
    let p = match within.map(|frame| (frame.p, undone(&frame.axes()))) {
        Some((_, None)) => {
            let why = "what it goes along with has no size then";
            return Err(Refusal::bad(why));
        }
        Some((at, Some(back))) => apply(&back, subtract(to.p, at)),
        None => to.p,
    };
    let meters = length(subtract(to.p, to.from));
    if !(meters.is_finite() && p.iter().all(|x| x.is_finite())) {
        return Err(Refusal::bad("that is too far away"));
    }
    let speed = project
        .entities
        .get(&entity)
        .map_or(1.0, |entity| entity.speed());
    let time = Time::from_flicks((meters / speed * FLICKS_PER_SECOND as f64) as i64);
    Ok(object([
        ("p", p.write()),
        ("at", to.p.write()),
        ("on", or_nothing(to.on)),
        ("meters", meters.write()),
        ("time", time.write()),
    ]))
}

/// The answer to `view.snap`.
pub fn answer_snap(project: &Project, kept: &RefCell<Kept>, args: SnapOf) -> Result<Json, Refusal> {
    let kept = &mut *kept.borrow_mut();
    if args.near <= 0.0 || args.grid.is_some_and(|grid| grid <= 0.0) {
        return Err(Refusal::bad("\"near\" and \"grid\" are more than 0"));
    }
    let these = args.placements;
    these.iter().try_for_each(|id| there(project, *id))?;
    args.camera.map_or(Ok(()), |id| there(project, id))?;
    let which = Which {
        film: (args.film, args.n),
        scene: (args.scene, args.t),
        shot: args.shot,
        through: Which::through(args.camera, args.view),
    };
    let seen = which.at(project, kept)?;
    let Some(scene) = seen.scene else {
        return Err(Refusal::bad("this shot has no scene"));
    };
    if let Some(id) = (these.iter()).find(|id| project.placements[*id].0 != scene) {
        return Err(Refusal::bad(format!("{id} is not in this scene")));
    }
    let how = SnapTo {
        to: args.to,
        near: args.near,
        grid: args.grid,
        things: args.things.unwrap_or_default(),
        along: args.along,
        flat: args.flat,
    };
    let (kept, project) = kept.in_shot(project, seen.shot);
    let is = kept.snap(project, (scene, seen.t, &seen.at), &these, &how);
    let is = is.map_err(Refusal::bad)?;
    let met = is.met.iter().map(|met| {
        object([
            ("placement", text(met.on)),
            ("middle", met.middle.write()),
            ("from", met.from.write()),
            ("to", met.to.write()),
        ])
    });
    Ok(object([
        ("p", is.p.write()),
        ("met", Is::List(met.collect()).into()),
    ]))
}
