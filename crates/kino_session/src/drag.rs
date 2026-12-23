use std::collections::BTreeSet;
use std::mem;

use kino_commands::{Args, Envelope, History, Refusal, names};
use kino_document::{Place, Project};

/// A command that is still being decided, while a hand moves. Until the hand lets go, the
/// project only looks as if the command had been run. Then it is run once, as one step.
///
/// ```json
/// {"name":"drag.begin", "args":{"name":"placement.move"}, "by":"pe_me"}
/// {"name":"drag.update", "args":{"args":{"placement":"pl_…", "p":[1,0,2]}}, "by":"pe_me"}
/// {"name":"drag.commit", "by":"pe_me"}
/// {"name":"drag.cancel", "by":"pe_me"}
/// ```
///
/// Every update brings all arguments of the command, and only the last one counts.
#[derive(Debug, Default)]
pub struct Drag {
    held: Option<Held>,
    /// The records that looked different from what they are when somebody was last told.
    shown: Vec<Place>,
}

#[derive(Debug)]
struct Held {
    name: String,
    last: Option<Envelope>,
}

impl Drag {
    /// Runs any command: one of the four above, or one for the history. Says which records
    /// look different now, see [`Drag::look`].
    ///
    /// # Errors
    /// When it cannot be done. Then everything is as it was, except that a commit always ends
    /// the drag. What looks different after that is said with the next command.
    pub fn run(
        &mut self,
        project: &mut Project,
        history: &mut History,
        envelope: Envelope,
    ) -> Result<BTreeSet<Place>, Refusal> {
        let nothing = || Refusal::bad("nothing is being dragged");
        let places = match envelope.name.as_str() {
            "drag.begin" => {
                let mut args = Args::new(envelope.args)?;
                let name: String = args.take("name")?;
                args.end()?;
                if !names().any(|one| one == name) {
                    return Err(Refusal::bad(format!("there is no command \"{name}\"")));
                }
                self.held = Some(Held { name, last: None });
                Vec::new()
            }
            "drag.update" => {
                let mut all = Args::new(envelope.args)?;
                let args = all.raw("args");
                let args = args.ok_or_else(|| Refusal::bad("\"args\" is missing"))?;
                all.end()?;
                let held = self.held.as_mut().ok_or_else(nothing)?;
                let update = Envelope {
                    name: held.name.clone(),
                    args,
                    ..envelope
                };
                History::with(project, &update, |_, _| ())?;
                held.last = Some(update);
                Vec::new()
            }
            "drag.commit" => {
                Args::new(envelope.args)?.end()?;
                match self.held.take().ok_or_else(nothing)?.last {
                    Some(Envelope { name, args, .. }) => {
                        let command = Envelope {
                            name,
                            args,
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
        let now = self.look(project, |_, touched| touched.to_vec());
        let before = mem::replace(&mut self.shown, now.clone());
        Ok(places.into_iter().chain(before).chain(now).collect())
    }

    /// Lets `look` see the project as it looks with what is being dragged, and which records
    /// that changes. When it cannot be done any more, the project looks as it is.
    pub fn look<T>(&self, project: &mut Project, look: impl Fn(&Project, &[Place]) -> T) -> T {
        let last = self.held.as_ref().and_then(|held| held.last.as_ref());
        let seen = last.and_then(|last| History::with(project, last, &look).ok());
        seen.unwrap_or_else(|| look(project, &[]))
    }
}
