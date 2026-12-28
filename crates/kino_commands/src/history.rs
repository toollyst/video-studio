use std::collections::{BTreeSet, VecDeque};
use std::fmt;

use kino_document::{Change, Is, Json, Place, Project};

use crate::args::Args;
use crate::commands;
use crate::envelope::{Code, Envelope, Refusal};
use crate::others::GoTo;
use crate::shared::run_asked;
use crate::work::{Left, Work, Worked};

/// So many steps always stay, however big they are.
const KEPT: usize = 200;
/// Older ones go as soon as all together are bigger than this, in bytes.
const LIMIT: usize = 64 << 20;

/// What was done to one project since it was opened, and what was taken back again.
#[derive(Debug)]
pub struct History {
    pub(crate) entries: VecDeque<Entry>,
    /// How many of them are done. The others were taken back.
    pub(crate) done: usize,
    /// The number of the newest step there ever was.
    last: u64,
    pub(crate) bytes: usize,
    pub(crate) limit: usize,
    logged: Option<Logged>,
    left: Vec<Left>,
    /// What the last command says of the layers that it made into others.
    baked: Vec<Json>,
}

/// What a command changed, for whoever keeps a journal.
#[derive(Clone, Debug)]
pub struct Logged {
    /// The command.
    pub said: Box<str>,
    /// The records it changed.
    pub touched: Vec<Place>,
    /// What does the new step once more, from the first change to the last. `None` when no step
    /// is new and only others are done now, up to [`History::at`].
    pub forth: Option<Vec<Change>>,
}

impl Default for History {
    fn default() -> Self {
        Self {
            entries: VecDeque::new(),
            done: 0,
            last: 0,
            bytes: 0,
            limit: LIMIT,
            logged: None,
            left: Vec::new(),
            baked: Vec::new(),
        }
    }
}

/// One step.
#[derive(Debug)]
pub struct Entry {
    /// Counted from 1. No number is ever used twice.
    pub step: u64,
    /// The command that made it. As a text, because that takes the least memory.
    pub said: Box<str>,
    /// What to call it: the name of the command, or the one a batch was given.
    pub name: Box<str>,
    /// Who did it.
    pub by: Box<str>,
    /// When, in milliseconds since 1970.
    pub when: Option<i64>,
    /// What leads to the other side: back while it is done, forth when it was taken back.
    pub(crate) other_way: Box<[Change]>,
    /// The records it changed.
    pub touched: Box<[Place]>,
    /// The step that `history.undoThis` took back with this one.
    pub takes: Option<u64>,
    /// How it was last taken back or done again, if it ever was.
    pub turned: Option<Box<Turned>>,
}

