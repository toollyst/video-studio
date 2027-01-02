//! The same moment of a scene once more with another camera, and a shot whose scene runs slower,
//! faster, back or not at all.

use kino_document::{Place, PlacementId, Shot, ShotId, Span, Speed, Step};
use kino_evaluate::{scene_time, speed_of};
use kino_math::{FrameRate, Time};

use crate::about::define;
use crate::commands::cut::subtract;
use crate::commands::shot::{Duplicate, can_take, duplicate};
use crate::commands::trim::rate_of;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Shows what a shot shows once more, right after it, with another camera.
    Command "shot.again" => again, Edit, Quick,
        ["다른 카메라로 한 번 더", "Show it again with another camera"] when ["shot"],
    Again {
        /// The new shot.
        id: ShotId = new,
        /// The one that is there already.
        shot: ShotId,
        /// The camera of its scene that the new one is taken with.
        camera: PlacementId,
    }

    /// Lets all of the scene in a shot run at one speed. What goes along with the shot is heard
    /// at the same picture as before.
    Command "shot.setTimeMap" => set_time_map, Edit, Quick,
        ["샷의 빠르기", "Change the speed of a shot"],
    SetTimeMap {
        /// The shot.
        shot: ShotId,
        /// How fast, as a fraction: [3,10] is 30 %. 0 stands still at its first picture, and
        /// below 0 it runs back, from its last picture to its first.
        rate: Speed => ["[3,10]", "[-1,1]", "[0,1]"],
        /// What stays: `action` is all that happens in it, and then it lasts longer or shorter,
        /// in whole frames. `length` is how long it is. Without it `action`.
        keep: Option<String> where ["action", "length"],
    }
}

fn again(work: &mut Work, Again { id, shot, camera }: Again) -> Done {
    can_take(work, shot, camera)?;
    let film = work.shot(shot)?.0;
    let after = None;
    duplicate(work, Duplicate { id, shot, after })?;
    work.set(Place::Shot(film, id), &[Step::Field("camera")], &camera)
}

/// How far the scene runs in this time, or how long it takes for that when `rate` is turned
/// around. Nothing here is ever that large.
fn run(time: i128, (above, below): (i128, i128)) -> i128 {
    let (above, below) = (above * below.signum(), below.abs());
    (2 * time * above + below).div_euclid(2 * below)
}

fn time(flicks: i128) -> Done<Time> {
    // Whoever counts on from there has some room left.
    let all = i64::try_from(flicks).ok();
    let fits = all.filter(|flicks| flicks.unsigned_abs() < 1 << 61);
    let long = || Refusal::range("nobody can count how long the shot would be");
    fits.map(Time::from_flicks).ok_or_else(long)
}

/// The map with which a shot begins at this moment of its scene and runs at one speed. How much
/// of its own time it skips stays, because some sounds count from there.
pub(super) fn steady(shot: &Shot, begins: Time, rate: Speed) -> Vec<Span> {
    let from = |t| Span {
        t: Some(t),
        rate,
        ..Span::default()
    };
    let mut now = shot.clone();
    now.time = vec![from(Time::default())];
    vec![from(subtract(begins, scene_time(&now, Time::default())))]
}

fn set_time_map(work: &mut Work, args: SetTimeMap) -> Done {
    let (film, shot) = work.shot(args.shot)?.clone();
    let frames: FrameRate = rate_of(work, film)?;
    let (above, below) = (i128::from(args.rate.0), i128::from(args.rate.1));
    let same = |is: Speed| i128::from(is.0) * below == above * i128::from(is.1);
    if speed_of(&shot).is_some_and(same) {
        return Ok(());
    }
    let frame = i128::from(frames.start_of(1).flicks());
    let at = |time| i128::from(scene_time(&shot, time).flicks());
    // All that it shows, from the earliest moment on. A picture lasts until the next one, so what
    // runs back begins one picture before the end of that.
    let (begins, ends) = (at(Time::default()), at(shot.length));
    let [low, high] = if ends >= begins {
        [begins, ends]
    } else {
        let step = begins - at(frames.start_of(1));
        [ends + step, begins + step]
    };
    let from = match above {
        0 => begins,
        1.. => low,
        _ => high - run(frame, (above.abs(), below)),
    };
    let lasts = args.keep.is_none_or(|keep| keep == "action") && above != 0 && high > low;
    let length = if lasts {
        let count = run(high - low, (below, above.abs() * frame));
        time(count.max(1).saturating_mul(frame))?;
        frames.start_of(count.max(1) as i64)
    } else {
        shot.length
    };

    let map = steady(&shot, time(from)?, args.rate);
    let place = Place::Shot(film, shot.id);
    if above != 0 && high > low {
        super::audio::carry(work, shot.id, |offset| {
            time(run(at(offset) - from, (below, above)))
        })?;
    }
    work.set(place, &[Step::Field("time")], &map)?;
    work.set(place, &[Step::Field("length")], &length)
}
