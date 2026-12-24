use kino_document::{Change, Json, Place, Step};

use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Puts a value into any field of any record.
    Command "value.set" => set, Edit, Quick, ["칸 하나 바꾸기", "Change any field"],
    SetValue {
        /// The id of the record, `pl_…/motion` for how something moves, or `project`.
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
    let change = work.project.change_of(at, &path, to)?;
    if let Change::Set { path, .. } = &change {
        may_change(at, path)?;
    }
    let before = work.project.loose(&[at]);
    work.change(change)?;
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
        (Place::Motion(..), [Step::Field(name @ "placement")])
        | (Place::Entity(_), [Step::Field(name @ "kind")])
        | (_, [.., Step::Field(name @ "id")]) => {
            Err(Refusal::bad(format!("\"{name}\" cannot change")))
        }
        _ => Ok(()),
    }
}
