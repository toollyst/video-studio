use std::collections::BTreeSet;
use std::mem;

use kino_commands::others::{DragBegin, DragUpdate};
use kino_commands::{Args, Envelope, History, Refusal, names};
use kino_document::{Place, Project, ShotId};

/// A command that is still being decided, while a hand moves. Until the hand lets go, the
/// project only looks as if the command had been run. Then it is run once, as one step.
///
/// ```json
/// {"name":"drag.begin", "args":{"name":"placement.move"}, "by":"pe_me", "seenShot":"sh_…"}
/// {"name":"drag.update", "args":{"args":{"placement":"pl_…", "p":[1,0,2]}}, "by":"pe_me"}
/// {"name":"drag.commit", "by":"pe_me"}
/// {"name":"drag.cancel", "by":"pe_me"}
/// ```
///
/// Every update brings all arguments of the command, and only the last one counts. The shot
/// that was on screen in the beginning counts until the end.
#[derive(Debug, Default)]
pub struct Drag {
    held: Option<Held>,
    /// The records that looked different from what they are when somebody was last told.
    shown: Vec<Place>,
}

#[derive(Debug)]
struct Held {
    name: String,
    seen_shot: Option<ShotId>,
    last: Option<Envelope>,
}

impl Drag {
    /// Runs any command: one of the four above, or one for the history. Then `look` sees the
    /// project as it looks now, and which records look different.
    ///
    /// # Errors
    /// When it cannot be done. Then everything is as it was, except that a commit always ends
    /// the drag. What looks different after that is said with the next command.
    pub fn run<T>(
        &mut self,
        project: &mut Project,
        history: &mut History,
        envelope: Envelope,
        look: impl Fn(&Project, &BTreeSet<Place>) -> T,
    ) -> Result<T, Refusal> {
        let nothing = || Refusal::bad("nothing is being dragged");
        let places = match envelope.name.as_str() {
            "drag.begin" => {
                let DragBegin { name } = DragBegin::read(Args::new(envelope.args)?)?;
                if !names().any(|one| one == name) {
                    return Err(Refusal::bad(format!("there is no command \"{name}\"")));
                }
                let (seen_shot, last) = (envelope.seen_shot, None);
                self.held = Some(Held {
                    name,
                    seen_shot,
                    last,
                });
                Vec::new()
            }
            "drag.update" => {
                let DragUpdate { args } = DragUpdate::read(Args::new(envelope.args)?)?;
                let held = self.held.as_mut().ok_or_else(nothing)?;
                let update = Envelope {
                    name: held.name.clone(),
                    args,
                    seen_shot: held.seen_shot,
                    ..envelope
                };
                let before = &self.shown;
                // A command can be a thousand in one, so it is run once and no more.
                let (seen, now) = with(project, &update, |project, touched| {
                    let all = kino_math::set(before.iter().chain(touched).copied());
                    (look(project, &all), touched.to_vec())
                })?;
                (held.last, self.shown) = (Some(update), now);
                return Ok(seen);
            }
            "drag.commit" => {
                Args::new(envelope.args)?.end()?;
                let Held {
                    seen_shot, last, ..
                } = self.held.take().ok_or_else(nothing)?;
                match last {
                    Some(Envelope { name, args, .. }) => {
                        let command = Envelope {
                            name,
                            args,
                            seen_shot,
                            ..envelope
                        };
                        history.run(project, command)?
                    }
                    None => Vec::new(),
                }
            }
            "drag.cancel" => {
                Args::new(envelope.args)?.end()?;
                self.held = None;
                Vec::new()
            }
            _ => history.run(project, envelope)?,
        };
        let before = kino_math::set(places.into_iter().chain(mem::take(&mut self.shown)));
        let (seen, now) = self.look(project, |project, touched| {
            let all = kino_math::set(before.iter().chain(touched).copied());
            (look(project, &all), touched.to_vec())
        });
        self.shown = now;
        Ok(seen)
    }

    /// Lets `look` see the project as it looks with what is being dragged, and which records
    /// that changes. When it cannot be done any more, the project looks as it is.
    pub fn look<T>(&self, project: &mut Project, look: impl Fn(&Project, &[Place]) -> T) -> T {
        let last = self.held.as_ref().and_then(|held| held.last.as_ref());
        let seen = last.and_then(|last| with(project, last, &look).ok());
        seen.unwrap_or_else(|| look(project, &[]))
    }
}

fn with<T>(
    project: &mut Project,
    envelope: &Envelope,
    look: impl FnOnce(&Project, &[Place]) -> T,
) -> Result<T, Refusal> {
    #[cfg(test)]
    crate::tests::RAN.set(crate::tests::RAN.get() + 1);
    History::with(project, envelope, look)
}
