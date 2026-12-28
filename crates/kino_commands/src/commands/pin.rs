use kino_document::{Place, PlacementId, SceneId, Step};

use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

const PINNED: [Step; 1] = [Step::Field("pinned")];

define! {
    /// Pins these: from then on nobody can move, change or take them out by accident, and a press
    /// goes through them to what is behind. How they move stays too, and is still seen. What goes
    /// along with something else goes on doing that. They can still be called something else, and
    /// what they are made of can change.
    Command "placement.pin" => pin, Edit, Quick, ["고정하기", "Pin"] when ["placement"],
    Pin {
        /// What stays as it is.
        placements: Vec<PlacementId>,
    }

    /// Lets these go again. They are as they were when they were pinned.
    Command "placement.unpin" => unpin, Edit, Quick, ["고정 풀기", "Let go"] when ["placement"],
    Unpin {
        /// What can be changed again.
        placements: Vec<PlacementId>,
    }

    /// Pins everything else in a scene, but no cameras, lights and sounds.
    Command "placement.pinOthers" => pin_others, Edit, Quick,
        ["나머지를 세트로", "Pin all others"] when ["placement"],
    PinOthers {
        /// What stays free, all in one scene. How it is until now does not change.
        keep: Vec<PlacementId>,
    }
}

fn pin(work: &mut Work, args: Pin) -> Done {
    all(work, &args.placements, true)
}

fn unpin(work: &mut Work, args: Unpin) -> Done {
    all(work, &args.placements, false)
}

fn all(work: &mut Work, these: &[PlacementId], to: bool) -> Done {
    for id in these {
        let (scene, one) = work.placement(*id)?;
        // Once is enough, also for the one that is named twice.
        if one.pinned != to {
            work.set(Place::Placement(*scene, *id), &PINNED, &to)?;
        }
    }
    Ok(())
}

fn pin_others(work: &mut Work, PinOthers { keep }: PinOthers) -> Done {
    let scene = one_scene(work, &keep)?;
    let project = &*work.project;
    let free = |entity| {
        let entity = project.entities.get(entity);
        entity.is_some_and(|is| {
            ["camera", "light"].contains(&&*is.kind)
                || ["camera", "light", "sound"].contains(&&*is.category)
        })
    };
    let others = project.placements.iter().filter(|(id, (of, one))| {
        *of == scene && !one.pinned && !keep.contains(id) && !free(&one.entity)
    });
    let others: Vec<_> = others.map(|(id, _)| *id).collect();
    all(work, &others, true)
}

/// The scene in which all of these stand.
fn one_scene(work: &Work, these: &[PlacementId]) -> Done<SceneId> {
    let mut scene = None;
    for id in these {
        let here = work.placement(*id)?.0;
        if *scene.get_or_insert(here) != here {
            return Err(Refusal::bad("these stand in different scenes"));
        }
    }
    scene.ok_or_else(|| Refusal::bad("\"keep\" says what stays free, and there is nothing in it"))
}
