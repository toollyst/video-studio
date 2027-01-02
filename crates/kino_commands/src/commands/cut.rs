//! Shots are cut in two and put together again. Neither changes a picture: both parts keep the
//! same map from their time to that of the scene, and only begin and end elsewhere in it. And
//! neither changes a sound: each goes along with the part in which it begins.

use kino_document::{FilmId, Origin, Override, Place, PlacementId, Shot, ShotId, Span, Step};
use kino_evaluate::{FilmFrames, scene_time, spans, speed};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::about::define;
use crate::commands::shot::{can_take, copy_of, number, place, retire, row, scene_number};
use crate::commands::trim::says_its_end;
use crate::envelope::{Code, Refusal};
use crate::work::{Done, Work};

define! {
    /// Cuts a shot in two, right before the frame that is on screen at this moment.
    Command "shot.split" => split, Edit, Quick, ["샷 자르기", "Cut a shot in two"] when ["filmSeen"],
    Split {
        /// The new shot, which has the rest.
        id: ShotId = new,
        /// The film.
        film: FilmId,
        /// The moment of the film.
        t: Time,
    }

    /// Goes on with another camera of the scene, from the frame that is on screen at this moment
    /// to the end of the shot.
    Command "shot.cutTo" => cut_to, Edit, Quick,
        ["다른 카메라로 자르기", "Cut to another camera"] when ["filmSeen", "camera"],
    CutTo {
        /// The new shot, which has the rest.
        id: ShotId = new,
        /// The film.
        film: FilmId,
        /// The moment of the film.
        t: Time,
        /// The camera from there on.
        camera: PlacementId,
    }

    /// Makes one shot of two that show the scene without a gap.
    Command "shot.join" => join, Edit, Quick, ["샷 붙이기", "Join two shots"] when ["joint"],
    Join {
        /// The one that stays.
        front: ShotId,
        /// The one right after it.
        back: ShotId,
    }
}

fn split(work: &mut Work, Split { id: new, film, t }: Split) -> Done {
    let (shot, from) = on_screen(work, film, t)?;
    if from == Time::default() {
        return Ok(());
    }
    cut(work, shot, from, new, None)
}

fn cut_to(work: &mut Work, args: CutTo) -> Done {
    let (new, camera) = (args.id, args.camera);
    let (shot, from) = on_screen(work, args.film, args.t)?;
    can_take(work, shot, camera)?;
    let (film, is) = work.shot(shot)?;
    if is.camera == Some(camera) {
        return Ok(());
    }
    if from == Time::default() {
        let at = Place::Shot(*film, shot);
        return work.set(at, &[Step::Field("camera")], &camera);
    }
    cut(work, shot, from, new, Some(camera))
}

/// The shot that is seen at the moment `t` of the film, and where in it that frame begins.
pub(super) fn on_screen(work: &Work, film: FilmId, t: Time) -> Done<(ShotId, Time)> {
    work.film(film)?;
    let frames = FilmFrames::of(work.project, film).map_err(Refusal::bad)?;
    let is = frames.at(frames.rate.frame_at(t));
    let (shot, k) = is.ok_or_else(|| Refusal::range("\"t\" is outside of the film"))?;
    Ok((shot.shot, frames.rate.start_of(k)))
}

/// Ends the shot at `from` and puts a new one right behind it that has the rest.
pub(super) fn cut(
    work: &mut Work,
    id: ShotId,
    from: Time,
    new: ShotId,
    camera: Option<PlacementId>,
) -> Done {
    let (film, whole) = work.shot(id)?.clone();
    super::audio::split(work, film, id, from, new)?;
    let row = row(work, film);
    let (at, order) = place(work, film, &row, Some(Some(id)))?;
    let rest = Shot {
        order,
        number: number(work, film, &scene_number(work, &whole), &row, at)?,
        origin: Some(Origin {
            shot: id,
            at: Some(from),
            ..Origin::default()
        }),
        camera: camera.or(whole.camera),
        skip: add(whole.skip, from),
        length: subtract(whole.length, from),
        ..copy_of(&whole, new)?
    };
    work.create(Place::Shot(film, new), &rest)?;

    let at = Place::Shot(film, id);
    work.set(at, &[Step::Field("length")], &from)?;
    work.set(at, &[Step::Field("time")], &says_its_end(&whole))
}

