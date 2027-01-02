//! Parts of scenes are put into a film: in between, over what is there, or into a shot. Where one
//! begins and ends, in the scene and in the film, are four moments, and three of them say the
//! fourth.

use kino_document::{FilmId, Place, PlacementId, SceneId, ShotId, Span, Speed, Step};
use kino_evaluate::{FilmFrames, ShotFrames};
use kino_math::{FrameRate, Time};

use crate::about::define;
use crate::commands::again::steady;
use crate::commands::cut::{add, cut, subtract};
use crate::commands::shot::{live, row, take_away};
use crate::commands::trim::{end, frames, rate_of, start};
use crate::envelope::Refusal;
use crate::work::{Done, Work};

define! {
    /// Puts a part of a scene into a film, and all that comes after that moment moves on. A shot
    /// that is on screen then is cut in two. Of `from`, `to`, `t` and `until` three are enough,
    /// and the fourth follows from them. With `from` and `to` alone it comes to the end of the
    /// film.
    Command "shot.insert" => insert, Edit, Quick,
        ["구간 끼워 넣기", "Put a part of a scene in between"] when ["film", "anyScene"],
    Insert {
        /// The new shot.
        id: ShotId = new,
        /// The second part of a shot that is cut in two. It is only there when one is.
        rest: ShotId = new,
        /// The film.
        film: FilmId,
        /// The scene that it shows.
        scene: SceneId,
        /// The camera of that scene it is taken with.
        camera: Option<PlacementId>,
        /// The moment of the scene at which it begins.
        from: Option<Time>,
        /// The moment of the scene at which it ends. When that is before `from`, it runs
        /// backwards.
        to: Option<Time>,
        /// The moment of the film at which it begins: right before the frame on screen then.
        t: Option<Time>,
        /// The moment of the film at which it ends.
        until: Option<Time>,
        /// What counts when all four are given and the part of the film is not as long as that of
        /// the scene: `speed` lets the scene run slower or faster, `scene` takes the length of
        /// its part and `film` that of the film, from where it begins.
        fit: Option<String> where ["speed", "scene", "film"],
    }

    /// Puts a part of a scene over what a film shows at that moment. What is under it goes away,
    /// and everything else stays where it is. The film only gets longer when this goes on behind
    /// its end. What was heard with a shot that is gone goes along with the new one. Of `from`,
    /// `to`, `t` and `until` three are enough, as with `shot.insert`.
    Command "shot.overwrite" => overwrite, Edit, Quick,
        ["구간으로 덮어쓰기", "Put a part of a scene over the film"] when ["film", "anyScene"],
    Overwrite {
        /// The new shot.
        id: ShotId = new,
        /// What is left behind it of a shot that it lies in the middle of. It is only there when
        /// there is one.
        rest: ShotId = new,
        /// The film.
        film: FilmId,
        /// The scene that it shows.
        scene: SceneId,
        /// The camera of that scene it is taken with.
        camera: Option<PlacementId>,
        /// The moment of the scene at which it begins.
        from: Option<Time>,
        /// The moment of the scene at which it ends. When that is before `from`, it runs
        /// backwards.
        to: Option<Time>,
        /// The moment of the film at which it begins: right before the frame on screen then.
        t: Option<Time>,
        /// The moment of the film at which it ends.
        until: Option<Time>,
        /// What counts when all four are given and do not fit, as with `shot.insert`.
        fit: Option<String> where ["speed", "scene", "film"],
    }

    /// Lets a shot show a part of a scene instead of what it shows. How long it is, its number,
    /// its name and its note stay, and what goes along with it is heard when it was. What is
    /// different in this shot alone stays as long as the scene is the same.
    Command "shot.replace" => replace, Edit, Quick,
        ["담긴 것 바꿔 넣기", "Show a part of a scene in this shot"] when ["shot", "anyScene"],
    Replace {
        /// The shot.
        shot: ShotId,
        /// The scene that it shows from now on.
        scene: SceneId,
        /// The camera of that scene it is taken with.
        camera: Option<PlacementId>,
        /// The moment of the scene at which it begins. Without it, it ends at `to`.
        from: Option<Time>,
        /// The moment of the scene at which it ends.
        to: Option<Time>,
        /// What counts when both are given and the shot is not that long: `speed` lets the scene
        /// run slower or faster, and `film` lets it end somewhere else.
        fit: Option<String> where ["speed", "film"],
    }
}

/// The four moments, and what counts when they do not fit.
struct Points {
    from: Option<Time>,
    to: Option<Time>,
    t: Option<Time>,
    until: Option<Time>,
    fit: Option<String>,
}

/// What is shown: from this moment of the scene on, at this speed.
#[derive(Debug, PartialEq)]
struct Shown {
    begins: Time,
    speed: Speed,
}

/// So many frames of the film, from this one on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    first: i64,
    frames: i64,
}

