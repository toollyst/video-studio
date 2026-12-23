use std::fmt::Display;

use kino_document::{
    Change, Entity, EntityId, Field, Film, FilmId, Order, Place, Placement, PlacementId, Project,
    Scene, SceneId, Shot, ShotId, Step,
};

use crate::envelope::Refusal;

pub type Done<T = ()> = Result<T, Refusal>;

/// A project while one command changes it.
pub struct Work<'a> {
    pub project: &'a mut Project,
    /// The shot that was on screen.
    pub seen: Option<ShotId>,
    back: Vec<Change>,
    /// The same work once more, from the first change to the last.
    forth: Vec<Change>,
    touched: Vec<Place>,
}

/// What became of the work of one command.
pub struct Worked {
    /// What takes it back, to be made from the last change to the first.
    pub back: Vec<Change>,
    pub forth: Vec<Change>,
    /// The records it changed.
    pub touched: Vec<Place>,
}

impl<'a> Work<'a> {
    pub fn new(project: &'a mut Project, seen: Option<ShotId>) -> Self {
        let (back, forth, touched) = (Vec::new(), Vec::new(), Vec::new());
        Self {
            project,
            seen,
            back,
            forth,
            touched,
        }
    }

    /// Work that failed is taken back right here.
    pub fn end(self, done: Done) -> Done<Worked> {
        if let Err(refusal) = done {
            self.take_back();
            return Err(refusal);
        }
        let (back, forth, touched) = (self.back, self.forth, self.touched);
        Ok(Worked {
            back,
            forth,
            touched,
        })
    }

    pub fn take_back(self) {
        for change in self.back.into_iter().rev() {
            // What was there a moment ago always fits.
            let fits = self.project.apply(change);
            debug_assert!(fits.is_ok(), "{fits:?}");
        }
    }

    pub fn touched(&self) -> &[Place] {
        &self.touched
    }

    pub fn change(&mut self, change: Change) -> Done {
        let at = change.at();
        let before = self.project.record(&at);
        let back = self.project.apply(change.clone())?;
        if self.project.record(&at) != before {
            self.back.push(back);
            self.forth.push(change);
            if !self.touched.contains(&at) {
                self.touched.push(at);
            }
        }
        Ok(())
    }

    /// Does what a step needs to be taken back, or done again.
    pub fn go_the_other_way(&mut self, changes: &[Change]) -> Done {
        let mut changes = changes.iter().rev().cloned();
        changes.try_for_each(|change| self.change(change))
    }

    pub fn create(&mut self, at: Place, record: &dyn Field) -> Done {
        let is = record.write();
        self.change(Change::Create { at, is })
    }

    pub fn set(&mut self, at: Place, path: &[Step], to: &dyn Field) -> Done {
        let (path, to) = (path.into(), Some(to.write()));
        self.change(Change::Set { at, path, to })
    }

    pub fn delete(&mut self, at: Place) -> Done {
        self.change(Change::Delete { at })
    }

    /// Takes a value out, which makes it the usual one.
    pub fn clear(&mut self, at: Place, field: &'static str) -> Done {
        let (path, to) = (vec![Step::Field(field)], None);
        self.change(Change::Set { at, path, to })
    }

    pub fn entity(&self, id: EntityId) -> Done<&Entity> {
        there(self.project.entities.get(&id), "entity", id)
    }
    pub fn scene(&self, id: SceneId) -> Done<&Scene> {
        there(self.project.scenes.get(&id), "scene", id)
    }
    pub fn film(&self, id: FilmId) -> Done<&Film> {
        there(self.project.films.get(&id), "film", id)
    }
    pub fn shot(&self, id: ShotId) -> Done<&(FilmId, Shot)> {
        there(self.project.shots.get(&id), "shot", id)
    }
    pub fn placement(&self, id: PlacementId) -> Done<&(SceneId, Placement)> {
        there(self.project.placements.get(&id), "placement", id)
    }

    /// The camera a shot is taken with has to stand in the scene of the shot.
    pub fn camera(&self, scene: SceneId, id: PlacementId) -> Done {
        let (stands_in, placement) = self.placement(id)?;
        let entity = self.project.entities.get(&placement.entity);
        if *stands_in != scene {
            Err(Refusal::bad(format!("{id} stands in another scene")))
        } else if entity.is_none_or(|entity| entity.kind != "camera") {
            Err(Refusal::bad(format!("{id} is not a camera")))
        } else {
            Ok(())
        }
    }
}

pub fn there<T>(found: Option<T>, what: &str, id: impl Display) -> Done<T> {
    found.ok_or_else(|| Refusal::unknown(format!("there is no {what} {id}")))
}

/// A place between two others in their row. `None` stands for an end.
pub fn between(a: Option<&Order>, b: Option<&Order>) -> Done<Order> {
    Order::between(a, b).ok_or_else(|| Refusal::range("there is no room left at this place"))
}

/// The place after all of these.
pub fn at_the_end<'a>(all: impl Iterator<Item = &'a Order>) -> Done<Order> {
    between(all.max(), None)
}

/// Lengths are whole micrometers, so that adding up does not leave traces. Very far away a
/// number cannot hold that many digits and stays as it is.
pub fn tidy(p: [f64; 3]) -> [f64; 3] {
    p.map(|x| {
        if x.abs() < 1e9 {
            (x * 1e6).round() / 1e6
        } else {
            x
        }
    })
}
