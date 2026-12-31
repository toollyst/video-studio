//! At which moments of a film a moment of a scene is seen: never, once, or several times.
//!
//! The scene can run slower, stand still and turn around in a shot. Its map is cut into pieces in
//! which it only goes one way, and in each the moment is found by halving, all in whole numbers.

use kino_document::{Project, SceneId, Shot, ShotId};
use kino_math::Time;

use crate::differs::{end_of, marks_of, moments_of};
use crate::film::longer::MOST;
use crate::film::time_map::{scene_time, spans};
use crate::film::{FilmFrames, ShotFrames, scene_of};

/// The moments of a film from `from` to `to`, both of them, at which a moment is seen. That is
/// one, unless the scene stands still or runs very slowly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    /// Which shot shows it.
    pub shot: ShotId,
    /// The first moment.
    pub from: Time,
    /// The last one.
    pub to: Time,
    /// The number of the frame that comes nearest to `from`.
    pub frame: i64,
}

/// Where a moment is that no shot shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beside {
    /// The shot that comes nearest to it.
    pub shot: ShotId,
    /// How long after the last moment that the shot shows, or below 0 before the first one.
    pub by: Time,
    /// When the film would show it if that shot began earlier or went on, up to a day. `None`
    /// when it would never come there.
    pub film: Option<Time>,
}

/// The moment of its scene that a shot shows at a moment of the film, also when that is before
/// it begins or after it ends. `None` when the shot is not in the film.
#[must_use]
pub fn seen_by(project: &Project, frames: &FilmFrames, shot: ShotId, film: Time) -> Option<Time> {
    let is = frames.shots.iter().find(|is| is.shot == shot)?;
    let (_, shot) = project.shots.get(&shot)?;
    let start = frames.rate.start_of(is.first).flicks();
    let in_shot = film.flicks().saturating_sub(start);
    Some(scene_time(shot, Time::from_flicks(in_shot)))
}

/// The shot at a moment of the film, how long it has been seen, and the moment of its scene.
#[must_use]
pub fn seen_at(project: &Project, frames: &FilmFrames, film: Time) -> Option<(ShotId, i64, Time)> {
    let (is, k) = frames.at(frames.rate.frame_at(film))?;
    let start = frames.rate.start_of(is.first).flicks();
    let in_shot = Time::from_flicks(film.flicks() - start);
    let (_, shot) = project.shots.get(&is.shot)?;
    Some((is.shot, k, scene_time(shot, in_shot)))
}

/// A part of a shot in which its scene runs one way, or stands still.
struct Piece {
    /// The first and the last flick of the shot.
    ends: [i64; 2],
    /// The moments of the scene there.
    is: [i64; 2],
}

/// What a shot shows of a scene.
struct Part<'a> {
    shot: &'a Shot,
    is: ShotFrames,
    start: i64,
    pieces: Vec<Piece>,
    /// The earliest and the latest moment of the scene.
    ends: [i64; 2],
}

impl Part<'_> {
    /// From one flick of the film to another, both of them in this shot.
    fn shown(&self, frames: &FilmFrames, [from, to]: [i64; 2]) -> Shown {
        let last = self.is.first + self.is.frames - 1;
        let frame = frames.rate.nearest_frame(Time::from_flicks(from));
        Shown {
            shot: self.is.shot,
            from: Time::from_flicks(from),
            to: Time::from_flicks(to),
            frame: frame.clamp(self.is.first, last),
        }
    }
}

/// All shots of a film that show a scene.
pub struct Shows<'a> {
    frames: &'a FilmFrames,
    parts: Vec<Part<'a>>,
}

impl<'a> Shows<'a> {
    /// Looks at every shot once, so that many moments can be asked for.
    #[must_use]
    pub fn of(project: &'a Project, frames: &'a FilmFrames, scene: SceneId) -> Self {
        let parts = frames.shots.iter().filter_map(|is| {
            let (_, shot) = project.shots.get(&is.shot)?;
            let shows = scene_of(project, shot) == Some(scene) && is.frames > 0;
            let start = frames.rate.start_of(is.first).flicks();
            let end = frames.rate.start_of(is.first + is.frames).flicks();
            let pieces = shows.then(|| pieces(shot, [0, end - start]))?;
            let all = || pieces.iter().flat_map(|piece| piece.is);
            let ends = [all().min()?, all().max()?];
            Some(Part {
                shot,
                is: *is,
                start,
                pieces,
                ends,
            })
        });
        let parts = parts.collect();
        Self { frames, parts }
    }

