//! What follows from a project and not from the time, so that it is made only once.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use kino_document::{Breaks, LayerId, Place, PlacementId, Places, Point, Project, SceneId};
use kino_frame::MeshKey;
use kino_math::{FrameRate, Time};
use kino_mesh::Solid;

use crate::all_in::AllIn;
use crate::film::in_shot::InShot;
use crate::order::{Needs, Order};
use crate::still::{StillOne, Stills};
use crate::way::Track;
use crate::way::follow::Moment;
use crate::way::trace::Trace;
use crate::way::trail::{Frames, Trails};

/// The number of a layer, and its path.
type Tracks = Vec<(usize, Rc<Track>)>;
type Traces = Vec<((PlacementId, Option<LayerId>), Rc<Trace>)>;

/// The measured paths, what is calculated before what, and all that stands still, for whoever asks
/// about one project again and again. An answer is the same with it and without, to the last bit.
/// What was changed without [`Project::apply`] or [`Project::change`] needs a new one.
#[derive(Default)]
pub struct Kept {
    /// The number of the project that all of it is about.
    number: Option<u64>,
    /// What was broken in it then.
    broken: Breaks,
    tracks: BTreeMap<(SceneId, PlacementId), Tracks>,
    orders: BTreeMap<SceneId, Rc<Order>>,
    /// Each with what changed since.
    stills: BTreeMap<SceneId, (Rc<Stills>, BTreeSet<PlacementId>)>,
    /// Where things are at the moments that others look at which follow them.
    pub(crate) moments: BTreeMap<Moment, Rc<StillOne>>,
    /// Those of them that have to be calculated, the first one last.
    pub(crate) open: Vec<Moment>,
    /// Whether one of them is calculated right now.
    pub(crate) inside: bool,
    /// The same of the project in which all that is in others stands by itself, when there is any.
    pub(crate) all: Option<Box<AllIn>>,
    /// Whether there is, and for which number of the project that was so.
    pub(crate) groups: Option<(u64, bool)>,
    /// What stands in what, for the one of that project.
    pub(crate) places: Option<Rc<Places>>,
    /// Whether somebody only looks at where things are, and not at how fast.
    pub(crate) no_speeds: bool,
    /// Whether somebody only looks at where things are, and not at how much light there is.
    pub(crate) no_light: bool,
    /// The triangles of the shapes that rays came near. A key stands for the same shape always.
    pub(crate) solids: Vec<(MeshKey, Rc<Solid>)>,
    /// The paths that somebody saw, each in one of its layers, in the order of those.
    pub(crate) traces: Traces,
    /// Where everything goes in the scenes that somebody saw, and what changed since.
    pub(crate) trails: Vec<(SceneId, Trails, BTreeSet<PlacementId>)>,
    /// The frames at which they were, for this project, scene and rate and when it was there.
    pub(crate) frames: Option<((u64, SceneId, FrameRate, Time), Frames)>,
    /// The last shot that had something of its own.
    pub(crate) shot: Option<Box<InShot>>,
    /// How many of them were calculated.
    #[cfg(test)]
    pub looked: usize,
    /// How many paths and orders were made.
    #[cfg(test)]
    pub made: [usize; 2],
    /// How many places and directions were calculated.
    #[cfg(test)]
    pub stood: usize,
    /// How many that stand still were calculated.
    #[cfg(test)]
    pub stills_made: usize,
    /// How many trails were made.
    #[cfg(test)]
    pub trails_made: usize,
    /// Whether everything counts as moving.
    #[cfg(test)]
    pub all_move: bool,
}

impl Kept {
    /// For whoever looks at where things are, and not at how much light there is: to measure a sky
    /// takes long. All that is evaluated in there is as bright as a sunny day.
    pub fn unlit<T>(&mut self, look: impl FnOnce(&mut Self) -> T) -> T {
        let was = std::mem::replace(&mut self.no_light, true);
        let is = look(self);
        self.no_light = was;
        is
    }

