//! Everything in the time of a film: which moment of a scene is seen when, and when what moves.

use std::collections::BTreeSet;

use kino_commands::others::{FilmAt, FilmWhere, SceneEnd, TimelineRows};
use kino_commands::{Envelope, Refusal};
use kino_document::{Field, Is, Json, Path, PlacementId, PointId, Project, SceneId, ShotId};
use kino_evaluate::{
    Beside, FilmFrames, Shown, Shows, goes_until, legs_of, marks_of, says_a_moment, scene_of,
    seen_at, seen_by, way_of,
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

/// Somewhere in the time of a row: a point of a path, or another moment that was set.
#[derive(Clone, Copy)]
struct Mark {
    /// The moment of the scene.
    t: Time,
    point: Option<PointId>,
    /// The how manieth point of its path that is, from 1 on.
    n: Option<i64>,
    /// Whether it only comes by there, and nobody said when.
    passes: bool,
    /// The moment of the scene at which it goes on, when it stays there.
    leaves: Option<Time>,
}

/// One of them as somebody sees it.
struct Seen {
    at: Time,
    shot: Option<ShotId>,
    id: PlacementId,
    mark: Mark,
    /// Until when it is seen to stay there.
    until: Option<Time>,
}

/// All of one that moves, one after another, and from when to when.
fn marks_in(project: &Project, scene: SceneId, id: PlacementId) -> (Vec<Mark>, Option<[Time; 2]>) {
    let Some(motion) = project.motions.get(&(scene, id)) else {
        return (Vec::new(), None);
    };
    let clock = &project.placements[&id].1.clock;
    let points = way_of(project, id, None).points;
    let nth = |id| {
        let at = points.iter().position(|point| point.id == id)?;
        i64::try_from(at + 1).ok()
    };
    let leaves = |id| {
        let point = points.iter().find(|point| point.id == id)?;
        point.leaves().filter(|_| point.stay > Time::default())
    };
    let said = marks_of(motion).into_iter().map(|(own, point)| Mark {
        t: own,
        point,
        n: point.and_then(nth),
        passes: false,
        leaves: point.and_then(leaves),
    });
    let mut all: Vec<Mark> = said.collect();
    // It looks there from a moment of the scene on, which stays when all that it does is moved.
    let layers = motion.takes.iter().flat_map(|take| &take.layers);
    let paths = layers.filter_map(|layer| layer.position.as_ref()?.path.as_ref());
    let looks: Vec<Time> = paths.filter_map(Path::early_at).collect();
    let mut does = all
        .iter()
        .filter(|mark| mark.point.is_some() || !looks.contains(&mark.t))
        .map(|mark| mark.t);
    let first = does.next();
    let last = does.next_back().or(first);
    if points.iter().any(|point| point.t.is_none()) {
        let passed = legs_of(&project.settings.calc, &points).points;
        let passed = points.iter().zip(&passed).filter_map(|(point, is)| {
            let t = is.at.filter(|_| point.t.is_none())?;
            Some(Mark {
                t,
                point: Some(point.id),
                n: nth(point.id),
                passes: true,
                leaves: None,
            })
        });
        all.extend(passed);
        kino_math::sort_by(&mut all, |a, b| a.t.cmp(&b.t));
    }
    let seen = |t| clock.seen_at(t);
    all.retain_mut(|mark| match seen(mark.t) {
        Some(t) => {
            mark.t = t;
            // Backwards it would come to the point last.
            mark.leaves = mark.leaves.and_then(seen).filter(|leaves| *leaves > t);
            true
        }
        None => false,
    });
    let ends = first.and_then(seen).zip(last.and_then(seen));
    // A clock that runs backwards has them the other way round.
    let ends = ends.map(|(one, two)| [one.min(two), one.max(two)]);
    (all, ends)
}

/// What somebody wants to see of the rows.
struct Wanted {
    /// From when to when.
    within: [Time; 2],
    /// More marks than that in one row are none.
    most: usize,
}

impl Wanted {
    /// Those that go on over a cut are one.
    fn bars(&self, all: impl Iterator<Item = [Time; 2]>) -> Json {
        let mut bars: Vec<[Time; 2]> = Vec::new();
        for one in all.filter(|one| one[0] <= self.within[1] && one[1] >= self.within[0]) {
            match bars.last_mut() {
                Some(last) if one[0].flicks() - last[1].flicks() <= 1 => last[1] = one[1],
                _ => bars.push(one),
            }
        }
        bars.write()
    }

    /// Nothing when there are too many of them.
    fn marks(&self, all: impl Iterator<Item = Seen>) -> Json {
        let all = all.filter(|is| {
            let until = is.until.unwrap_or(is.at);
            is.at <= self.within[1] && until >= self.within[0]
        });
        let mut all: Vec<_> = all.take(self.most.saturating_add(1)).collect();
        if all.len() > self.most {
            all.clear();
        }
        let all = all.into_iter().map(|is| {
            let Seen {
                at,
                shot,
                id,
                mark,
                until,
            } = is;
            object([
                ("at", at.write()),
                ("shot", or_nothing(shot)),
                ("placement", text(id)),
                ("t", mark.t.write()),
                ("point", or_nothing(mark.point)),
                ("n", mark.n.write()),
                ("passes", mark.passes.write()),
                ("until", until.write()),
            ])
        });
        Is::List(all.collect()).into()
    }
}

/// Where the film shows this mark, once in every shot that does.
fn seen_in(shows: &Shows, id: PlacementId, mark: Mark) -> Vec<Seen> {
    let all = shows.at(mark.t).into_iter().map(|one| {
        let until = mark.leaves.and_then(|leaves| {
            let its = |is: &Shown| is.shot == one.shot;
            let leaves_there = shows.at(leaves).into_iter().find(its);
            let ends = || shows.during([mark.t, leaves]).into_iter().find(its);
            leaves_there.map(|is| is.from).or_else(|| Some(ends()?.to))
        });
        Seen {
            at: one.from,
            shot: Some(one.shot),
            id,
            mark,
            until,
        }
    });
    all.collect()
}

/// The scenes of a film as it comes to them, or the one that is seen alone.
fn scenes_in<'a>(
    project: &'a Project,
    frames: &'a FilmFrames,
    alone: Option<SceneId>,
) -> Vec<(SceneId, Shows<'a>)> {
    let all = frames
        .shots
        .iter()
        .filter_map(|is| scene_of(project, &project.shots[&is.shot].1));
    let mut scenes: Vec<SceneId> = Vec::new();
    for scene in alone.into_iter().chain(all.filter(|_| alone.is_none())) {
        if !scenes.contains(&scene) {
            scenes.push(scene);
        }
    }
    let shows = |scene| (scene, Shows::of(project, frames, scene));
    scenes.into_iter().map(shows).collect()
}