/// Who took a step back or did it again.
#[derive(Debug)]
#[allow(missing_docs)]
pub struct Turned {
    pub name: Box<str>,
    pub by: Box<str>,
    pub when: Option<i64>,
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
        let by = envelope.by.clone();
        let done = self.done_by(project, envelope);
        done.map_err(|refusal| refusal.told(&by))
    }

    fn done_by(
        &mut self,
        project: &mut Project,
        envelope: Envelope,
    ) -> Result<Vec<Place>, Refusal> {
        (self.logged, self.left, self.baked) = (None, Vec::new(), Vec::new());
        sees(project, &envelope)?;
        let to = match envelope.name.as_str() {
            "history.undo" | "history.redo" => {
                Args::new(envelope.args.clone())?.end()?;
                match envelope.name.as_str() {
                    "history.undo" => self.done.saturating_sub(1),
                    _ => (self.done + 1).min(self.entries.len()),
                }
            }
            "history.goTo" => {
                let args = Args::new(envelope.args.clone())?;
                self.after(GoTo::read(args)?.step)?
            }
            "history.undoThis" => return self.undo_this(project, envelope),
            _ => {
                let entry = Entry::of(&envelope);
                let mut work = Work::new(project, envelope.seen_shot);
                let done = run_asked(&mut work, &envelope);
                let done = done.and_then(|()| commands::last_shots(&mut work));
                return Ok(self.push(entry, work.end(done)?));
            }
        };
        self.go(project, to, &envelope)
    }

    /// Lets `look` see the project as it would be after a command, and which records the
    /// command changes. Afterwards the project is as it was, so nobody is asked about a camera
    /// that several shots are taken with.
    ///
    /// # Errors
    /// When the command cannot be done. Those that begin with `history.` never can here.
    pub fn with<T>(
        project: &mut Project,
        envelope: &Envelope,
        look: impl FnOnce(&Project, &[Place]) -> T,
    ) -> Result<T, Refusal> {
        sees(project, envelope)?;
        let mut work = Work::new(project, envelope.seen_shot);
        let done = commands::run(&mut work, &envelope.name, envelope.args.clone());
        if let Err(refusal) = done.and_then(|()| work.check()) {
            work.take_back();
            return Err(refusal.told(&envelope.by));
        }
        let touched = work.touched();
        let seen = look(work.project, &touched);
        work.take_back();
        Ok(seen)
    }

    /// The steps that are done, the last one at the end.
    pub fn done(&self) -> impl DoubleEndedIterator<Item = &Entry> + ExactSizeIterator {
        self.entries.range(..self.done)
    }

    /// The steps that were taken back, the next one to do again first.
    pub fn undone(&self) -> impl DoubleEndedIterator<Item = &Entry> + ExactSizeIterator {
        self.entries.range(self.done..)
    }

    /// How many steps are done when the one with this number is the last of them.
    fn after(&self, step: i64) -> Result<usize, Refusal> {
        if step == 0 {
            return Ok(0);
        }
        let found = u64::try_from(step).ok();
        let found =
            found.and_then(|step| self.entries.binary_search_by_key(&step, |e| e.step).ok());
        found
            .map(|at| at + 1)
            .ok_or_else(|| Refusal::unknown(format!("there is no step {step} in the list")))
    }

    /// Takes back or does again until `to` steps are done.
    fn go(
        &mut self,
        project: &mut Project,
        to: usize,
        who: &Envelope,
    ) -> Result<Vec<Place>, Refusal> {
        let mut passed = self.entries.range(self.done.min(to)..self.done.max(to));
        passed.try_for_each(|entry| entry.belongs_to(who))?;
        let steps: Vec<usize> = match to < self.done {
            true => (to..self.done).rev().collect(),
            false => (self.done..to).collect(),
        };
        let mut touched = BTreeSet::new();
        // Nothing is written down before all of them went the other way. When one cannot, those
        // before it come back.
        let mut others: Vec<Box<[Change]>> = Vec::new();
        let broken = project.broken().clone();
        for step in &steps {
            let mut work = Work::new(project, None);
            let done = work.go_the_other_way(&self.entries[*step].other_way);
            match work.end_anyway(done) {
                Ok(done) => {
                    touched.extend(done.touched);
                    others.push(done.back.into());
                }
                Err(refusal) => {
                    let mut work = Work::new(project, None);
                    for other in others.iter().rev() {
                        work.go_the_other_way(other)?;
                    }
                    project.set_broken(broken);
                    return Err(refusal);
                }
            }
        }
        for (step, other) in steps.into_iter().zip(others) {
            let entry = &mut self.entries[step];
            self.bytes -= entry.bytes();
            entry.other_way = other;
            entry.turned = Some(Box::new(Turned {
                name: who.name.as_str().into(),
                by: who.by.as_str().into(),
                when: who.when,
            }));
            self.bytes += entry.bytes();
        }
        self.done = to;
        let touched: Vec<_> = touched.into_iter().collect();
        if !touched.is_empty() {
            self.logged = Some(Logged {
                said: who.write().into(),
                touched: touched.clone(),
                forth: None,
            });
        }
        Ok(touched)
    }

    /// What the last command changed, once. `None` when it changed nothing.
    pub fn take_logged(&mut self) -> Option<Logged> {
        self.logged.take()
    }

    /// What the last command left as it was, once.
    pub fn take_left(&mut self) -> Vec<Left> {
        std::mem::take(&mut self.left)
    }

    /// What the last command says of the layers that it made into others, once. The answer has it
    /// as `baked`.
    pub fn take_baked(&mut self) -> Vec<Json> {
        std::mem::take(&mut self.baked)
    }

    /// The number of the newest step there ever was.
    #[must_use]
    pub fn last(&self) -> u64 {
        self.last
    }

    /// Every step up to this number is done, and none after it.
    #[must_use]
    pub fn at(&self) -> u64 {
        let first = self.undone().next().map_or(0, |entry| entry.step - 1);
        self.done().last().map_or(first, |entry| entry.step)
    }

    /// The history as it was when somebody wrote it down: the steps in their order, how many of
    /// them are done, and the number of the newest there ever was.
    #[must_use]
    pub fn restore(entries: Vec<Entry>, done: usize, last: u64) -> Self {
        Self {
            done: done.min(entries.len()),
            last,
            bytes: entries.iter().map(Entry::bytes).sum(),
            entries: entries.into(),
            ..Self::default()
        }
    }

    /// Adds a step, which ends what could be done again. Gives back the records it changed.
    pub(crate) fn push(&mut self, entry: Entry, done: Worked) -> Vec<Place> {
        self.baked = done.baked;
        let touched = done.touched;
        self.left = done.left;
        if done.back.is_empty() {
            return touched;
        }
        self.logged = Some(Logged {
            said: entry.said.clone(),
            touched: touched.clone(),
            forth: Some(done.forth),
        });
        while self.entries.len() > self.done {
            let undone = self.entries.pop_back();
            self.bytes -= undone.map_or(0, |entry| entry.bytes());
        }
        self.last += 1;
        let entry = Entry {
            step: self.last,
            other_way: done.back.into(),
            touched: touched.as_slice().into(),
            ..entry
        };
        self.bytes += entry.bytes();
        self.entries.push_back(entry);
        while self.entries.len() > KEPT && self.bytes > self.limit {
            let oldest = self.entries.pop_front();
            self.bytes -= oldest.map_or(0, |entry| entry.bytes());
        }
        self.done = self.entries.len();
        touched
    }
}

