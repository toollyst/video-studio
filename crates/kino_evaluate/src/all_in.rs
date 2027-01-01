//! Scenes that stand in others.

use std::rc::Rc;
use std::sync::Arc;

use kino_document::{Place, PlacementId, Places, Project, SceneId, Unfolded};
use kino_frame::Thing;

use crate::kept::Kept;
use crate::scene::{SceneMoment, Through};

/// The project in which everything has a placement of its own, and what is kept of that.
pub(crate) struct AllIn {
    unfolded: Unfolded,
    kept: Kept,
}

impl Kept {
    /// One for a project in which these stand in others.
    pub(crate) fn in_places(places: Option<Rc<Places>>) -> Self {
        let mut new = Self::default();
        new.places = places;
        new
    }

    /// What is calculated of a project: that in which all that is in others stands by itself, and
    /// what is kept of it. When there are no such others, it is the project itself.
    pub(crate) fn all_in<'a, 'b>(&'a mut self, project: &'b Project) -> (&'a mut Self, &'b Project)
    where
        'a: 'b,
    {
        if !self.has_groups(project) {
            self.all = None;
            return (self, project);
        }
        let all = match self.all.take() {
            Some(mut all) => {
                all.unfolded.catch_up(project);
                all
            }
            None => Box::new(AllIn {
                unfolded: Unfolded::of(project),
                kept: Self::default(),
            }),
        };
        let (light, speeds) = (self.no_light, self.no_speeds);
        let AllIn { unfolded, kept } = &mut **self.all.insert(all);
        (kept.no_light, kept.no_speeds) = (light, speeds);
        #[cfg(test)]
        (kept.all_move = self.all_move);
        kept.places = Some(Rc::clone(unfolded.places()));
        (kept, unfolded.project())
    }

    /// Only an entity can have another scene in it, and somebody who moves something does not
    /// change any.
    fn has_groups(&mut self, project: &Project) -> bool {
        let number = project.number();
        let known = self.groups.and_then(|(was, has)| {
            let mut since = project.since(was)?;
            let same = since.all(|at| !matches!(at, Some(Place::Entity(_))));
            same.then_some(has)
        });
        let has = known.unwrap_or_else(|| project.has_groups());
        self.groups = Some((number, has));
        has
    }

    /// The camera that is meant in this scene.
    pub(crate) fn meant(&self, scene: SceneId, through: Through) -> Through {
        match (through, &self.places) {
            (Through::Camera(Some(id)), Some(places)) => {
                Through::Camera(Some(places.meant(scene, id)))
            }
            (through, _) => through,
        }
    }

    /// What is in others counts as those: nobody sees what they are made of.
    pub(crate) fn as_one(&self, project: &Project, all: &mut SceneMoment) {
        let Some(places) = &self.places else {
            return;
        };
        for (id, why) in &mut all.left_out {
            let Some(inside) = places.inside(*id) else {
                continue;
            };
            let one = project.placements.get(id).map(|(_, one)| one);
            let entity = one.and_then(|one| project.entities.get(&one.entity));
            let name = one.and_then(|one| one.label.clone());
            let name = name.or_else(|| Some(entity?.name.clone()));
            *why = format!("\"{}\" in it: {why}", name.unwrap_or_default());
            *id = inside.outer;
        }
        kino_math::sort_by(&mut all.left_out, |(a, _), (b, _)| a.cmp(b));
        for (id, _) in &mut all.overlays {
            *id = places.outer(*id);
        }
        let boxes = std::mem::take(&mut all.boxes).into_iter();
        // Of several in one it is the middle of the first one.
        for (id, at) in boxes {
            all.boxes.entry(places.outer(id)).or_insert(at);
        }
    }

    /// Whom the numbers of a scene stand for.
    pub(crate) fn outer(&self, numbers: &Arc<Vec<PlacementId>>) -> Outer {
        let Some(places) = &self.places else {
            return Outer {
                ids: Arc::clone(numbers),
                of: None,
            };
        };
        let outer: Vec<_> = numbers.iter().map(|id| places.outer(*id)).collect();
        let mut ids = outer.clone();
        kino_math::sort_by(&mut ids, PlacementId::cmp);
        ids.dedup();
        let number = |id| ids.binary_search(id).map_or(0, |at| at as u32);
        let of = Some(outer.iter().map(number).collect());
        Outer {
            ids: Arc::new(ids),
            of,
        }
    }
}

/// What really stands in a scene, in order. All that is in one of these has one number.
#[derive(Clone)]
pub(crate) struct Outer {
    pub ids: Arc<Vec<PlacementId>>,
    /// The number of each one that is calculated. `None` when they are the same.
    of: Option<Rc<[u32]>>,
}

impl Outer {
    /// The same things with the numbers they have for whoever looks at them.
    pub fn seen(&self, mut things: Vec<Thing>) -> Vec<Thing> {
        if let Some(of) = &self.of {
            for thing in &mut things {
                thing.number = of[thing.number as usize];
            }
            kino_math::sort_by(&mut things, |a, b| a.number.cmp(&b.number));
        }
        things
    }

    /// As [`Outer::seen`], of things that are kept.
    pub fn seen_kept(&self, things: &Arc<Vec<Thing>>) -> Arc<Vec<Thing>> {
        match &self.of {
            Some(_) => Arc::new(self.seen(things.to_vec())),
            None => Arc::clone(things),
        }
    }
}