/// What the camera of every shot does while the film looks through it.
fn cameras_in(
    project: &Project,
    shows: &[(SceneId, Shows)],
    cameras: &BTreeSet<PlacementId>,
    wanted: &Wanted,
) -> Json {
    let through = |shot: ShotId, camera| project.shots[&shot].1.camera == Some(camera);
    let (mut bars, mut marks, mut of) = (Vec::new(), Vec::new(), 0);
    for id in cameras {
        let Some((scene, _)) = project.placements.get(id) else {
            continue;
        };
        let Some((_, shows)) = shows.iter().find(|(one, _)| one == scene) else {
            continue;
        };
        let (its, ends) = marks_in(project, *scene, *id);
        of += its.len() as i64;
        let during = ends.into_iter().flat_map(|ends| shows.during(ends));
        let during = during.filter(|one| through(one.shot, *id));
        bars.extend(during.map(|one| [one.from, one.to]));
        for mark in its {
            let seen = seen_in(shows, *id, mark).into_iter();
            marks.extend(seen.filter(|one| one.shot.is_some_and(|shot| through(shot, *id))));
        }
    }
    kino_math::sort_by(&mut bars, |a, b| a.cmp(b));
    kino_math::sort_by(&mut marks, |a, b| a.at.cmp(&b.at));
    object([
        ("bars", wanted.bars(bars.into_iter())),
        ("marks", wanted.marks(marks.into_iter())),
        ("of", of.write()),
    ])
}

