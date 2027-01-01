//! Where everything that moves in a scene goes, frame by frame: with all that somebody made of its
//! way, what it follows and what it is in.

use std::collections::BTreeSet;
use std::rc::Rc;

use kino_document::{PlacementId, Project, SceneId, Usual};
use kino_math::{FrameRate, Time, length, subtract};

use crate::differs::moments;
use crate::film::time_map::scene_time;
use crate::kept::Kept;
use crate::order::Order;
use crate::still::Part;

/// No way has more places than that, and all of a scene not many more than so many. Of longer ones
/// only some frames are looked at.
const MOST: i64 = 2000;
const TOGETHER: i64 = 400_000;
/// What never goes farther than this, in metres, goes nowhere.
const STILL: f64 = 1e-3;

/// At which moments of a scene it is looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frames {
    /// That of the film.
    pub rate: FrameRate,
    /// When the frame 0 is. Nearly always at the beginning of the scene.
    pub zero: Time,
    /// The number of the first one.
    pub first: i64,
    /// From one that is looked at to the next one.
    pub step: i64,
    /// How many are looked at.
    pub count: i64,
}

impl Frames {
    /// All of a scene that any shot shows, or that something in it is about. The frames are those
    /// of a shot in which it is `now` at the beginning of one. `goes` is how many things move.
    fn of(project: &Project, scene: SceneId, rate: FrameRate, now: Time, goes: usize) -> Self {
        let mut ends: Option<[Time; 2]> = None;
        let mut take = |t: Time| {
            let [a, b] = ends.unwrap_or([t; 2]);
            ends = Some([a.min(t), b.max(t)]);
        };
        let shots = project.shots.values().map(|(_, shot)| shot);
        for shot in shots.filter(|shot| shot.scene == Some(scene) && !shot.off) {
            take(scene_time(shot, Time::default()));
            take(scene_time(shot, shot.length));
        }
        moments(project, scene).for_each(&mut take);
        let [from, to] = ends.unwrap_or_else(|| {
            let long = project.usual.marks().paths.long;
            [Time::default(), Usual::time(long)]
        });
        let zero = apart(now, rate.start_of(rate.frame_at(now)));
        let frame = |t| rate.frame_at(apart(t, zero));
        let (first, last) = (frame(from), frame(to));
        let most = (TOGETHER / goes.max(1) as i64).clamp(16, MOST);
        // One thing more does not nearly always give others.
        let step = ((last - first) / most + 1) as u64;
        let step = step.next_power_of_two() as i64;
        Self {
            rate,
            zero,
            first,
            step,
            count: (last - first) / step + 1,
        }
    }

    /// When the one with this number is, of those that are looked at.
    #[must_use]
    pub fn time(&self, number: usize) -> Time {
        let start = self.rate.start_of(self.first + number as i64 * self.step);
        Time::from_flicks(start.flicks().saturating_add(self.zero.flicks()))
    }
}

fn apart(a: Time, b: Time) -> Time {
    Time::from_flicks(a.flicks().saturating_sub(b.flicks()))
}

/// Where the middle of something is in the world at each of the [`Frames`].
pub type Trail = Vec<[f64; 3]>;

/// All of a scene.
#[derive(Clone, Default)]
pub struct Trails {
    /// `None` when nobody looked yet.
    pub frames: Option<Frames>,
    /// By the ids, as far as somebody wanted them. Those that go nowhere have none.
    pub all: Vec<(PlacementId, Option<Rc<Trail>>)>,
    /// How many are not looked at yet.
    pub waiting: usize,
}

impl Kept {
    /// The trails in a scene of those that `wants` says, at the frames of a shot in which it is
    /// `now` at the beginning of one. What did not change since the last time is not looked at
    /// again, and no more is as soon as so many places were found: whoever wants the others asks
    /// again.
    pub fn trails(
        &mut self,
        project: &Project,
        (scene, rate, now): (SceneId, FrameRate, Time),
        wants: &dyn Fn(PlacementId) -> bool,
        most: usize,
    ) -> &Trails {
        let (this, project) = self.all_in(project);
        let places = this.places.clone();
        // What stands in others has none of its own.
        let stands = |id| places.as_ref().is_none_or(|is| is.inside(id).is_none());
        let stills = this.stills(project, scene);
        let of = (project.number(), scene, rate, now);
        let known = this.frames.filter(|(is, _)| *is == of);
        let frames = known.map_or_else(
            || Frames::of(project, scene, rate, now, stills.part.here.len()),
            |(_, frames)| frames,
        );
        this.frames = Some((of, frames));
        let known = this.trails.iter().position(|(of, ..)| *of == scene);
        let known = known.map(|at| this.trails.swap_remove(at));
        let (_, was, changed) = known.unwrap_or((scene, Trails::default(), BTreeSet::new()));
        let was = Some(was).filter(|was| was.frames == Some(frames));
        let mut again = changed.clone();
        if !changed.is_empty() {
            again.extend(stills.order.moved_with(changed.iter().copied()));
        }
        let mut old = was.map_or(Vec::new(), |was| was.all).into_iter().peekable();
        let (mut all, mut left, mut waiting) =
            (Vec::new(), i64::try_from(most).unwrap_or(i64::MAX), 0);
        for number in &stills.part.here {
            let id = stills.order.needs[*number].0;
            while old.next_if(|(one, _)| *one < id).is_some() {}
            let one = old.next_if(|(one, _)| *one == id);
            if let Some(one) = one.filter(|_| !again.contains(&id)) {
                all.push(one);
            } else if !stands(id) || !wants(id) {
                // Nobody knows where that goes.
            } else if left > 0 {
                left -= frames.count;
                all.push((id, this.trail(project, (scene, id), frames).map(Rc::new)));
            } else {
                waiting += 1;
            }
        }
        let trails = Trails {
            frames: Some(frames),
            all,
            waiting,
        };
        this.trails.push((scene, trails, BTreeSet::new()));
        &this.trails[this.trails.len() - 1].1
    }

    fn trail(
        &mut self,
        project: &Project,
        (scene, id): (SceneId, PlacementId),
        frames: Frames,
    ) -> Option<Trail> {
        #[cfg(test)]
        (self.trails_made += 1);
        let order = Order::up_to(project, scene, id);
        let part = Part::all(&order);
        let mut all: Trail = Vec::with_capacity(frames.count as usize);
        // Whoever only looks at where things are does not have to know how fast they go.
        let was = std::mem::replace(&mut self.no_speeds, true);
        for number in 0..frames.count as usize {
            let is = self.stands_in(project, (scene, id), (&order, &part), frames.time(number));
            let place = is.ok().map(|is| is.whereabouts.middle);
            let place = place.filter(|p| p.iter().all(|x| x.is_finite()));
            // Where nobody can say it, it is still where it was.
            all.extend(place.or(all.last().copied()));
        }
        self.no_speeds = was;
        let first = *all.first()?;
        let goes = all.iter().any(|p| length(subtract(*p, first)) > STILL);
        (goes && all.len() == frames.count as usize).then_some(all)
    }
}

#[cfg(test)]
#[path = "../tests/trail.rs"]
mod tests;
