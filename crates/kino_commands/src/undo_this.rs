//! `history.undoThis`: takes back the last thing that was done to the chosen records, past
//! everything that was done to others since. Nothing in the history moves or goes away. It
//! becomes a new step, which can be taken back like any other.

use kino_document::{Change, Layer, Motion, Place, Placement, Project, Step};

use crate::args::Args;
use crate::envelope::{Code, Envelope, Refusal};
use crate::history::{Entry, History};
use crate::others::UndoThis;
use crate::work::Work;

impl History {
    pub(crate) fn undo_this(
        &mut self,
        project: &mut Project,
        envelope: Envelope,
    ) -> Result<Vec<Place>, Refusal> {
        let mut new = Entry::of(&envelope);
        let records = records(&envelope)?;

        // A step that was taken back this way and the one that did it add up to nothing.
        let taken: Vec<u64> = self.done().filter_map(|entry| entry.takes).collect();
        let paired = |entry: &Entry| entry.takes.is_some() || taken.contains(&entry.step);
        let about = |entry: &Entry| {
            let mut touched = entry.touched.iter();
            touched.any(|at| records.iter().any(|record| record.same(at)))
        };
        let this = self
            .done()
            .rev()
            .find(|entry| !paired(entry) && about(entry));
        let this = this
            .ok_or_else(|| Refusal::unknown("nothing that was done to this can be taken back"))?;
        this.belongs_to(&envelope)?;

        let later = || self.done().rev().take_while(|entry| entry.step > this.step);
        let meets = |entry: &&Entry| {
            let mut all = entry.other_way.iter();
            all.any(|change| {
                let mut own = this.other_way.iter();
                own.any(|own| {
                    own.meets(change) || hides(project, own, change) || hides(project, change, own)
                })
            })
        };
        if let Some(entry) = later().filter(|entry| !paired(entry)).find(meets) {
            return Err(came_later(entry, "changed the same thing"));
        }

        // Only what goes away can leave something behind that points at it.
        let deletes = |change: &Change| matches!(change, Change::Delete { .. });
        let loose = |project: &Project| match this.other_way.iter().any(deletes) {
            true => project.loose(&project.pointing()),
            false => project.loose(&this.touched),
        };
        let before = loose(project);
        let mut work = Work::new(project, None);
        let done = work.go_the_other_way(&this.other_way).map_err(|_| {
            // An id that was free then is used somewhere else now.
            let same = |entry: &&Entry| {
                let mut all = entry.touched.iter();
                all.any(|at| this.touched.iter().any(|own| own.same(at)))
            };
            let entry = later().find(same).or(later().next()).unwrap_or(this);
            came_later(entry, "is in the way")
        });
        let done = done.and_then(|()| {
            // Pairs with both steps after this one are as if they had never been.
            let counts = |entry: &&Entry| {
                !taken.contains(&entry.step) && entry.takes.is_none_or(|step| step < this.step)
            };
            for link in loose(work.project) {
                if before.contains(&link) {
                    continue;
                }
                let about = |at: &Place| at.same(&link.0) || at.same(&link.1);
                let mut later = later().filter(counts);
                // What nobody touched since was already loose before this step.
                if let Some(entry) = later.find(|entry| entry.touched.iter().any(about)) {
                    return Err(came_later(entry, "needs it"));
                }
            }
            Ok(())
        });
        new.takes = Some(this.step);
        let done = work.end(done)?;
        Ok(self.push(new, done, &project.usual))
    }
}

/// Whether the first is about how something moves and the second about where it stands. Where it
/// stands is only seen as long as nothing moves it.
fn hides(project: &Project, moves: &Change, stands: &Change) -> bool {
    let (Change::Set { at, path, to }, Place::Motion(..) | Place::WithinMotion(..)) =
        (stands, moves.at())
    else {
        return false;
    };
    let name = Some(&Step::Field("name"));
    let named = matches!(moves, Change::Set { path, .. } if path.last() == name);
    if named || only_turns(project, moves) || !moves.at().same(at) {
        return false;
    }
    let one = match at {
        Place::Placement(_, id) => project.placements.get(id).map(|(_, one)| one),
        Place::Within(_, id) => project.within.get(id).map(|(_, one)| one),
        _ => return false,
    };
    match path[..] {
        // A turn that was the first thing said about where it is takes all of that out again.
        [Step::Field("at")] if to.is_none() => {
            one.is_some_and(|one| one.at.p != Placement::default().at.p)
        }
        [Step::Field("at")] | [Step::Field("at"), Step::Field("p"), ..] => true,
        _ => false,
    }
}

/// Whether a change of a motion only says where something looks, and not where it is.
fn only_turns(project: &Project, moves: &Change) -> bool {
    let stays = |layer: &Layer| {
        let mut rig = layer
            .rig
            .iter()
            .flat_map(|rig| [&rig.base, &rig.arm, &rig.fix]);
        layer.position.is_none() && rig.all(|level| level.is_empty())
    };
    let no_path = |motion: &Motion| {
        let mut layers = motion.takes.iter().flat_map(|take| &take.layers);
        layers.all(stays)
    };
    match moves {
        Change::Set { path, .. } => match path.get(4..) {
            Some([Step::Field("rig"), Step::Field(level), ..]) => ["head", "hand"].contains(level),
            Some([Step::Field("facing"), ..]) => true,
            _ => false,
        },
        Change::Insert { is, .. } => is.clone().to().is_ok_and(|one: Layer| stays(&one)),
        Change::Create { is, .. } => is.clone().to().is_ok_and(|one| no_path(&one)),
        // It is still there, or the two meet anyway.
        Change::Delete {
            at: Place::Motion(scene, id),
        } => project.motions.get(&(*scene, *id)).is_some_and(no_path),
        _ => false,
    }
}

fn records(envelope: &Envelope) -> Result<Vec<Place>, Refusal> {
    let ids = UndoThis::read(Args::new(envelope.args.clone())?)?.records;
    if ids.is_empty() {
        return Err(Refusal::bad("\"records\" should not be empty"));
    }
    let record = |id: &String| {
        Place::of(id).ok_or_else(|| Refusal::bad(format!("\"{id}\" is not the id of a record")))
    };
    ids.iter().map(record).collect()
}

fn came_later(entry: &Entry, and: &str) -> Refusal {
    let say = format!("{entry} came later and {and}");
    Refusal::new(Code::LaterChange, say).fix("take that back first, or go back in the list")
}