/// The answer to `timeline.rows`.
pub fn answer_rows(project: &Project, args: TimelineRows) -> Result<Json, Refusal> {
    let (_, frames) = frames_of(project, args.film)?;
    let alone = args.scene.map(|scene| there(project, scene)).transpose()?;
    let shows = scenes_in(project, &frames, alone);
    let cameras = frames
        .shots
        .iter()
        .filter_map(|is| project.shots[&is.shot].1.camera);
    let cameras: BTreeSet<_> = cameras.filter(|_| alone.is_none()).collect();
    let chosen = args.chosen.unwrap_or_default();
    let most = &project.usual.work().timeline;
    let many = |many| usize::try_from(many).unwrap_or(usize::MAX);
    let wanted = Wanted {
        within: [
            args.from.unwrap_or(Time::from_flicks(i64::MIN)),
            args.to.unwrap_or(Time::from_flicks(i64::MAX)),
        ],
        most: many(most.marks),
    };
    // What moves, and what is chosen, by its place among all.
    let mut rows = Vec::new();
    for (scene, at) in shows.iter().map(|(scene, _)| *scene).zip(0..) {
        let motions = project.motions.iter();
        let moves = motions.filter(|((there, id), motion)| {
            *there == scene && !cameras.contains(id) && says_a_moment(motion)
        });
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
    let count = rows.len();
    let find = args.find.unwrap_or_default();
    let found = rows
        .iter()
        .enumerate()
        .filter(|(_, (_, _, id))| find.contains(id))
        .map(|(at, (_, _, id))| object([("placement", text(id)), ("at", (at as i64).write())]))
        .collect();
    let first = many(args.first.unwrap_or(0).max(0));
    let end = first.saturating_add(many(args.rows.unwrap_or(most.rows).max(0)));
    let mut at = 0;
    rows.retain(|(_, _, id)| {
        at += 1;
        // Whoever goes through them has seen those that are chosen, or comes to them.
        (first < at && at <= end) || (args.first.is_none() && chosen.contains(id))
    });
    let left = (count - rows.len()) as i64;

    let rows = rows.into_iter().map(|(at, _, id)| {
        let (scene, shows) = &shows[at];
        let (marks, ends) = marks_in(project, *scene, id);
        let of = marks.len() as i64;
        let bars = match alone {
            Some(_) => wanted.bars(ends.into_iter()),
            None => {
                let all = ends.into_iter().flat_map(|ends| shows.during(ends));
                wanted.bars(all.map(|one| [one.from, one.to]))
            }
        };
        let marks = match alone {
            Some(_) => wanted.marks(marks.into_iter().map(|mark| Seen {
                at: mark.t,
                shot: None,
                id,
                mark,
                until: mark.leaves,
            })),
            None => {
                let all = marks.into_iter();
                wanted.marks(all.flat_map(|mark| seen_in(shows, id, mark)))
            }
        };
        object([
            ("placement", text(id)),
            ("scene", text(scene)),
            ("bars", bars),
            ("ends", ends.write()),
            ("marks", marks),
            ("of", of.write()),
        ])
    });
    let rows = Is::List(rows.collect()).into();
    let motions = project.motions.iter();
    let mut motions = motions.filter(|((_, id), _)| cameras.contains(id));
    // Where no camera goes anywhere there is nothing to say about them.
    let through = motions.any(|(_, motion)| says_a_moment(motion));
    let through = through.then(|| cameras_in(project, &shows, &cameras, &wanted));
    let used = alone.iter().flat_map(|_| shows[0].1.used());
    let used = used.map(|(shot, [from, to])| {
        object([
            ("shot", text(shot)),
            ("from", from.write()),
            ("to", to.write()),
        ])
    });
    Ok(object([
        ("rows", rows),
        ("cameras", through.unwrap_or_else(|| Is::Nothing.into())),
        ("first", (first.min(count) as i64).write()),
        ("all", (count as i64).write()),
        ("more", left.write()),
        ("found", Is::List(found).into()),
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
