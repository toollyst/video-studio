//! What moves while a shutter is open.

use kino_document::{Project, SceneId, ShotId};
use kino_frame::{Camera, Moment, Opened, Place, Thing};
use kino_math::{FrameRate, Time, length, subtract};

use crate::kept::Kept;
use crate::look::color::film_of;
use crate::scene::{SceneMoment, Through};

/// When one end of a way is so many times as far away as the other, it is looked at whether
/// something jumps there.
const UNLIKE: f64 = 4.0;

/// How far something goes from one place to the other, with everything that is a metre from it.
pub(crate) fn far(a: &Place, b: &Place) -> f64 {
    let of = |is: &Place| is.turn.columns();
    let axes = of(a).into_iter().zip(of(b));
    let axes = axes.map(|(a, b)| length(subtract(a, b)));
    axes.fold(length(subtract(a.at, b.at)), f64::max)
}

/// How far a camera does, or how much its lens becomes another one.
pub(crate) fn far_seen(a: &Camera, b: &Camera) -> f64 {
    far(&a.place, &b.place).max(a.zoomed(b))
}

/// Where each thing of `now` is at another moment, when it is there. Those of one placement have
/// the same number, and are in the same order always.
fn there<'a>(now: &'a [Thing], then: &'a [Thing]) -> Vec<Option<&'a Place>> {
    let mut then = then.chunk_by(|a, b| a.number == b.number).peekable();
    let mut all = Vec::with_capacity(now.len());
    for some in now.chunk_by(|a, b| a.number == b.number) {
        while then.peek().is_some_and(|is| is[0].number < some[0].number) {
            then.next();
        }
        let same = |is: &&[Thing]| is[0].number == some[0].number && is.len() == some.len();
        match then.peek().copied().filter(same) {
            Some(is) => all.extend(is.iter().map(|thing| Some(&thing.place))),
            None => all.extend(some.iter().map(|_| None)),
        }
    }
    all
}

/// The film rate of this shot, or the usual one.
pub(crate) fn rate_of(project: &Project, shot: Option<ShotId>) -> FrameRate {
    let [frames, seconds] = film_of(project, shot).map_or([24, 1], |film| film.fps);
    let usual = || FrameRate::new(24, 1).unwrap_or_else(|| unreachable!("it can be counted"));
    FrameRate::new(frames, seconds).unwrap_or_else(usual)
}

impl Kept {
    /// Says of a moment what moves in it while the shutter is open. `at` is the moment of the
    /// scene that a film shows so much later.
    pub(crate) fn open(
        &mut self,
        project: &Project,
        (shot, scene, through): (Option<ShotId>, SceneId, &Through),
        is: &mut SceneMoment,
        at: impl Fn(Time) -> Time,
    ) {
        let camera = &is.moment.camera;
        let spread = camera.exposure.spread();
        let spread = spread.filter(|_| is.camera.is_some() && camera.flat.is_none());
        let Some([from, to]) = spread else { return };
        let rate = rate_of(project, shot);
        let mut look = |by: i64| {
            let time = at(Time::from_flicks(by));
            self.unlit(|kept| {
                kept.evaluate_as_seen(project, shot, (scene, time), through.clone())
                    .moment
            })
        };
        // What comes at the very moment in which it closes is not seen any more.
        let to = rate.share(to).flicks();
        let [first, last] = [look(rate.share(from).flicks()), look((to - 1).max(0))];
        is.moment.opened = opened(&is.moment, &first, &last, || look(-1));
    }
}

/// The same from what is seen at both ends. `before` is just before the moment itself.
pub(crate) fn opened(
    now: &Moment,
    first: &Moment,
    last: &Moment,
    before: impl FnOnce() -> Moment,
) -> Option<Opened> {
    // It takes one picture, with one exposure.
    let its = now.camera;
    let mut cameras = [first.camera, last.camera].map(|end| Camera {
        ev: its.ev,
        exposure: its.exposure,
        ..end
    });
    let ends = [first, last].map(|end| there(&now.things, &end.things));
    let mut places: Vec<_> = (now.things.iter().enumerate())
        .map(|(n, thing)| {
            let [a, b] = [ends[0][n]?, ends[1][n]?];
            (*a != thing.place || *b != thing.place).then_some([*a, *b])
        })
        .collect();
    let jumps = |[a, b]: [f64; 2]| a > UNLIKE * b;
    let camera = &now.camera;
    let seen = cameras.each_ref().map(|end| far_seen(camera, end));
    let ways = |thing: &Thing, [a, b]: &[Place; 2]| [far(&thing.place, a), far(&thing.place, b)];
    let mut all = now.things.iter().zip(&places);
    let any = all.any(|(thing, is)| is.as_ref().is_some_and(|is| jumps(ways(thing, is))));
    if any || jumps(seen) {
        let before = before();
        if far_seen(camera, &before.camera) * 2.0 > seen[0] {
            cameras[0] = *camera;
        }
        let old = there(&now.things, &before.things);
        for ((thing, is), old) in now.things.iter().zip(&mut places).zip(old) {
            let (Some([a, b]), Some(old)) = (*is, old) else {
                continue;
            };
            if far(&thing.place, old) * 2.0 > far(&thing.place, &a) {
                *is = (b != thing.place).then_some([thing.place, b]);
            }
        }
    }
    let goes = cameras.iter().any(|end| far_seen(camera, end) > 0.0);
    (goes || places.iter().any(Option::is_some)).then_some(Opened { cameras, places })
}