/// What those of the four moments that are given say about the others, in a film of `all` frames.
fn points(rate: FrameRate, all: i64, is: &Points) -> Done<(Part, Shown)> {
    let few = || {
        let why = "of \"from\", \"to\", \"t\" and \"until\" three are needed to know the fourth";
        Refusal::bad(why)
            .fix("with \"from\" and \"to\" alone the part comes to the end of the film")
    };
    let [t, until] = [is.t, is.until].map(|at| at.map(|at| rate.frame_at(at)));
    let Some((from, to)) = is.from.zip(is.to) else {
        let (first, end) = t.zip(until).ok_or_else(few)?;
        let frames = some(first, end)?;
        let begins = one_end(rate, is.from, is.to, frames).ok_or_else(few)?;
        return Ok((inside(all, first, frames)?, begins));
    };
    let (long, speed) = scene_part(rate, from, to);
    let begins = |speed| Shown {
        begins: from,
        speed,
    };
    let Some((first, end)) = t.zip(until) else {
        let frames = no_moment(long, from, to)?;
        let first = match until {
            Some(end) if end < frames => {
                let why = "it would have to begin before the film does";
                return Err(Refusal::range(why).fix("a shorter part, or a later \"until\""));
            }
            Some(end) => end - frames,
            None => t.unwrap_or(all),
        };
        return Ok((inside(all, first, frames)?, begins(speed)));
    };
    let frames = some(first, end)?;
    let (frames, speed) = fit(long, frames, speed, is.fit.as_deref())?;
    let frames = if frames == long {
        no_moment(long, from, to)?
    } else {
        frames
    };
    Ok((inside(all, first, frames)?, begins(speed)))
}

/// How many frames a part of a scene has, and whether it runs on or back.
fn scene_part(rate: FrameRate, from: Time, to: Time) -> (i64, Speed) {
    let long = subtract(to, from);
    let back = long < Time::default();
    let long = Time::from_flicks(long.flicks().saturating_abs());
    (
        rate.nearest_frame(long),
        Speed(if back { -1 } else { 1 }, 1),
    )
}

/// What is shorter than a frame still has one, and only what has no length at all has none.
fn no_moment(frames: i64, from: Time, to: Time) -> Done<i64> {
    if from == to {
        let why = "there is nothing between \"from\" and \"to\"";
        return Err(Refusal::range(why));
    }
    Ok(frames.max(1))
}

fn some(first: i64, end: i64) -> Done<i64> {
    let frames = end.saturating_sub(first);
    if frames < 1 {
        return Err(Refusal::range("\"until\" has to be after \"t\""));
    }
    Ok(frames)
}

/// Whether the part begins in the film or right at its end.
fn inside(all: i64, first: i64, frames: i64) -> Done<Part> {
    if first < 0 || first > all {
        let why = "nothing can begin there, because the film does not go that far";
        return Err(Refusal::range(why).fix("without \"t\" and \"until\" it comes to the end"));
    }
    Ok(Part { first, frames })
}

/// What begins or ends there and is so long.
fn one_end(rate: FrameRate, from: Option<Time>, to: Option<Time>, n: i64) -> Option<Shown> {
    let begins = from.or_else(|| Some(subtract(to?, rate.start_of(n))))?;
    let speed = Speed(1, 1);
    Some(Shown { begins, speed })
}

/// How long it is and how fast, when the part of the scene has `long` frames and that of the film
/// has `frames`.
fn fit(long: i64, frames: i64, Speed(way, _): Speed, by: Option<&str>) -> Done<(i64, Speed)> {
    let speed = Speed(way, 1);
    match by {
        _ if long == frames => Ok((frames, speed)),
        Some("film") => Ok((frames, speed)),
        Some("scene") => Ok((long, speed)),
        Some(_) => {
            let both = gcd(long, frames);
            let above = i32::try_from(long / both).ok();
            let below = u32::try_from(frames / both).ok();
            let fits = above.zip(below);
            let (above, below) =
                fits.ok_or_else(|| Refusal::range("nobody can count at that speed"))?;
            Ok((frames, Speed(way * above, below)))
        }
        None => {
            let why = format!(
                "the part of the scene has {long} frames and that of the film {frames}, and \
                 nobody said what counts"
            );
            Err(Refusal::bad(why).fix(
                "say by \"fit\" whether the \"speed\" changes, or whether it is as long as in \
                 the \"scene\" or in the \"film\"",
            ))
        }
    }
}

fn gcd(a: i64, b: i64) -> i64 {
    if b == 0 { a.max(1) } else { gcd(b, a % b) }
}

fn insert(work: &mut Work, args: Insert) -> Done {
    let film = args.film;
    let all = film_frames(work, film)?;
    let (part, shown) = points(
        all.rate,
        all.frames,
        &Points {
            from: args.from,
            to: args.to,
            t: args.t,
            until: args.until,
            fit: args.fit,
        },
    )?;
    let after = match all.at(part.first) {
        None => None,
        Some((is, 0)) => Some(before(work, film, is.shot)),
        Some((is, k)) => {
            cut(work, is.shot, all.rate.start_of(k), args.rest, None)?;
            Some(Some(is.shot))
        }
    };
    let what = (args.scene, args.camera);
    put(work, args.id, film, what, (all.rate, part, shown), after)
}