    /// Where the moment `t` of the scene is seen, from the beginning of the film on.
    #[must_use]
    pub fn at(&self, t: Time) -> Vec<Shown> {
        let mut all: Vec<(bool, Shown)> = Vec::new();
        // Another clock can be off by the last digit, see `find`.
        let near = |part: &&Part| {
            let [first, last] = part.ends;
            (first.saturating_sub(1)..=last.saturating_add(1)).contains(&t.flicks())
        };
        for part in self.parts.iter().filter(near) {
            let mut here: Vec<Found> = Vec::new();
            for one in part.pieces.iter().filter_map(|one| find(part.shot, one, t)) {
                match here.last_mut() {
                    // Two pieces that meet at this moment show it once.
                    Some(last) if one.from <= last.to + 1 => match (last.exact, one.exact) {
                        (true, true) => last.to = one.to,
                        (false, true) => *last = one,
                        (_, false) => {}
                    },
                    _ => here.push(one),
                }
            }
            all.extend(here.into_iter().map(|one| {
                let ends = [one.from, one.to].map(|x| part.start + x);
                (one.beside, part.shown(self.frames, ends))
            }));
        }
        // At a cut, the shot that begins there shows it, and the one before only almost.
        let is_there = all.iter().any(|(beside, _)| !beside);
        all.retain(|(beside, _)| !(is_there && *beside));
        all.into_iter().map(|(_, shown)| shown).collect()
    }

    /// The parts of the film in which something is seen that goes on between two moments of the
    /// scene, and which shot shows it there.
    #[must_use]
    pub fn during(&self, [from, until]: [Time; 2]) -> Vec<Shown> {
        let mut all: Vec<Shown> = Vec::new();
        for part in &self.parts {
            let begins = all.len();
            for piece in &part.pieces {
                let [a, b] = piece.is;
                let [low, high] = [a.min(b), a.max(b)];
                let is = [low.max(from.flicks()), high.min(until.flicks())];
                let ends = if is == [low, high] {
                    piece.ends
                } else {
                    let ends = is.map(|t| find(part.shot, piece, Time::from_flicks(t)));
                    let (true, [Some(one), Some(two)]) = (is[0] <= is[1], ends) else {
                        continue;
                    };
                    [one.from.min(two.from), one.to.max(two.to)]
                };
                let [first, last] = ends.map(|x| part.start + x);
                match all[begins..].last_mut() {
                    Some(before) if first <= before.to.flicks() + 1 => {
                        before.to = Time::from_flicks(last);
                    }
                    _ => all.push(part.shown(self.frames, [first, last])),
                }
            }
        }
        all
    }

    /// The shot that comes nearest to a moment that none shows. `None` when no shot shows
    /// anything of the scene.
    #[must_use]
    pub fn beside(&self, t: Time) -> Option<Beside> {
        let t = t.flicks();
        let all = self.parts.iter().map(|part| {
            let [first, last] = part.ends;
            let by = t.saturating_sub(last).max(0) + t.saturating_sub(first).min(0);
            (part, by)
        });
        let (part, by) = all.min_by_key(|(_, by)| by.unsigned_abs())?;
        let last = part.pieces.last()?.ends[1];
        let wide = pieces(part.shot, [-MOST, last.saturating_add(MOST)]);
        let there = wide
            .iter()
            .filter_map(|piece| find(part.shot, piece, Time::from_flicks(t)));
        let there = there.flat_map(|found| [found.from, found.to]);
        let there = there.min_by_key(|x| x.saturating_sub(last).max(0) - (*x).min(0));
        Some(Beside {
            shot: part.is.shot,
            by: Time::from_flicks(by),
            film: there.map(|x| Time::from_flicks(part.start + x)),
        })
    }

    /// From which to which moment of the scene each of the shots goes.
    pub fn used(&self) -> impl Iterator<Item = (ShotId, [Time; 2])> {
        let all = self.parts.iter();
        all.map(|part| (part.is.shot, part.ends.map(Time::from_flicks)))
    }
}

