//! How time goes for one thing alone, for whoever asks at moments of its scene.

use kino_commands::Refusal;
use kino_commands::others::ClockOf;
use kino_document::{Clock, Field, Is, Json, PlacementId, Project};
use kino_math::Time;

use crate::ask::there;
use crate::outline::object;

/// The clock of something that is there.
pub fn clock_of(project: &Project, id: PlacementId) -> Result<&Clock, Refusal> {
    there(project, id)?;
    Ok(&project.placements[&id].1.clock)
}

/// The moment of the scene at which it comes to this one of its own time. When that stands still
/// nobody can say, and it stays as it is written.
pub fn seen(clock: &Clock, own: Time) -> Time {
    clock.seen_at(own).unwrap_or(own)
}

/// Answers `clock.of`.
pub fn answer_clock(project: &Project, args: ClockOf) -> Result<Json, Refusal> {
    let clock = clock_of(project, args.placement)?;
    let hold = clock.hold.iter().map(|hold| {
        object([
            ("at", hold.at.write()),
            ("t", clock.seen_at(hold.at).write()),
            ("len", hold.len.write()),
        ])
    });
    let step = clock.step.iter().map(|step| {
        object([
            ("range", step.range.write()),
            ("every", step.every.write()),
            ("fps", step.fps.write()),
        ])
    });
    Ok(object([
        ("shift", clock.shift.write()),
        ("rate", clock.rate.write()),
        ("hold", Is::List(hold.collect()).into()),
        ("step", Is::List(step.collect()).into()),
        ("own", clock.own(args.t).write()),
    ]))
}
