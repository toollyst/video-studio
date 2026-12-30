//! Everything in the time of a film: which moment of a scene is seen when, and when what moves.

use kino_commands::others::{FilmAt, FilmWhere, SceneEnd, TimelineRows};
use kino_commands::{Envelope, Refusal};
use kino_document::{Field, Is, Json, Project, SceneId, ShotId};
use kino_evaluate::{
    Beside, FilmFrames, Shown, Shows, goes_until, marks_of, says_a_moment, scene_of, seen_at,
    seen_by,
};
use kino_math::Time;

use crate::film::frames_of;
use crate::outline::{object, or_nothing, text};

/// The answer to `film.at`, see `ask.rs`.
pub fn answer_at(project: &Project, args: &FilmAt) -> Result<Json, Refusal> {
    let (_, frames) = frames_of(project, args.film)?;
    let (id, k, t) = if let Some(shot) = args.shot {
        let t = seen_by(project, &frames, shot, args.film_t);
        let t =
            t.ok_or_else(|| Refusal::unknown(format!("there is no shot {shot} in the film")))?;
        let first = frames
            .shots
            .iter()
            .find(|is| is.shot == shot)
            .map(|is| is.first);
        let k = frames.rate.frame_at(args.film_t);
        (shot, k.saturating_sub(first.unwrap_or_default()), t)
    } else {
        let no = || Refusal::range("the film shows nothing at this moment");
        seen_at(project, &frames, args.film_t).ok_or_else(no)?
    };
    let scene = scene_of(project, &project.shots[&id].1);
    Ok(object([
        ("shot", text(id)),
        ("k", k.write()),
        ("scene", or_nothing(scene)),
        ("t", scene.map(|_| t).write()),
    ]))
}

/// The answer to `film.where`.
pub fn answer_where(project: &Project, args: &FilmWhere) -> Result<Json, Refusal> {
    let (_, frames) = frames_of(project, args.film)?;
    let shows = Shows::of(project, &frames, there(project, args.scene)?);
    let all = args.moments.iter().map(|t| {
        let seen = shows.at(*t);
        let beside = seen.is_empty().then(|| shows.beside(*t)).flatten();
        let seen = seen.into_iter().map(|one| {
            let Shown {
                shot,
                from,
                to,
                frame,
            } = one;
            object([
                ("shot", text(shot)),
                ("from", from.write()),
                ("to", to.write()),
                ("frame", frame.write()),
            ])
        });
        let beside = beside.map(|Beside { shot, by, film }| {
            object([
                ("shot", text(shot)),
                ("by", by.write()),
                ("T", film.write()),
            ])
        });
        object([
            ("seen", Is::List(seen.collect()).into()),
            ("beside", beside.unwrap_or_else(|| Is::Nothing.into())),
        ])
    });
    Ok(object([("moments", Is::List(all.collect()).into())]))
}

fn there(project: &Project, scene: SceneId) -> Result<SceneId, Refusal> {
    let is_there = project.scenes.contains_key(&scene).then_some(scene);
    is_there.ok_or_else(|| Refusal::unknown(format!("there is no scene {scene}")))
}

/// The answer to `scene.end`.
pub fn answer_end(project: &Project, args: &SceneEnd) -> Result<Json, Refusal> {
    let last = goes_until(project, there(project, args.scene)?);
    Ok(object([("t", last.write())]))
}

