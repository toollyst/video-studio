use kino_document::PlacementId;
use kino_evaluate::{Foot, Ground, Kept, Through};
use kino_math::Time;

use super::line_up::Here;
use super::placement::{Move, go_to};
use crate::about::define;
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
    let Some(here) = Here::of(work, &these, t, film_t)? else {
        return Ok(());
    };
    let Here { scene, t, shot } = here;
    let project = &*work.project;
    let (mut all, mut rays) = (Kept::default(), Kept::default());
    let is =
        all.unlit(|all| all.evaluate_in_shot(project, shot, (scene, t), Through::Camera(None)));
    let (kept, seen) = all.in_shot(project, shot);
    let (mut ground, feet) = Ground::new(&mut rays, project, (scene, &is), &these);
    let mut goes = Vec::new();
    for (id, foot) in feet {
        let mut goes_to = || {
            here.free((kept, seen), id)?;
            let there = || kept.whereabouts(seen, id, t).map(|is| Foot::of_point(is.p));
            let foot = foot.map_or_else(there, Ok)?;
            let height = ground.under(&foot).ok_or("there is nothing under it")?;
            let way = [0.0, height - foot.at[1], 0.0];
            // Less is what was rounded off.
            if way[1].abs() <= 2e-6 {
                return Ok(None);
            }
            here.further((kept, seen), project, id, way).map(Some)
        };
        goes.push((id, goes_to()));
    }
    for (placement, to) in goes {
        match to {
            Ok(Some(p)) => go_to(work, Move { placement, p })?,
            Ok(None) => {}
            Err(why) => {
                work.left(placement, "ground", why);
            }
        }
    }
    Ok(())
}