    /// Forgets what is not so in this project any more.
    pub(crate) fn catch_up(&mut self, project: &Project) {
        let number = project.number();
        if self.number == Some(number) {
            return;
        }
        let since = self.number.and_then(|number| project.since(number));
        self.number = Some(number);
        self.traces.clear();
        // What is broken does not look anywhere. That can also be so only for a while, when
        // somebody holds something where it cannot be, so what counts is what came of it.
        if self.broken != *project.broken() {
            self.broken = project.broken().clone();
            self.orders.clear();
            self.stills.clear();
            self.trails.clear();
            self.moments.clear();
        }
        let Some(since) = since else {
            self.forget();
            return;
        };
        let mut entities = BTreeSet::new();
        for what in since {
            // Whatever is in a scene can be on the way to one of them.
            let apart = matches!(
                what,
                None | Some(
                    Place::Location(_)
                        | Place::Film(_)
                        | Place::Shot(..)
                        | Place::Row(..)
                        | Place::Data(_)
                )
            );
            if !apart {
                self.moments.clear();
            }
            match what {
                Some(Place::Project) => self.forget(),
                Some(Place::Motion(scene, id)) => {
                    self.tracks.remove(&(scene, id));
                    self.has_changed(project, scene, id);
                }
                Some(Place::Placement(scene, id)) => self.has_changed(project, scene, id),
                Some(Place::Scene(scene)) => {
                    self.orders.remove(&scene);
                    self.stills.remove(&scene);
                }
                Some(
                    Place::Entity(id)
                    | Place::Code(id, _)
                    | Place::Within(id, _)
                    | Place::WithinMotion(id, _),
                ) => _ = entities.insert(id),
                // Nothing in a scene is made of these.
                Some(
                    Place::Location(_)
                    | Place::Film(_)
                    | Place::Shot(..)
                    | Place::Row(..)
                    | Place::Data(_),
                )
                | None => {}
            }
        }
        if entities.is_empty() {
            return;
        }
        let is_one = |id: &PlacementId| {
            let is = project.placements.get(id);
            is.is_some_and(|(_, is)| entities.contains(&is.entity))
        };
        for (stills, changed) in self.stills.values_mut() {
            changed.extend(stills.numbers.iter().copied().filter(is_one));
        }
        for (_, trails, changed) in &mut self.trails {
            changed.extend(trails.all.iter().map(|(id, _)| *id).filter(is_one));
        }
    }

    pub(crate) fn forget(&mut self) {
        self.tracks.clear();
        self.orders.clear();
        self.stills.clear();
        self.trails.clear();
        self.moments.clear();
    }

    /// Whoever moves something changes its record all the time, but not what it needs.
    fn has_changed(&mut self, project: &Project, scene: SceneId, id: PlacementId) {
        if let Some((_, changed)) = self.stills.get_mut(&scene) {
            changed.insert(id);
        }
        let mut trails = self.trails.iter_mut();
        if let Some((.., changed)) = trails.find(|(of, ..)| *of == scene) {
            changed.insert(id);
        }
        if let Some(order) = self.orders.get(&scene)
            && order.need(id) != Needs::in_scene(project, scene, id).as_ref()
        {
            self.orders.remove(&scene);
        }
    }

    pub(crate) fn order(&mut self, project: &Project, scene: SceneId) -> Rc<Order> {
        self.catch_up(project);
        let order = self.orders.entry(scene).or_insert_with(|| {
            #[cfg(test)]
            (self.made[1] += 1);
            Rc::new(Order::of(project, scene))
        });
        Rc::clone(order)
    }

    /// Everything in a scene that stands still, and what is to be calculated of the others.
    pub(crate) fn stills(&mut self, project: &Project, scene: SceneId) -> Rc<Stills> {
        let order = self.order(project, scene);
        let was = self.stills.remove(&scene);
        let same = |(was, changed): &&(Rc<Stills>, BTreeSet<_>)| {
            changed.is_empty() && Rc::ptr_eq(&was.order, &order)
        };
        let stills = match was.as_ref().filter(same) {
            Some((was, _)) => Rc::clone(was),
            None => Rc::new(Stills::new(self, project, scene, order, was.as_ref())),
        };
        let kept = (Rc::clone(&stills), BTreeSet::new());
        self.stills.insert(scene, kept);
        stills
    }

    /// The path of this placement in the layer `at`, which goes through these points.
    pub(crate) fn track(
        &mut self,
        project: &Project,
        of: (SceneId, PlacementId),
        at: usize,
        points: &[Point],
    ) -> Rc<Track> {
        self.catch_up(project);
        let all = self.tracks.entry(of).or_default();
        if let Some((_, track)) = all.iter().find(|(is, _)| *is == at) {
            return Rc::clone(track);
        }
        #[cfg(test)]
        (self.made[0] += 1);
        let track = Rc::new(Track::of(points));
        all.push((at, Rc::clone(&track)));
        track
    }
}
