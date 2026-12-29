//! Where a shot begins and ends. The scene stays where it is: every picture that is seen before
//! and after shows the same moment of it, and what is heard with it goes along.

use kino_document::{FilmId, Is, Json, Place, Shot, ShotId, Step};
use kino_evaluate::{longer, moves_until, scene_time, spans};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::about::define;
use crate::commands::cut::{add, neighbours, subtract};
use crate::commands::shot::row;
use crate::envelope::Refusal;
use crate::work::{Done, Work};

/// How long the last shot of a film goes on after the last thing that moves.
const REST: i64 = 3 * FLICKS_PER_SECOND;
/// Two moments that are no further apart are the same one, reckoned in two ways.
const ROUNDED: i64 = 1000;

define! {
    /// Lets a shot begin or end earlier or later. The shots after it move up. At least one frame
    /// has to be left, and it can begin before the scene does: then everything waits.
    Command "shot.trim" => trim, Edit, Quick,
        ["샷의 처음이나 끝 옮기기", "Let a shot begin or end elsewhere"],
    Trim {
        /// The shot.
        shot: ShotId,
        /// Which end of it.
        edge: String where ["start", "end"],
        /// How much later that is, in the time of the film. Below 0 it is earlier. It becomes
        /// whole frames.
        by: Time,
    }

    /// Moves the cut between two shots. The film stays as long as it is, and nothing else moves.
    /// Of both at least one frame has to be left.
    Command "shot.roll" => roll, Edit, Quick,
        ["두 샷이 바뀌는 순간 옮기기", "Move the cut between two shots"] when ["joint"],
    Roll {
        /// The shot before the cut.
        front: ShotId,
        /// The one right after it.
        back: ShotId,
        /// How much later the cut is. Below 0 it is earlier. It becomes whole frames.
        by: Time,
    }

    /// Whether the last shot gets longer by itself, until 3 seconds after the last thing in its
    /// scene has moved. That ends when somebody lets it end elsewhere.
    Command "film.setLastShotAuto" => set_auto, Edit, Quick,
        ["마지막 샷이 저절로 길어지게", "Let the last shot get longer by itself"],
    SetAuto {
        /// The film.
        film: FilmId,
        /// Whether it does.
        on: bool,
    }
}

pub(super) fn rate_of(work: &Work, film: FilmId) -> Done<FrameRate> {
    let [frames, seconds] = work.film(film)?.fps;
    FrameRate::new(frames, seconds)
        .ok_or_else(|| Refusal::bad("a film cannot have 0 frames per second"))
}

/// So many frames, where the same number of them is as long in both directions.
fn frames(rate: FrameRate, n: i64) -> Time {
    let long = rate.start_of(n.saturating_abs());
    Time::from_flicks(long.flicks() * n.signum())
}

/// How many frames can go away from a shot so that one is left. It is below 0 for one that is
/// shorter than that.
fn spare(rate: FrameRate, shot: &Shot) -> i64 {
    rate.frame_at(subtract(shot.length, rate.start_of(1)))
}

/// Whether so many frames can go away from this shot.
fn gives(rate: FrameRate, shot: &Shot, n: i64) -> Done {
    let most = spare(rate, shot);
    if n <= most.max(0) {
        return Ok(());
    }
    let why = format!("shot {} would have no frame left", shot.number);
    let count = if most == 1 { "frame" } else { "frames" };
    let fix = match most {
        1.. => format!("at most {most} {count} of it can go away"),
        _ => "nothing of it can go away".into(),
    };
    Err(Refusal::range(why).fix(fix))
}

fn trim(work: &mut Work, Trim { shot: id, edge, by }: Trim) -> Done {
    let (film, shot) = work.shot(id)?.clone();
    let rate = rate_of(work, film)?;
    let n = rate.nearest_frame(by);
    if edge == "end" {
        gives(rate, &shot, -n)?;
        return end(work, film, &shot, frames(rate, n));
    }
    gives(rate, &shot, n)?;
    start(work, film, &shot, frames(rate, n))
}

/// Without this a speed that changes up to the end of the shot would change up to the new one.
fn end(work: &mut Work, film: FilmId, shot: &Shot, by: Time) -> Done {
    if by == Time::default() {
        return Ok(());
    }
    let at = Place::Shot(film, shot.id);
    work.set(at, &[Step::Field("time")], &says_its_end(shot))?;
    work.set(at, &[Step::Field("length")], &add(shot.length, by))
}

