//! One frame as several moments, all of them while its shutter is open.

use kino_document::{PlacementId, Project};
use kino_frame::{Opened, Place, Thing};
use kino_math::Time;

use super::{FilmFrames, FilmMoment, later, time_in_shot};
use crate::kept::Kept;
use crate::scene::{SceneMoment, Through};
use crate::way::opened::{far, far_seen, opened, rate_of};

/// A frame of a film, and what there is to know to see any part of the time in which it is made.
pub struct WholeFrame {
    /// All of that time at once.
    pub is: FilmMoment,
    open: Option<Open>,
}

struct Open {
    through: Through,
    /// When it opens and when it closes, in flicks from the moment of the frame.
    ends: [i64; 2],
    /// What becomes another one all at once at that moment.
    leaps: Leaps,
}

/// These are never seen as they were: whoever makes something stand elsewhere from a frame on
/// does not want to see it at both places in there.
#[derive(Default)]
struct Leaps {
    /// The numbers of the things, in their order.
    things: Vec<u32>,
    /// Whether the camera does, or the light, or what is behind everything.
    rest: bool,
}

/// Whether these are the same thing, wherever they are.
fn alike(a: &Thing, b: &Thing) -> bool {
    (a.mesh, a.paint, a.seen, a.shadow) == (b.mesh, b.paint, b.seen, b.shadow)
        && a.surface == b.surface
        && a.maps == b.maps
}

/// Those of `things` that have this number.
fn with_number(things: &[Thing], number: u32) -> &[Thing] {
    let from = things.partition_point(|thing| thing.number < number);
    let many = things[from..].partition_point(|thing| thing.number == number);
    &things[from..from + many]
}

/// Whether what has one number does. Its way to `now` is then longer in the last moment than in
/// all of the time before, or something else of it is new.
fn thing_leaps([first, before, now]: [&[Thing]; 3]) -> bool {
    if before.len() != now.len() {
        return first.len() == before.len();
    }
    if first.len() != now.len() {
        return false;
    }
    let mut all = first.iter().zip(before).zip(now);
    all.any(|((first, before), now)| {
        let last = far(&now.place, &before.place);
        last > 0.0 && last * 2.0 > far(&now.place, &first.place)
            || alike(first, before) && !alike(before, now)
    })
}

/// Whether two moments are the same but for their things and where the camera is.
#[inline(never)]
fn same_rest(a: &SceneMoment, b: &SceneMoment) -> bool {
    let [seen, other] = [&a.moment, &b.moment];
    seen.lights == other.lights
        && (seen.fog, seen.corners) == (other.fog, other.corners)
        && (a.sky, a.daylight) == (b.sky, b.daylight)
        && a.hour == b.hour
        && a.photo == b.photo
        && a.plain == b.plain
}

impl Leaps {
    #[inline(never)]
    fn between(first: &SceneMoment, before: &SceneMoment, now: &SceneMoment) -> Self {
        let all = [first, before, now];
        let mut numbers: Vec<u32> = Vec::new();
        for things in [&before.moment.things, &now.moment.things] {
            let mut last = None;
            for thing in things {
                let number = thing.number;
                if last.replace(number) == Some(number) {
                    continue;
                }
                let its = all.map(|is| with_number(&is.moment.things, number));
                // Those that were there before come first.
                let is_new = std::ptr::eq(things, &before.moment.things) || its[1].is_empty();
                if is_new && thing_leaps(its) {
                    numbers.push(number);
                }
            }
        }
        kino_math::sort_by(&mut numbers, u32::cmp);
        let [camera, is, was] = [now, before, first].map(|is| &is.moment.camera);
        let last = far_seen(camera, is);
        let leaps = last > 0.0 && last * 2.0 > far_seen(camera, was);
        Self {
            things: numbers,
            rest: leaps || same_rest(first, before) && !same_rest(before, now),
        }
    }

    fn any(&self) -> bool {
        self.rest || !self.things.is_empty()
    }

    /// Everything as in the first, but what leaps as in the second.
    fn mixed(&self, is: SceneMoment, then: SceneMoment) -> SceneMoment {
        let mut all: Vec<(Thing, Option<[Place; 2]>)> = Vec::new();
        for (of, leaps) in [(&is, false), (&then, true)] {
            let ways = of.moment.opened.as_ref().map(|is| &is.places);
            for (at, thing) in of.moment.things.iter().enumerate() {
                if self.things.binary_search(&thing.number).is_ok() == leaps {
                    all.push((thing.clone(), ways.and_then(|ways| ways[at])));
                }
            }
        }
        kino_math::sort_by(&mut all, |(a, _), (b, _)| a.number.cmp(&b.number));
        let (mut is, other) = if self.rest { (then, is) } else { (is, then) };
        let cameras = is.moment.opened.take().map(|is| is.cameras);
        let moves = cameras.is_some() || all.iter().any(|(_, way)| way.is_some());
        let (things, places) = all.into_iter().unzip();
        is.moment.opened = moves.then(|| Opened {
            cameras: cameras.unwrap_or([is.moment.camera; 2]),
            places,
        });
        is.moment.things = things;
        for (key, shape) in &other.shapes {
            is.shapes.insert(*key, *shape);
        }
        for (key, picture) in &other.pictures {
            is.pictures.insert(*key, picture.clone());
        }
        is
    }
}

