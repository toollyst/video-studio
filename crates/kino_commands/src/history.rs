use kino_document::{Change, Place, Project};

use crate::args::Args;
use crate::commands;
use crate::envelope::{Envelope, Refusal};
use crate::work::Work;

/// What was done to one project since it was opened, and what was taken back again.
#[derive(Debug, Default)]
pub struct History {
    entries: Vec<Entry>,
    /// How many of them are done. The others were taken back.
    done: usize,
}

/// One step.
#[derive(Debug)]
pub struct Entry {
    /// The command that made it.
    pub envelope: Envelope,
    /// What leads to the other side: back while it is done, forth when it was taken back.
    other_way: Vec<Change>,
}

impl History {
    /// Runs a command and says which records are different now. Everything goes through here,
    /// also taking back. A command that changes nothing makes no step.
    ///
    /// # Errors
    /// When the command cannot be done. Then nothing has changed, here and in the project.
    pub fn run(
        &mut self,
        project: &mut Project,
        envelope: Envelope,
    ) -> Result<Vec<Place>, Refusal> {
        if let Some(shot) = envelope.seen_shot
            && !project.shots.contains_key(&shot)
        {
            return Err(Refusal::unknown(format!("there is no shot {shot}")));
        }
        let forth = match envelope.name.as_str() {
            "history.undo" => false,
            "history.redo" => true,
            name => {
                let mut work = Work::new(project, envelope.seen_shot);
                let done = commands::run(&mut work, name, envelope.args.clone());
                let (other_way, touched) = work.end(done)?;
                if !other_way.is_empty() {
                    self.entries.truncate(self.done);
                    self.entries.push(Entry {
                        envelope,
                        other_way,
                    });
                    self.done += 1;
                }
                return Ok(touched);
            }
        };
        Args::new(envelope.args)?.end()?;
        let at = if forth {
            Some(self.done)
        } else {
            self.done.checked_sub(1)
        };
        let Some(entry) = at.and_then(|at| self.entries.get_mut(at)) else {
            return Ok(Vec::new());
        };
        let mut work = Work::new(project, None);
        let mut changes = entry.other_way.iter().rev().cloned();
        let done = changes.try_for_each(|change| work.change(change));
        let (other_way, touched) = work.end(done)?;
        entry.other_way = other_way;
        self.done = if forth { self.done + 1 } else { self.done - 1 };
        Ok(touched)
    }

    /// The steps that are done, the last one at the end.
    #[must_use]
    pub fn done(&self) -> &[Entry] {
        &self.entries[..self.done]
    }

    /// The steps that were taken back, the next one to do again first.
    #[must_use]
    pub fn undone(&self) -> &[Entry] {
        &self.entries[self.done..]
    }
}
