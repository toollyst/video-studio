//! What follows from a project and not from the time, so that it is made only once.

use std::collections::BTreeMap;
use std::rc::Rc;

use kino_document::{Place, PlacementId, Point, Project, SceneId};

use crate::order::{Needs, Order};
use crate::way::Track;

/// The number of a layer, and its path.
type Tracks = Vec<(usize, Rc<Track>)>;

/// The measured paths and what is calculated before what, for whoever asks about one project
/// again and again. An answer is the same with it and without, to the last bit. What was changed
/// without [`Project::apply`] or [`Project::change`] needs a new one.
#[derive(Default)]
pub struct Kept {
    /// The number of the project that all of it is about.
    number: Option<u64>,
    tracks: BTreeMap<(SceneId, PlacementId), Tracks>,
    orders: BTreeMap<SceneId, Rc<Order>>,
    /// How many paths and orders were made.
    #[cfg(test)]
    pub made: [usize; 2],
    /// How many places and directions were calculated.
    #[cfg(test)]
    pub stood: usize,
}

impl Kept {
    /// Forgets what is not so in this project any more.
    fn catch_up(&mut self, project: &Project) {
        let number = project.number();
        if self.number == Some(number) {
            return;
        }
        let since = self.number.and_then(|number| project.since(number));
        self.number = Some(number);
        let Some(since) = since else {
            self.tracks.clear();
            self.orders.clear();
            return;
        };
        for what in since {
            match what {
                Some(Place::Project) => {
                    self.tracks.clear();
                    self.orders.clear();
                }
                // What is broken does not look anywhere.
                None => self.orders.clear(),
                Some(Place::Motion(scene, id)) => {
                    self.tracks.remove(&(scene, id));
                    self.is_in_order(project, scene, id);
                }
                Some(Place::Placement(scene, id)) => self.is_in_order(project, scene, id),
                Some(Place::Scene(scene)) => _ = self.orders.remove(&scene),
                Some(_) => {}
            }
        }
    }

    /// Whoever moves something changes its record all the time, but not what it needs.
    fn is_in_order(&mut self, project: &Project, scene: SceneId, id: PlacementId) {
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
