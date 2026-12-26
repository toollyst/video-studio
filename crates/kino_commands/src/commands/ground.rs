use kino_document::PlacementId;
use kino_evaluate::{Foot, Ground, Kept, Through, apply, that_count, undone};
use kino_math::{Time, add};

use super::parent::moment;
use super::placement::{Move, go_to, not_fixed};
use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Puts each of these on what is right under it, with all that goes along with it. It goes
    /// straight down from its middle until the lowest of it stands on the first surface there.
    /// What it is sunk into it comes out of. What is all inside of something, as in a room, stands
    /// on the floor of that. They never stand on each other, and what goes along with another one
    /// of them only goes with that. A path comes along as a whole. What has nothing under it
    /// stays where it is.
    Command "placement.toGround" => to_ground, Edit, Quick,
        ["바닥에 내리기", "To the ground"] when ["placement", "here"],
    ToGround {
        /// What goes there, all in one scene.
        placements: Vec<PlacementId>,
        /// The moment of the scene at which it stands there. Without one the beginning.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
    }
}

fn to_ground(work: &mut Work, args: ToGround) -> Done {
    let ToGround {
        placements: these,
        t,
        film_t,
    } = args;
    let mut scene = None;
    for id in &these {
        let here = work.placement(*id)?.0;
        if *scene.get_or_insert(here) != here {
            return Err(Refusal::bad("these stand in different scenes"));
        }
    }
    let Some(scene) = scene else {
        return Ok(());
    };
    let t = moment(work, t, film_t)?;
    let project = &*work.project;
    let shot = work.seen.and_then(|shot| project.shots.get(&shot));
    let shot = shot.filter(|(_, shot)| shot.scene == Some(scene));
    let shot = shot.map(|(_, shot)| shot.id);
    let (mut all, mut rays) = (Kept::default(), Kept::default());
    let is = all.evaluate_in_shot(project, shot, (scene, t), Through::Camera(None));
    let (kept, seen) = all.in_shot(project, shot);
    let (mut ground, feet) = Ground::new(&mut rays, project, (scene, &is), &these);
    let mut goes = Vec::new();
    for (id, foot) in feet {
        let mut goes_to = || {
            let (_, one) = &project.placements[&id];
            let p = *one.at.p.fixed().ok_or_else(|| not_fixed().say)?;
            let motion = seen.motions.get(&(scene, id)).into_iter();
            for layer in motion.flat_map(that_count) {
                if kept.follow_now(seen, id, layer, t)?.is_some() {
                    return Err("what it follows says where it is".into());
                }
            }
            let there = |kept: &mut Kept| kept.whereabouts(seen, id, t);
            let foot = foot.map_or_else(|| there(kept).map(|is| Foot::of_point(is.p)), Ok)?;
            let height = ground.under(&foot).ok_or("there is nothing under it")?;
            let way = [0.0, height - foot.at[1], 0.0];
            // Less is what was rounded off.
            if way[1].abs() <= 2e-6 {
                return Ok(None);
            }
            let within = match one.parent {
                Some(_) => there(kept)?.within,
                None => None,
            };
            let way = match within.map(|frame| undone(&frame.axes())) {
                Some(None) => return Err("what it goes along with has no size then".into()),
                Some(Some(back)) => apply(&back, way),
                None => way,
            };
            Ok(Some(add(p, way)))
        };
        goes.push((id, goes_to()));
    }
    for (placement, to) in goes {
        match to {
            Ok(Some(p)) => go_to(work, Move { placement, p })?,
            Ok(None) => {}
            Err(why) => {
                let why: String = why;
                work.left(placement, "ground", why);
            }
        }
    }
    Ok(())
}
