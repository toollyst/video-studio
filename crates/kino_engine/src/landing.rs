//! Where something comes to be that a hand lets go of in a picture.

use std::cell::RefCell;

use kino_commands::Refusal;
use kino_commands::others::LandingOf;
use kino_document::{Field, Json, Project};
use kino_evaluate::{Kept, LetGo};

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
