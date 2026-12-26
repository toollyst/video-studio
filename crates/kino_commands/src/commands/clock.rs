//! How time goes for one thing alone.

use kino_document::{Hold, Place, PlacementId, Speed, Step, Stepped, range};
use kino_math::Time;

use super::early::keeps_looking;
use super::motion::{BRIEF, When};
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Says how time goes for one thing alone. Only what is said changes, and that as a whole.
    Command "clock.set" => set, Edit, Quick,
        ["제 시각", "How time goes for this one"] when ["placement"],
    SetClock {
        /// Whose time it is.
        placement: PlacementId,
        /// The moment of the scene at which its own time is 0. More lets it come later.
        shift: Option<Time> => ["352800000", "-352800000"],
        /// How fast its time goes: `[1,2]` is half as fast, less than 0 runs back, and 0 stands
        /// still.
        rate: Option<Speed> => ["[1,2]", "[-1,1]"],
        /// When it holds still. An empty list takes all of that away.
        hold: Option<Vec<Hold>> => ["[{\"at\":705600000,\"len\":117600000}]", "[]"],
        /// When it moves only every so many frames. An empty list lets it move in each.
        step: Option<Vec<Stepped>> => ["[{\"every\":2}]", "[{\"every\":3,\"fps\":[25,1],\"range\":[0,705600000]}]"],
    }

    /// Lets something hold still as it is at a moment. Then it goes on from there, so all that it
    /// does later comes later. Where it holds still already, it does so for longer.
    Command "clock.hold" => hold, Edit, Quick,
        ["여기서 멈칫", "Hold still here"] when ["placement", "here"],
    HoldHere {
        /// What holds still.
        placement: PlacementId,
        /// The moment of the scene.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// For how long, in the time of the scene.
        len: Time => ["117600000"],
    }
}

fn way(field: &'static str) -> [Step; 2] {
    ["clock", field].map(Step::Field)
}

fn set(work: &mut Work, args: SetClock) -> Done {
    keeps_looking(work, args.placement, |work| change(work, args))
}

fn change(work: &mut Work, args: SetClock) -> Done {
    let id = args.placement;
    let (scene, is) = work.placement(id)?;
    let (at, mut clock) = (Place::Placement(*scene, id), is.clock.clone());
    if let Some(shift) = args.shift {
        work.set(at, &way("shift"), &shift)?;
    }
    if let Some(rate) = args.rate {
        work.set(at, &way("rate"), &rate)?;
    }
    let nothing = args.shift.is_none() && args.rate.is_none();
    if nothing && args.hold.is_none() && args.step.is_none() {
        let why = "\"shift\", \"rate\", \"hold\" or \"step\" says what to change";
        return Err(Refusal::bad(why));
    }
    // Only what is said has to be right.
    (clock.hold, clock.step) = (Vec::new(), Vec::new());
    if let Some(hold) = args.hold {
        work.set(at, &way("hold"), &hold)?;
        clock.hold = hold;
    }
    if let Some(step) = args.step {
        work.set(at, &way("step"), &step)?;
        clock.step = step;
    }
    within(range::clock(&clock))
}

fn hold(work: &mut Work, args: HoldHere) -> Done {
    let id = args.placement;
    let when = When::own(work, id, args.t, args.film_t)?;
    when.placed()?;
    let (scene, is) = work.placement(id)?;
    let (at, mut clock) = (Place::Placement(*scene, id), is.clock.clone());
    clock.hold = vec![Hold {
        at: when.t,
        len: args.len,
        ..Hold::default()
    }];
    within(range::clock(&clock))?;
    let near = |hold: &Hold| hold.at.flicks().abs_diff(when.t.flicks()) <= BRIEF.unsigned_abs();
    let (new, mut all) = (clock.hold, is.clock.hold.clone());
    match all.iter_mut().find(|hold| near(hold)) {
        Some(there) => {
            let len = there.len.flicks().checked_add(args.len.flicks());
            let endless = || Refusal::range("it would hold still endlessly long");
            there.len = Time::from_flicks(len.ok_or_else(endless)?);
        }
        None => all.extend(new),
    }
    work.set(at, &way("hold"), &all)
}
