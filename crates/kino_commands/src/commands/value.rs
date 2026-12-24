use kino_document::{Change, Edit, Json, Place, Step, too_long};

use crate::about::define;
use crate::envelope::{Code, Refusal};
use crate::work::{Done, Work};

define! {
    /// Puts a value into any field of any record.
    Command "value.set" => set, Edit, Quick, ["칸 하나 바꾸기", "Change any field"],
    SetValue {
        /// The id of the record, `pl_…/motion` for how something moves, `cd_…` for the text of a
        /// program, or `project`.
        of: String => ["\"project\""],
        /// Names and numbers that lead to the field. The first entry of a list is 0.
        path: Vec<Json> => ["[\"name\"]"],
        /// As it stands in the file. Without it the field has its usual value again. A list gets
        /// longer or shorter only as a whole.
        to: Option<Json> => ["\"A\""],
    }
}

fn set(work: &mut Work, SetValue { of, path, to }: SetValue) -> Done {
    let at = work.project.place(&of);
    let at = at.ok_or_else(|| Refusal::unknown(format!("there is no {of}")))?;
    let text = to.as_ref().and_then(|to| to.is.text()).map(String::from);
    let change = work.project.change_of(at, &path, to)?;
    if let Change::Set { path, .. } = &change {
        may_change(at, path)?;
    }
    if let (Place::Code(..), Some(text)) = (at, text)
        && let Some(line) = too_long(&text)
    {
        let why = format!("line {line} of the code goes past 256 KB, more than there can be");
        return Err(Refusal::range(why));
    }
    let before = work.project.loose(&[at]);
    let entity = match at {
        Place::Entity(id) => work.project.entities.get(&id).cloned(),
        _ => None,
    };
    work.change(change)?;
    if let Some(before) = entity {
        let now = work.entity(before.id)?;
        let slots = |edits: &[Edit]| edits.iter().map(|edit| edit.slot.clone()).collect();
        let [old, new]: [Vec<String>; 2] = [slots(&before.edits), slots(&now.edits)];
        if let Some([edit, later]) = now.wrong_order().filter(|_| old != new) {
            let name = |edit: &Edit| format!("\"{}\" {}", edit.slot, edit.id);
            let why = format!("{} has to come before {}", name(edit), name(later));
            return Err(Refusal::new(Code::WrongSlot, why));
        }
        // A text without its program could not be found any more.
        let gone = before.code.iter().map(|code| code.id);
        let gone = gone.filter(|id| now.code.iter().all(|code| code.id != *id));
        let gone: Vec<_> = gone.map(|id| (before.id, id)).collect();
        for (entity, id) in gone {
            if work.project.codes.contains_key(&(entity, id)) {
                work.delete(Place::Code(entity, id))?;
            }
        }
    }
    let mut now = work.project.loose(&[at]).into_iter();
    match now.find(|link| !before.contains(link)) {
        Some((_, to)) => Err(Refusal::unknown(format!("there is no {}", to.id()))),
        None => Ok(()),
    }
}

/// What a record calls itself stands in other places too, and a number that a shot had is never
/// given again.
fn may_change(at: Place, path: &[Step]) -> Done {
    match (at, path) {
        (Place::Shot(..), [Step::Field(name @ "number"), ..])
        | (Place::Film(_), [Step::Field(name @ "retiredNumbers"), ..]) => {
            let why = format!("\"{name}\" cannot change here");
            Err(Refusal::bad(why).fix("shot.setNumber changes the number of a shot"))
        }
        (Place::Motion(..) | Place::WithinMotion(..), [Step::Field(name @ "placement")])
        | (Place::Entity(_), [Step::Field(name @ "kind")])
        | (_, [.., Step::Field(name @ "id")]) => {
            Err(Refusal::bad(format!("\"{name}\" cannot change")))
        }
        _ => Ok(()),
    }
}
