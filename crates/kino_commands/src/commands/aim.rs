use kino_document::{Body, Field, Is, LayerId, PlacementId, PointId, TakeId, View};
use kino_evaluate::Kept;
use kino_math::{Quat, Time, add, length, subtract};

use super::entity::{SetBody, set_body};
use super::keys::{Ids, has_keys, say_value};
use super::motion::When;
use super::spin::{Now, TurnBy, turn_by};
use crate::about::define;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Puts and turns a camera so that it sees this from there at a moment, whatever carries it.
    /// When it moves, only this moment of its path and of its angles is another one then.
    Command "camera.aim" => aim, Edit, Quick, ["구도 잡기", "Aim a camera"] when ["aimed"],
    Aim {
        /// The camera in the scene.
        camera: PlacementId,
        /// The place in the world from which it sees then, in meters. Without it, it stays there.
        p: Option<[f64; 3]> => ["[0,1.6,5]"],
        /// How it is turned in the world then. With `[0,0,0,1]` it looks along -z.
        q: Option<[f64; 4]> => ["[0,0,0,1]"],
        /// How long its lens is, in mm. It is the same at all times, unless keys say it.
        lens: Option<f64>,
        /// Whether one that looks where its path goes, or at something else, is turned by hand
        /// from now on. It begins as it is turned at this moment.
        by_hand as "byHand": Option<bool>,
        /// The moment of the scene. Needed when it moves or is turned over time.
        t: Option<Time> => ["705600000"],
        /// Instead of `t` the moment of the film, as the shot on screen shows it.
        film_t as "T": Option<Time>,
        /// The layer that says so. Without it the uppermost that was made by hand.
        into: Option<LayerId>,
        /// Needed when nothing moves it yet.
        take: Option<TakeId> = new,
        /// Needed when nobody moved it by hand yet.
        layer: Option<LayerId> = new,
        /// Needed when it goes to another place and there is no point at this moment yet.
        point: Option<PointId> = new,
        /// Needed when the path begins earlier with this.
        start: Option<PointId> = new,
    }
}

/// Less far than this it stays where it is: what is less was only rounded off. In meters.
const STAYS: f64 = 5e-7;
/// The same for how it is turned, in degrees.
const LOOKS: f64 = 1e-9;

fn aim(work: &mut Work, args: Aim) -> Done {
    let id = args.camera;
    let ids = Ids {
        into: args.into,
        take: args.take,
        layer: args.layer,
        point: args.point,
        start: args.start,
    };
    let now = Now::of(work, id, args.t, args.film_t)?;
    if let Some(lens) = args.lens {
        set_lens(work, &now, lens, ids)?;
    }
    if let Some(q) = args.q {
        let to = Quat(q).unit();
        let to = to.ok_or_else(|| Refusal::range("\"q\" needs a length to be a direction"))?;
        let is = Quat(sees(work, &now)?.q);
        let (around, by) = way_of(to * is.back());
        if by > LOOKS || args.by_hand == Some(true) {
            let args = TurnBy {
                placement: id,
                by,
                axis: None,
                around: Some(around),
                about: None,
                whole: None,
                by_hand: args.by_hand,
                t: args.t,
                film_t: args.film_t,
                into: args.into,
                take: args.take,
                layer: args.layer,
                point: args.point,
                start: args.start,
            };
            turn_by(work, args)?;
        }
    }
    if let Some(p) = args.p {
        // What is between its place and its lens has turned along.
        let way = subtract(p, sees(work, &now)?.p);
        if length(way) > STAYS {
            Now::of(work, id, args.t, args.film_t)?.go(work, &|p| add(p, way), false, ids)?;
        }
    }
    Ok(())
}

/// From where the camera sees at that moment, in the shot on screen.
fn sees(work: &Work, now: &Now) -> Done<View> {
    let project = &*work.project;
    let shot = work.seen.and_then(|shot| project.shots.get(&shot));
    let shot = shot.filter(|(_, shot)| shot.scene == Some(now.scene));
    let mut kept = Kept::default();
    let (kept, seen) = kept.in_shot(project, shot.map(|(_, shot)| shot.id));
    let view = kept.view_at(seen, now.scene, now.id, now.t);
    view.map_err(|why| Refusal::bad(format!("nobody knows what {} sees then: {why}", now.id)))
}

/// Around what a turn goes, and by how many degrees. That is never more than half around.
fn way_of(turn: Quat) -> ([f64; 3], f64) {
    let Quat([x, y, z, w]) = turn;
    let side = if w < 0.0 { -1.0 } else { 1.0 };
    let way = [x, y, z].map(|x| x * side);
    let far = length(way);
    if far == 0.0 {
        return ([0.0, 1.0, 0.0], 0.0);
    }
    let by = 2.0 * kino_math::atan2(far, w.abs());
    (way.map(|x| x / far), by.to_degrees())
}

fn set_lens(work: &mut Work, now: &Now, lens: f64, ids: Ids) -> Done {
    const LENS: &str = "body.lens";
    if has_keys(work, now.id, LENS, ids.into)? {
        let when = When::own(work, now.id, Some(now.t), None)?;
        return say_value(work, now.id, LENS, &when, &lens.write(), ids);
    }
    let entity = work.placement(now.id)?.1.entity;
    let Body::Camera(is) = &work.entity(entity)?.body else {
        return Err(Refusal::bad(format!("{} is not a camera", now.id)));
    };
    let why = || Refusal::bad("something else says how long its lens is");
    is.lens.fixed().ok_or_else(why)?;
    let body = Is::Object(vec![("lens".into(), lens.write())]).into();
    set_body(work, SetBody { entity, body })
}