/// All moments at which anything is said to happen in a scene.
pub(crate) fn moments_in(project: &Project, scene: SceneId) -> Vec<Time> {
    let said = moments_of(project, scene, |motion| {
        marks_of(motion).into_iter().map(|(t, _)| t)
    });
    said.collect()
}

/// Until when there is anything to see in a scene: until it ends, anything is said to happen, or a
/// shot shows it.
#[must_use]
pub fn goes_until(project: &Project, scene: SceneId) -> Time {
    let last = moments_in(project, scene)
        .into_iter()
        .fold(end_of(project, scene), Time::max);
    let shots = project.shots.values().map(|(_, shot)| shot);
    let shots = shots.filter(|shot| scene_of(project, shot) == Some(scene));
    let pieces = shots.flat_map(|shot| pieces(shot, [0, shot.length.flicks()]));
    let ends = pieces.flat_map(|piece| piece.is).map(Time::from_flicks);
    ends.fold(last, Time::max)
}

/// A shot in pieces, from one flick of it up to but not including another.
fn pieces(shot: &Shot, [first, end]: [i64; 2]) -> Vec<Piece> {
    let skip = shot.skip.flicks();
    let mut cuts = vec![first, end];
    for span in spans(shot) {
        let begins = span.u.flicks().saturating_sub(skip);
        cuts.push(begins);
        let (Some(to), Some(len)) = (span.to, span.len) else {
            continue;
        };
        cuts.push(begins.saturating_add(len.flicks()));
        // Where it turns around: a/b goes to c/d and is 0 at a/b : (a/b - c/d) of the way.
        let [a, b] = [span.rate.0, to.0].map(i128::from);
        let [below, under] = [span.rate.1, to.1].map(i128::from);
        let (from, to) = (a * under, b * below);
        if from.signum() * to.signum() < 0 {
            let turns = i128::from(len.flicks()) * from / (from - to);
            let turns = begins.saturating_add(turns as i64);
            // Rounded, it can still go a flick the other way right beside that.
            cuts.extend([turns, turns.saturating_add(1)]);
        }
    }
    cuts.retain(|cut| (first..=end).contains(cut));
    cuts.sort_unstable();
    cuts.dedup();
    let at = |x| scene_time(shot, Time::from_flicks(x)).flicks();
    let pieces = cuts.windows(2).map(|two| {
        let ends = [two[0], two[1] - 1];
        let is = ends.map(at);
        Piece { ends, is }
    });
    pieces.collect()
}

/// The first and the last flick of a shot at which a moment is seen.
struct Found {
    from: i64,
    to: i64,
    /// Not when the scene runs so fast that the moment is between two flicks.
    exact: bool,
    /// Whether it is not there itself, but right beside this.
    beside: bool,
}

/// Where in this piece `t` is seen. Right beside it is there too: a moment that came by way of
/// another clock can be off by the last digit.
fn find(shot: &Shot, piece: &Piece, t: Time) -> Option<Found> {
    let ([a, b], [from, to], t) = (piece.ends, piece.is, t.flicks());
    let (low, high) = (from.min(to), from.max(to));
    if !(low.saturating_sub(1)..=high.saturating_add(1)).contains(&t) {
        return None;
    }
    let back = to < from;
    let at = |x| scene_time(shot, Time::from_flicks(x)).flicks();
    // The first one for which that is so, or the one after the last.
    let first = |is: &dyn Fn(i64) -> bool| {
        let (mut under, mut over) = (a, b + 1);
        while under < over {
            let half = under + (over - under) / 2;
            if is(at(half)) {
                over = half;
            } else {
                under = half + 1;
            }
        }
        under
    };
    let comes = first(&|is| if back { is <= t } else { is >= t });
    let goes = first(&|is| if back { is < t } else { is > t }) - 1;
    if comes <= goes {
        return Some(Found {
            from: comes,
            to: goes,
            exact: true,
            beside: false,
        });
    }
    let near = [goes, comes].into_iter().filter(|x| (a..=b).contains(x));
    let near = near.min_by_key(|x| at(*x).abs_diff(t))?;
    Some(Found {
        from: near,
        to: near,
        exact: false,
        beside: !(low..=high).contains(&t),
    })
}
