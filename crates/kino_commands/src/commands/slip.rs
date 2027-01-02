//! What a shot shows of its scene is moved, or where it stands between its neighbours, and what
//! comes before or after a moment is left out. All of that is where shots begin and end.

use kino_document::{FilmId, Place, ShotId, Speed, Step};
use kino_evaluate::{FilmFrames, scene_time, speed_of};
use kino_math::Time;

use crate::about::define;
use crate::commands::cut::{add, on_screen, subtract};
use crate::commands::shot::row;
use crate::commands::trim::{Roll, end, frames, gives, rate_of, roll, says_its_end, start};
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Lets a shot show what comes a bit later in its scene, or earlier. Where it stands in the
    /// film and how long it is stays, and so do all other shots. What goes along with the shot is
    /// heard at the same picture as before.
    Command "shot.slip" => slip, Edit, Quick,
        ["샷에 담긴 순간 밀기", "Show a bit later or earlier of the scene"] when ["shot"],
    Slip {
        /// The shot.
        shot: ShotId,
        /// How much later that is, in the time of the film. Below 0 it is earlier, and in a shot
        /// that runs backwards the other way round: it begins so much later in itself, which is
        /// earlier in its scene. It becomes whole frames. A shot that stands still shows a moment
        /// that is so much later.
        by: Time,
    }

    /// Lets a shot come a bit later in the film, or earlier, without any change in it. The one
    /// before it gets longer by that and the one after it shorter, or the other way round, and
    /// the film stays as long as it is. Of both at least one frame has to be left.
    Command "shot.slide" => slide, Edit, Quick,
        ["샷의 자리 밀기", "Let a shot come a bit later or earlier"] when ["shot"],
    Slide {
        /// The shot: neither the first nor the last one of the film.
        shot: ShotId,
        /// How much later it comes. Below 0 it is earlier. It becomes whole frames.
        by: Time,
    }

    /// Leaves out what a shot shows before or after this moment of the film. The cut is right
    /// before the frame that is on screen then, as with `shot.split`, and what comes after it
    /// moves up.
    Command "shot.trimTo" => trim_to, Edit, Quick,
        ["여기까지 버리기", "Leave out what comes before or after this"] when ["filmSeen"],
    TrimTo {
        /// The film.
        film: FilmId,
        /// The moment of the film.
        t: Time,
        /// `start` leaves out what comes before it, `end` that frame and what comes after it, and
        /// `near` what is shorter.
        side: String where ["start", "end", "near"],
    }

    /// Moves the cut between two shots to this moment of the film. The film stays as long as it
    /// is.
    Command "shot.rollTo" => roll_to, Edit, Quick,
        ["바뀌는 순간을 여기로", "Move the cut to this moment"] when ["joint"],
    RollTo {
        /// The shot before the cut.
        front: ShotId,
        /// The one right after it.
        back: ShotId,
        /// The moment of the film. The second shot begins with the frame that is on screen then.
        t: Time,
    }
}

fn slip(work: &mut Work, Slip { shot: id, by }: Slip) -> Done {
    let (film, shot) = work.shot(id)?.clone();
    let rate = rate_of(work, film)?;
    let by = frames(rate, rate.nearest_frame(by));
    if by == Time::default() {
        return Ok(());
    }
    let at = Place::Shot(film, id);
    if speed_of(&shot).is_some_and(|Speed(above, _)| above == 0) {
        let mut time = kino_evaluate::spans(&shot);
        time[0].t = Some(add(scene_time(&shot, Time::default()), by));
        return work.set(at, &[Step::Field("time")], &time);
    }
    work.set(at, &[Step::Field("time")], &says_its_end(&shot))?;
    work.set(at, &[Step::Field("skip")], &add(shot.skip, by))?;
    super::audio::shift(work, id, by)
}

/// The shots that are seen right before and after this one.
fn around(work: &Work, film: FilmId, id: ShotId) -> Done<[ShotId; 2]> {
    let on = |id: &ShotId| !work.project.shots[id].1.off;
    let row = row(work, film).into_iter().map(|(_, id)| id);
    let row: Vec<ShotId> = row.filter(on).collect();
    let at = row.iter().position(|is| *is == id);
    let at = at.ok_or_else(|| Refusal::bad("the shot is off"))?;
    let front = at.checked_sub(1).map(|at| row[at]);
    let both = front.zip(row.get(at + 1).copied());
    let both = both.map(|(front, back)| [front, back]);
    both.ok_or_else(|| {
        let why = "the first and the last shot of a film have nothing to slide along";
        Refusal::range(why).fix("shot.trim lets it begin or end elsewhere")
    })
}

fn slide(work: &mut Work, Slide { shot, by }: Slide) -> Done {
    let film = work.shot(shot)?.0;
    let [front, back] = around(work, film, shot)?;
    let rate = rate_of(work, film)?;
    let n = rate.nearest_frame(by);
    let [a, b] = [front, back].map(|id| work.project.shots[&id].1.clone());
    gives(rate, &a, n.saturating_neg())?;
    gives(rate, &b, n)?;
    let by = frames(rate, n);
    end(work, film, &a, by)?;
    start(work, film, &b, by)
}

fn trim_to(work: &mut Work, TrimTo { film, t, side }: TrimTo) -> Done {
    let (id, from) = on_screen(work, film, t)?;
    let shot = work.shot(id)?.1.clone();
    let rate = rate_of(work, film)?;
    let rest = subtract(shot.length, from);
    if side == "start" || side == "near" && from <= rest {
        return start(work, film, &shot, from);
    }
    gives(rate, &shot, rate.nearest_frame(rest))?;
    end(work, film, &shot, subtract(from, shot.length))
}

fn roll_to(work: &mut Work, RollTo { front, back, t }: RollTo) -> Done {
    let film = work.shot(back)?.0;
    let all = FilmFrames::of(work.project, film).map_err(Refusal::bad)?;
    let first = all.shots.iter().find(|is| is.shot == back);
    let first = first.map_or(0, |is| is.first);
    let by = frames(all.rate, all.rate.frame_at(t) - first);
    roll(work, Roll { front, back, by })
}