/// Two shots of a film with nothing between them that is seen.
pub(super) fn neighbours(work: &Work, front: ShotId, back: ShotId) -> Done<(FilmId, Shot, Shot)> {
    let (film, a) = work.shot(front)?.clone();
    let (other, b) = work.shot(back)?.clone();
    if film != other {
        return Err(Refusal::bad("the two shots are in different films"));
    }
    let row = row(work, film);
    let at = |shot| row.iter().position(|(_, id)| *id == shot);
    let between = at(front).zip(at(back)).filter(|(a, b)| a < b);
    let Some((from, to)) = between else {
        return Err(Refusal::bad("\"back\" has to come after \"front\""));
    };
    if a.off != b.off {
        return Err(Refusal::bad("one of the two shots is off"));
    }
    if row[from + 1..to]
        .iter()
        .any(|(_, id)| !work.project.shots[id].1.off)
    {
        return Err(Refusal::bad("there is another shot between the two"));
    }
    Ok((film, a, b))
}

/// What is not about time stays as it is in the front one.
fn join(work: &mut Work, Join { front, back }: Join) -> Done {
    let (film, a, b) = neighbours(work, front, back)?;
    let map = one_map(&a, &b).map_err(|why| Refusal::new(Code::NotContinuous, why))?;
    let (skip, time) = map;
    super::audio::join(work, film, front, back)?;
    let at = Place::Shot(film, front);
    if skip != a.skip {
        work.set(at, &[Step::Field("skip")], &skip)?;
    }
    work.set(at, &[Step::Field("time")], &time)?;
    let length = add(a.length, b.length);
    work.set(at, &[Step::Field("length")], &length)?;
    work.delete(Place::Shot(film, back))?;
    retire(work, film, b.number)
}

/// Where both begin in one map, and that map, or why there is none.
fn one_map(a: &Shot, b: &Shot) -> Result<(Time, Vec<Span>), String> {
    let (front, back) = (&a.number, &b.number);
    if (&a.kind, a.scene, &a.content) != (&b.kind, b.scene, &b.content) {
        return Err(format!(
            "shot {back} shows something else than shot {front}"
        ));
    }
    // A shot that was cut has other ids in its second part.
    let same = |(a, b): (&Override, &Override)| {
        Override {
            id: a.id,
            ..b.clone()
        } == *a
    };
    let changes = a.changes.iter().zip(&b.changes);
    if a.changes.len() != b.changes.len() || !changes.into_iter().all(same) {
        return Err(format!(
            "something is different in shot {back} alone or in shot {front} alone, and one \
             would lose that"
        ));
    }
    let mut end = add(a.skip, a.length);
    if b.skip == end && spans(a) == spans(b) {
        // What the front one was told when it was cut is not needed any more.
        return Ok((a.skip, b.time.clone()));
    }
    let (ends, begins) = (scene_time(a, a.length), scene_time(b, Time::default()));
    if ends != begins {
        let far = begins.flicks().abs_diff(ends.flicks());
        let which = if begins > ends { "after" } else { "before" };
        let far = seconds(far);
        return Err(format!(
            "shot {back} begins {far} {which} the moment where shot {front} ends"
        ));
    }

    let steady = |u, t, rate| Span {
        u,
        t: Some(t),
        rate,
        ..Span::default()
    };
    let mut joined = a.clone();
    joined.time = spans(a);
    let rate = joined.time[0].rate;
    joined.time.retain(|span| span.u < end);
    if joined.time.is_empty() {
        // All of the front one is before its map begins, so the new map begins with it.
        let begins = scene_time(a, Time::default());
        joined.time.push(steady(Time::default(), begins, rate));
        (joined.skip, end) = (Time::default(), a.length);
    }
    let mut rest = spans(b);
    rest.retain(|span| span.u >= b.skip);
    match rest.first_mut().filter(|span| span.u == b.skip) {
        Some(first) => first.t = Some(begins),
        None => {
            let changing = || format!("the speed of shot {back} is changing where it begins");
            let rate = speed(b, Time::default()).ok_or_else(changing)?;
            rest.insert(0, steady(b.skip, begins, rate));
        }
    }
    for span in &mut rest {
        span.u = add(subtract(span.u, b.skip), end);
    }
    let goes_on = scene_time(&joined, a.length) == begins
        && speed(&joined, a.length).is_some_and(|rate| rest[0] == steady(end, begins, rate));
    joined
        .time
        .extend(rest.into_iter().skip(usize::from(goes_on)));
    Ok((joined.skip, joined.time))
}

fn seconds(flicks: u64) -> String {
    let thousandth = FLICKS_PER_SECOND as u64 / 1000;
    if flicks < thousandth {
        return "less than 0.001 s".into();
    }
    let all = flicks / thousandth + u64::from(flicks % thousandth >= thousandth / 2);
    format!("{}.{:03} s", all / 1000, all % 1000)
}

pub(super) fn add(a: Time, b: Time) -> Time {
    Time::from_flicks(a.flicks().saturating_add(b.flicks()))
}

pub(super) fn subtract(a: Time, b: Time) -> Time {
    Time::from_flicks(a.flicks().saturating_sub(b.flicks()))
}