impl Kept {
    /// The frame `n` of a film, as [`Kept::evaluate_film_by`] gives it, for
    /// [`Kept::evaluate_part`].
    #[must_use]
    #[inline(never)]
    pub fn evaluate_frame(
        &mut self,
        project: &Project,
        frames: &FilmFrames,
        n: i64,
        camera: Option<PlacementId>,
    ) -> Option<WholeFrame> {
        let (this, project) = self.all_in(project);
        let is = this.evaluate_film_by(project, frames, n, 0.0, camera)?;
        let scene = is.scene.unwrap_or_default();
        let places = this.places.as_ref();
        let camera = camera.map(|id| places.map_or(id, |is| is.meant(scene, id)));
        let open = this.opens(project, &is, camera);
        Some(WholeFrame { is, open })
    }

    fn opens(
        &mut self,
        project: &Project,
        is: &FilmMoment,
        camera: Option<PlacementId>,
    ) -> Option<Open> {
        is.scene.filter(|_| is.at.camera.is_some())?;
        let seen = is.at.moment.camera;
        let spread = seen.exposure.spread().filter(|_| seen.flat.is_none())?;
        let rate = rate_of(project, Some(is.shot));
        let mut open = Open {
            through: camera.or(project.shots.get(&is.shot)?.1.camera).into(),
            ends: spread.map(|part| rate.share(part).flicks()),
            leaps: Leaps::default(),
        };
        if open.ends[0] < 0 {
            let mut look = |by| self.unlit(|kept| kept.look(project, is, &open.through, by));
            let [first, before, now] = [look(open.ends[0])?, look(-1)?, look(0)?];
            open.leaps = Leaps::between(&first, &before, &now);
        }
        Some(open)
    }

    /// What the scene of a frame is like so many flicks after it.
    fn look(
        &mut self,
        project: &Project,
        is: &FilmMoment,
        through: &Through,
        by: i64,
    ) -> Option<SceneMoment> {
        let (_, shot) = project.shots.get(&is.shot)?;
        let at = later(
            shot,
            time_in_shot(rate_of(project, Some(is.shot)), is.k, 0.0),
        );
        let time = at(Time::from_flicks(by));
        Some(self.evaluate_as_seen(project, Some(is.shot), (is.scene?, time), through.clone()))
    }

    /// The part `n` of `of` equally long ones of the time in which this frame is made: the scene
    /// in the middle of it, with what moves from its beginning to its end. The mean of all of
    /// them is the frame. `None` when each is the frame itself, because there is no such time.
    #[must_use]
    #[inline(never)]
    pub fn evaluate_part(
        &mut self,
        project: &Project,
        frame: &WholeFrame,
        [n, of]: [u32; 2],
    ) -> Option<SceneMoment> {
        let open = frame.open.as_ref().filter(|_| of > 1)?;
        let (this, project) = self.all_in(project);
        let is = this.part(project, frame, open, open.ends, [n, of])?;
        if !open.leaps.any() {
            return Some(is);
        }
        // The same part of only the time that is left from the frame on.
        let left = open.ends.map(|end| end.max(0));
        let then = this.part(project, frame, open, left, [n, of])?;
        Some(open.leaps.mixed(is, then))
    }

    #[inline(never)]
    fn part(
        &mut self,
        project: &Project,
        frame: &WholeFrame,
        open: &Open,
        [from, to]: [i64; 2],
        [n, of]: [u32; 2],
    ) -> Option<SceneMoment> {
        let long = i128::from(to - from);
        // Of an even number of halves.
        let at = |halves: u32| {
            let part = long * i128::from(halves) / (2 * i128::from(of));
            from + i64::try_from(part).unwrap_or(0)
        };
        let [first, middle, last] = [2 * n, 2 * n + 1, 2 * n + 2].map(at);
        let mut is = self.look(project, &frame.is, &open.through, middle)?;
        // It takes one picture, with one exposure.
        let whole = &frame.is.at.moment;
        (is.moment.camera.ev, is.moment.camera.exposure) = (whole.camera.ev, whole.camera.exposure);
        is.moment.finish = whole.finish;
        let mut look = |by| {
            let is = self.unlit(|kept| kept.look(project, &frame.is, &open.through, by));
            Some(is?.moment)
        };
        // What comes at the very moment in which it ends is not seen any more.
        let ends = [look(first)?, look((last - 1).max(first))?];
        let before = look(middle - 1)?;
        is.moment.opened = opened(&is.moment, &ends[0], &ends[1], || before);
        Some(is)
    }
}