/// The answer to `timeline.rows`.
pub fn answer_rows(project: &Project, args: TimelineRows) -> Result<Json, Refusal> {
    let (_, frames) = frames_of(project, args.film)?;
    let alone = args.scene.map(|scene| there(project, scene)).transpose()?;
    // The scenes as the film comes to them.
    let mut shows: Vec<(SceneId, Shows)> = Vec::new();
    let mut known = |scene: SceneId| {
        if shows.iter().all(|(one, _)| *one != scene) {
            shows.push((scene, Shows::of(project, &frames, scene)));
        }
    };
    match alone {
        Some(scene) => known(scene),
        None => {
            for is in &frames.shots {
                scene_of(project, &project.shots[&is.shot].1)
                    .into_iter()
                    .for_each(&mut known);
            }
        }
    }
    let chosen = args.chosen.unwrap_or_default();
    let most = &project.usual.work().timeline;
    let [most_rows, most_marks] =
        [most.rows, most.marks].map(|most| usize::try_from(most).unwrap_or(usize::MAX));
    // What moves, and what is chosen, by its place among all.
    let mut rows = Vec::new();
    for (scene, at) in shows.iter().map(|(scene, _)| *scene).zip(0..) {
        let motions = project.motions.iter();
        let moves = motions.filter(|((there, _), motion)| *there == scene && says_a_moment(motion));
        for id in moves.map(|((_, id), _)| *id).chain(chosen.iter().copied()) {
            if let Some((there, is)) = project.placements.get(&id)
                && *there == scene
            {
                rows.push((at, &is.order, id));
            }
        }
    }
    kino_math::sort_by(&mut rows, |a: &(usize, _, _), b| a.cmp(b));
    rows.dedup();
    let mut at = 0;
    let count = rows.len();
    rows.retain(|(_, _, id)| {
        at += 1;
        at <= most_rows || chosen.contains(id)
    });
    let left = (count - rows.len()) as i64;

    let rows = rows.into_iter().map(|(at, _, id)| {
        let (scene, shows) = &shows[at];
        let marks = project.motions.get(&(*scene, id)).map(marks_of);
        let clock = &project.placements[&id].1.clock;
        let marks = marks.into_iter().flatten();
        let marks = marks.filter_map(|(own, point)| Some((clock.seen_at(own)?, point)));
        let marks: Vec<_> = marks.collect();
        let ends = marks.iter().map(|(t, _)| *t);
        let ends = ends.clone().min().zip(ends.max());
        let few = if marks.len() > most_marks {
            &[]
        } else {
            &marks[..]
        };
        let mark = |at: Time, shot: Option<ShotId>, t: Time, point| {
            object([
                ("at", at.write()),
                ("shot", or_nothing(shot)),
                ("t", t.write()),
                ("point", or_nothing(point)),
            ])
        };
        let bars = match (ends, alone) {
            (None, _) => Vec::new(),
            (Some(ends), Some(_)) => vec![<[Time; 2]>::from(ends)],
            (Some(ends), None) => {
                let all = shows.during(ends.into()).into_iter();
                let mut bars: Vec<[Time; 2]> = Vec::new();
                for one in all {
                    match bars.last_mut() {
                        // It goes on over a cut.
                        Some(last) if one.from.flicks() - last[1].flicks() <= 1 => last[1] = one.to,
                        _ => bars.push([one.from, one.to]),
                    }
                }
                bars
            }
        };
        let mut each: Vec<Json> = match alone {
            Some(_) => {
                let all = few.iter().map(|(t, point)| mark(*t, None, *t, *point));
                all.collect()
            }
            None => {
                let all = few.iter().flat_map(|(t, point)| {
                    let seen = shows.at(*t).into_iter();
                    seen.map(|one| mark(one.from, Some(one.shot), *t, *point))
                });
                all.take(most_marks.saturating_add(1)).collect()
            }
        };
        if each.len() > most_marks {
            each.clear();
        }
        object([
            ("placement", text(id)),
            ("scene", text(scene)),
            ("bars", bars.write()),
            ("marks", Is::List(each).into()),
            ("of", (marks.len() as i64).write()),
        ])
    });
    let used = alone.iter().flat_map(|_| shows[0].1.used());
    let used = used.map(|(shot, [from, to])| {
        object([
            ("shot", text(shot)),
            ("from", from.write()),
            ("to", to.write()),
        ])
    });
    Ok(object([
        ("rows", Is::List(rows.collect()).into()),
        ("more", left.write()),
        ("used", Is::List(used.collect()).into()),
    ]))
}

/// All shots of a film that show the moment which a command was about, when that is more than the
/// one in which somebody saw it.
pub fn shown_in(project: &Project, command: &Envelope) -> Option<Json> {
    let id = command.seen_shot?;
    let (film, shot) = project.shots.get(&id)?;
    let scene = scene_of(project, shot)?;
    let time = |name| {
        let mut t = Time::default();
        let json = command.args.get(name).cloned()?;
        t.read(json, &mut Vec::new()).ok()?;
        Some(t)
    };
    let frames = FilmFrames::of(project, *film).ok()?;
    let t = match time("T") {
        Some(film) => {
            let film = frames.rate.start_of(frames.rate.nearest_frame(film));
            seen_by(project, &frames, id, film)?
        }
        None => time("t")?,
    };
    let mut all: Vec<ShotId> = Vec::new();
    for one in Shows::of(project, &frames, scene).at(t) {
        if !all.contains(&one.shot) {
            all.push(one.shot);
        }
    }
    let others = all.iter().any(|one| *one != id);
    others.then(|| Is::List(all.into_iter().map(text).collect()).into())
}