/// The map of a shot, where a speed that changes up to the end of the shot says when that is.
pub(super) fn says_its_end(shot: &Shot) -> Vec<kino_document::Span> {
    let mut time = shot.time.clone();
    let last = spans(shot).pop().unwrap_or_default();
    if let Some(span) = time.iter_mut().find(|span| span.u == last.u) {
        span.len = last.len;
    }
    time
}

fn start(work: &mut Work, film: FilmId, shot: &Shot, by: Time) -> Done {
    if by == Time::default() {
        return Ok(());
    }
    let at = Place::Shot(film, shot.id);
    work.set(at, &[Step::Field("skip")], &add(shot.skip, by))?;
    work.set(at, &[Step::Field("length")], &subtract(shot.length, by))?;
    super::audio::shift(work, shot.id, by)
}

fn roll(work: &mut Work, Roll { front, back, by }: Roll) -> Done {
    let (film, a, b) = neighbours(work, front, back)?;
    let rate = rate_of(work, film)?;
    let n = rate.nearest_frame(by);
    gives(rate, &a, n.saturating_neg())?;
    gives(rate, &b, n)?;
    let by = frames(rate, n);
    end(work, film, &a, by)?;
    start(work, film, &b, by)
}

fn set_auto(work: &mut Work, SetAuto { film, on }: SetAuto) -> Done {
    work.film(film)?;
    work.set(Place::Film(film), &[Step::Field("lastShotAuto")], &on)
}

/// Whether the last shot of a film is still the one that gets longer by itself: the one that was
/// the last before, what goes on up to where that ended, or one that is new. Any other one ends
/// where somebody let it end, and only came last because others went away or it was moved.
fn goes_on(work: &Work, film: FilmId, now: &Shot) -> bool {
    let is_shot = |at: &Place| matches!(at, Place::Shot(is, _) if *is == film);
    let mut changed = work.before().iter();
    let of_film = changed.clone().find(|(at, _)| *at == Place::Film(film));
    let was_on = |before: &Option<Json>| {
        let on = before.as_ref().and_then(|film| film.get("lastShotAuto"));
        on.is_some_and(|on| on.is == Is::Bool(true))
    };
    // Somebody has just asked for it.
    if of_film.is_some_and(|(_, before)| !was_on(before))
        || !changed.any(|(at, _)| is_shot(at))
        || work.fresh.contains(&now.id)
    {
        return true;
    }
    let new = |at: Place| work.before().iter().all(|(is, _)| *is != at);
    let stayed = work.project.shots.iter();
    let stayed = stayed.filter(|(id, (is, _))| *is == film && new(Place::Shot(film, **id)));
    let stayed = stayed.map(|(_, (_, shot))| shot.clone());
    let others = work.before().iter().filter(|(at, _)| is_shot(at));
    let others = others.filter_map(|(_, before)| before.clone()?.to::<Shot>().ok());
    let was = stayed.chain(others).filter(|shot| !shot.off);
    let was = was.reduce(|a, b| {
        if (&a.order, a.id) < (&b.order, b.id) {
            b
        } else {
            a
        }
    });
    let ends = |shot: &Shot| scene_time(shot, shot.length).flicks();
    was.is_none_or(|was| {
        let same = was.scene == now.scene && (ends(&was) - ends(now)).abs() < ROUNDED;
        was.id == now.id || same
    })
}

/// What comes after every command: the last shot of a film that says so goes on until all has
/// moved. It never gets shorter by itself, so that nothing goes away that was seen before.
pub fn last_shots(work: &mut Work) -> Done {
    if work.touched().is_empty() {
        return Ok(());
    }
    let films = work.project.films.values();
    let films = films.filter(|film| film.last_shot_auto && film.lock.is_none());
    let films: Vec<FilmId> = films.map(|film| film.id).collect();
    for film in films {
        let row = row(work, film);
        let on = |(_, id): &&(_, ShotId)| !work.project.shots[id].1.off;
        let Some(&(_, id)) = row.iter().rfind(on) else {
            continue;
        };
        let shot = work.project.shots[&id].1.clone();
        if work.ends_elsewhere(film, &shot) || !goes_on(work, film, &shot) {
            set_auto(work, SetAuto { film, on: false })?;
            continue;
        }
        let scene = shot.scene.filter(|_| shot.kind == "live");
        let until = scene.and_then(|scene| moves_until(work.project, scene));
        let until = until.map(|last| add(last, Time::from_flicks(REST)));
        if let (Some(until), Ok(rate)) = (until, rate_of(work, film))
            && let Some(by) = longer(&shot, rate, until)
        {
            end(work, film, &shot, by)?;
        }
    }
    Ok(())
}