/// Why nothing in this project can change, when a newer version made a part of it.
#[must_use]
pub fn newer(project: &Project) -> Option<Refusal> {
    let refusal = Refusal::new(Code::ReadOnly, project.read_only()?);
    Some(refusal.fix("open it with a newer version of Kopfkino"))
}

/// The project has to be one that can change, and the shot that was on screen has to be there.
fn sees(project: &Project, envelope: &Envelope) -> Result<(), Refusal> {
    newer(project).map_or(Ok(()), Err)?;
    match envelope.seen_shot {
        Some(shot) if !project.shots.contains_key(&shot) => {
            Err(Refusal::unknown(format!("there is no shot {shot}")))
        }
        _ => Ok(()),
    }
}

impl Entry {
    /// A step that has not done anything yet.
    pub(crate) fn of(envelope: &Envelope) -> Self {
        let given = match &envelope.args.is {
            Is::Object(all) if envelope.name == "batch" => all.iter().find(|(is, _)| is == "name"),
            _ => None,
        };
        let name = given.and_then(|(_, name)| name.is.text());
        Self {
            step: 0,
            said: envelope.write().into(),
            name: name.unwrap_or(&envelope.name).into(),
            by: envelope.by.as_str().into(),
            when: envelope.when,
            other_way: [].into(),
            touched: [].into(),
            takes: None,
            turned: None,
        }
    }

    /// A step as somebody wrote it down. `other_way` takes it back when it is done, and does it
    /// again when it was taken back. Both are made from the last change to the first.
    ///
    /// # Errors
    /// When `said` is no command.
    pub fn restore(
        step: u64,
        said: &str,
        takes: Option<u64>,
        turned: Option<Turned>,
        other_way: Vec<Change>,
    ) -> Result<Self, Refusal> {
        let mut touched = Vec::new();
        for change in &other_way {
            if !touched.contains(&change.at()) {
                touched.push(change.at());
            }
        }
        Ok(Self {
            step,
            takes,
            turned: turned.map(Box::new),
            other_way: other_way.into(),
            touched: touched.into(),
            ..Self::of(&Envelope::of(Json::read_wrapped(said)?)?)
        })
    }

    /// What takes it back while it is done, to be made from the last change to the first.
    #[must_use]
    pub fn other_way(&self) -> &[Change] {
        &self.other_way
    }

    /// The command that made it.
    ///
    /// # Errors
    /// Never, unless the command was put together by hand and could not have been read.
    pub fn envelope(&self) -> Result<Envelope, Refusal> {
        Envelope::read(&self.said)
    }

    /// A person may take back everything, a program only what it did itself.
    pub(crate) fn belongs_to(&self, who: &Envelope) -> Result<(), Refusal> {
        if who.by.starts_with("pe_") || *who.by == *self.by {
            return Ok(());
        }
        let say = format!("{self} was done by {}", self.by);
        Err(Refusal::new(Code::NotYours, say).fix("ask a person to do this"))
    }

    /// The memory it takes.
    pub(crate) fn bytes(&self) -> usize {
        let changes = size_of_val(&*self.other_way);
        let inside: usize = self.other_way.iter().map(Change::heap).sum();
        let turned = self.turned.as_ref().map_or(0, |turned| {
            size_of::<Turned>() + turned.name.len() + turned.by.len()
        });
        let texts = self.said.len() + self.name.len() + self.by.len();
        size_of::<Self>() + texts + changes + inside + size_of_val(&*self.touched) + turned
    }
}

/// `"placement.move" (step 12)`
impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "\"{}\" (step {})", self.name, self.step)
    }
}
