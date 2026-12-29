use kino_document::{Order, Place, PlacementId, SceneId, Step};

use super::shot::make_room;
use crate::about::define;
use crate::envelope::Refusal;
use crate::names::Called;
use crate::shape::OrNull;
use crate::work::{Done, Work};

define! {
    /// Calls something in a scene differently from what it is made of, so that one of many has a
    /// name of its own.
    Command "placement.setLabel" => set_label, Edit, Quick,
        ["하나만 이름 바꾸기", "Give one its own name"] when ["placement"],
    SetLabel {
        /// What gets the name.
        placement: PlacementId,
        /// What it is called from now on. With nothing in it, it is called as before.
        label: Called,
    }

    /// Lets the camera see these, or not, and whether they throw a shadow. They stay where they
    /// are, and what goes along with them is still seen. A light that is not seen is off, and
    /// nothing throws a shadow that is not seen.
    Command "placement.setShow" => set_show, Edit, Quick,
        ["보이고 숨기기", "Show or hide"] when ["placement"],
    SetShow {
        /// What is seen or not.
        placements: Vec<PlacementId>,
        /// Whether the picture has them. Without it that stays.
        picture: Option<bool>,
        /// Whether they throw a shadow in the picture. Without it that stays.
        shadow: Option<bool>,
    }

    /// Puts something at another place in the list of its scene. In the pictures nothing changes.
    Command "placement.reorder" => reorder, Edit, Quick,
        ["목록에서 옮기기", "Move in the list of a scene"] when ["placement"],
    ReorderPlacement {
        /// What goes to another place.
        placement: PlacementId,
        /// What stands before it then, in the same scene. `null` is the beginning.
        after: OrNull<PlacementId>,
    }
}

fn set_label(
    work: &mut Work,
    SetLabel {
        placement: id,
        label,
    }: SetLabel,
) -> Done {
    let scene = work.placement(id)?.0;
    let at = Place::Placement(scene, id);
    if label.0.is_empty() {
        return work.clear(at, "label");
    }
    work.set(at, &[Step::Field("label")], &label.0)
}

fn set_show(work: &mut Work, args: SetShow) -> Done {
    if args.picture.is_none() && args.shadow.is_none() {
        return Err(Refusal::bad("it needs \"picture\" or \"shadow\""));
    }
    for id in &args.placements {
        let (scene, one) = work.placement(*id)?;
        let at = Place::Placement(*scene, *id);
        let was = [
            ("picture", one.show.picture, args.picture),
            ("shadow", one.show.shadow, args.shadow),
        ];
        for (name, is, to) in was {
            if let Some(to) = to.filter(|to| *to != is) {
                work.set(at, &[Step::Field("show"), Step::Field(name)], &to)?;
            }
        }
    }
    Ok(())
}

fn reorder(work: &mut Work, args: ReorderPlacement) -> Done {
    let id = args.placement;
    let scene = work.placement(id)?.0;
    let mut row = row(work, scene);
    let was = row.iter().position(|(_, one)| *one == id);
    row.retain(|(_, one)| *one != id);
    let at = match args.after.0 {
        None => 0,
        Some(after) if after == id => return Err(Refusal::bad("it cannot come after itself")),
        Some(after) => {
            work.placement(after)?;
            let at = row.iter().position(|(_, one)| *one == after);
            at.ok_or_else(|| Refusal::bad(format!("{after} is in another scene")))? + 1
        }
    };
    // There it is already.
    if was == Some(at) {
        return Ok(());
    }
    let order = [Step::Field("order")];
    let new = make_room(&row, at, |one, to| {
        work.set(Place::Placement(scene, one), &order, to)
    })?;
    work.set(Place::Placement(scene, id), &order, &new)
}

/// All of a scene, from the first to the last.
fn row(work: &Work, scene: SceneId) -> Vec<(Order, PlacementId)> {
    let all = work.project.placements.iter();
    let all = all.filter(|(_, (of, _))| *of == scene);
    let mut row: Vec<_> = all.map(|(id, (_, one))| (one.order.clone(), *id)).collect();
    kino_math::sort_by(&mut row, Ord::cmp);
    row
}