fn overwrite(work: &mut Work, args: Overwrite) -> Done {
    let (film, id) = (args.film, args.id);
    let all = film_frames(work, film)?;
    let rate = all.rate;
    let (part, shown) = points(
        rate,
        all.frames,
        &Points {
            from: args.from,
            to: args.to,
            t: args.t,
            until: args.until,
            fit: args.fit,
        },
    )?;
    let (first, last) = (part.first, part.first.saturating_add(part.frames));
    let under = |is: &&ShotFrames| is.frames > 0 && is.first < last && is.first + is.frames > first;
    let under: Vec<ShotFrames> = all.shots.iter().filter(under).copied().collect();
    let goes = |is: &&ShotFrames| is.first >= first && is.first + is.frames <= last;
    let after = under.first().map(|is| {
        if is.first < first {
            Some(is.shot)
        } else {
            before(work, film, is.shot)
        }
    });
    // As long as all shots are where they were, so that it is known when something is heard.
    let begins = rate.start_of(first);
    for is in under.iter().filter(goes) {
        super::audio::hand_over(work, film, is.shot, id, begins)?;
        let skip = work.shot(is.shot)?.1.skip;
        let later = subtract(rate.start_of(is.first), begins);
        super::marker::along(work, is.shot, |was| {
            let own = if was.to == "map" {
                skip
            } else {
                Time::default()
            };
            Ok(super::audio::on(id, add(subtract(was.offset, own), later)))
        })?;
    }
    for is in &under {
        let ends = is.first + is.frames;
        let front = first - is.first;
        if front > 0 {
            if ends > last {
                let rest = rate.start_of(last - is.first);
                cut(work, is.shot, rest, args.rest, None)?;
            }
            let shot = work.shot(is.shot)?.1.clone();
            end(
                work,
                film,
                &shot,
                subtract(rate.start_of(front), shot.length),
            )?;
        } else if ends > last {
            let shot = work.shot(is.shot)?.1.clone();
            start(work, film, &shot, frames(rate, last - is.first))?;
        } else {
            take_away(work, is.shot)?;
        }
    }
    let what = (args.scene, args.camera);
    put(work, id, film, what, (rate, part, shown), after)
}

fn replace(work: &mut Work, args: Replace) -> Done {
    let (film, shot) = work.shot(args.shot)?.clone();
    let (scene, camera) = (args.scene, args.camera);
    work.scene(scene)?;
    if let Some(camera) = camera {
        work.camera(scene, camera)?;
    }
    let rate = rate_of(work, film)?;
    let frames = rate.nearest_frame(shot.length).max(1);
    let shown = if let Some((from, to)) = args.from.zip(args.to) {
        let (long, speed) = scene_part(rate, from, to);
        let (_, speed) = fit(long, frames, speed, args.fit.as_deref())?;
        Shown {
            begins: from,
            speed,
        }
    } else {
        let none = || Refusal::bad("\"from\" or \"to\" has to say which part of the scene");
        one_end(rate, args.from, args.to, frames).ok_or_else(none)?
    };

    let at = Place::Shot(film, shot.id);
    let is_other = shot.scene != Some(scene);
    let map = steady(&shot, shown.begins, shown.speed);
    work.set(at, &[Step::Field("kind")], &String::from("live"))?;
    work.set(at, &[Step::Field("scene")], &scene)?;
    work.set(at, &[Step::Field("time")], &map)?;
    match camera {
        Some(camera) => work.set(at, &[Step::Field("camera")], &camera)?,
        None => work.clear(at, "camera")?,
    }
    for (field, goes) in [
        ("changes", is_other && !shot.changes.is_empty()),
        ("content", shot.content != Default::default()),
        ("origin", shot.origin.is_some()),
    ] {
        if goes {
            work.clear(at, field)?;
        }
    }
    Ok(())
}

fn film_frames(work: &Work, film: FilmId) -> Done<FilmFrames> {
    work.film(film)?;
    FilmFrames::of(work.project, film).map_err(Refusal::bad)
}

/// The one right before a shot, whether it is on or off.
fn before(work: &Work, film: FilmId, shot: ShotId) -> Option<ShotId> {
    let row = row(work, film);
    let at = row.iter().position(|(_, id)| *id == shot)?;
    Some(row[at.checked_sub(1)?].1)
}

/// Where it ends was said, so unlike a shot that somebody just adds it does not get longer by
/// itself when it is the last one.
fn put(
    work: &mut Work,
    id: ShotId,
    film: FilmId,
    what: (SceneId, Option<PlacementId>),
    (rate, part, shown): (FrameRate, Part, Shown),
    after: Option<Option<ShotId>>,
) -> Done {
    let map = Span {
        t: Some(shown.begins),
        rate: shown.speed,
        ..Span::default()
    };
    live(
        work,
        id,
        film,
        what,
        (map, rate.start_of(part.frames)),
        after,
    )
}
