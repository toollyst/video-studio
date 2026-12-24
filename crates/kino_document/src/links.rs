//! Which record points at which.

use std::collections::BTreeMap;

use crate::change::Place;
use crate::files::{Files, Project, Remark, first, line_of};
use crate::id::{CodeId, EntityId, FilmId, LocationId, PlacementId, SceneId, ShotId, StorySceneId};
use crate::records::{Entity, Placement};
use crate::scene_records::{Home, Row, RowId};

impl Place {
    /// The record with this id. It does not say where it stands, so it is only good for
    /// [`Place::same`].
    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        let entity = EntityId::parse(id).map(Self::Entity);
        let placement = |id| Self::Placement(SceneId::default(), id);
        entity
            .or_else(|| LocationId::parse(id).map(Self::Location))
            .or_else(|| SceneId::parse(id).map(Self::Scene))
            .or_else(|| PlacementId::parse(id).map(placement))
            .or_else(|| FilmId::parse(id).map(Self::Film))
            .or_else(|| ShotId::parse(id).map(|id| Self::Shot(FilmId::default(), id)))
            .or_else(|| RowId::parse(id).map(|id| Self::Row(Home::Project, id)))
            .or_else(|| CodeId::parse(id).map(|id| Self::Code(EntityId::default(), id)))
    }

    /// Whether both have the same id, wherever they stand. A placement and its motion are one.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        let placement = |at: &Self| match at {
            Self::Placement(_, id) | Self::Motion(_, id) => Some(*id),
            Self::Within(_, id) | Self::WithinMotion(_, id) => Some(*id),
            _ => None,
        };
        if let (Some(a), Some(b)) = (placement(self), placement(other)) {
            return a == b;
        }
        match (*self, *other) {
            (Self::Code(_, a), Self::Code(_, b)) => a == b,
            (Self::Shot(_, a), Self::Shot(_, b)) => a == b,
            (Self::Row(_, a), Self::Row(_, b)) => a == b,
            (a, b) => a == b,
        }
    }
}

impl Project {
    /// Every record that can point at others.
    #[must_use]
    pub fn pointing(&self) -> Vec<Place> {
        let mut all: Vec<Place> = self.scenes.keys().map(|id| Place::Scene(*id)).collect();
        for (id, (scene, _)) in &self.placements {
            all.push(Place::Placement(*scene, *id));
        }
        for (scene, id) in self.motions.keys() {
            all.push(Place::Motion(*scene, *id));
        }
        for (id, (film, _)) in &self.shots {
            all.push(Place::Shot(*film, *id));
        }
        for (id, (home, _)) in &self.rows {
            all.push(Place::Row(*home, *id));
        }
        all.extend(self.entities.keys().map(|id| Place::Entity(*id)));
        for (id, (group, _)) in &self.within {
            all.push(Place::Within(*group, *id));
        }
        for (group, id) in self.within_motions.keys() {
            all.push(Place::WithinMotion(*group, *id));
        }
        all.extend(self.codes.keys().map(|(of, id)| Place::Code(*of, *id)));
        all
    }

    /// The record that somebody calls `of`: an id, `pl_…/motion` or `project`.
    #[must_use]
    pub fn place(&self, of: &str) -> Option<Place> {
        if of == "project" {
            return Some(Place::Project);
        }
        if let Some(id) = of.strip_suffix("/motion") {
            let id = PlacementId::parse(id)?;
            let mut all = self.motions.keys().filter(|(_, is)| *is == id);
            let scene = all.next().map(|(scene, id)| Place::Motion(*scene, *id));
            let mut all = self.within_motions.keys().filter(|(_, is)| *is == id);
            let group = all.next().map(|(of, id)| Place::WithinMotion(*of, *id));
            return scene.or(group);
        }
        let place = match Place::of(of)? {
            // One without a text can still get one.
            Place::Code(_, id) => {
                let has = |entity: &&Entity| entity.code.iter().any(|code| code.id == id);
                let entity = self.entities.values().find(has)?.id;
                return Some(Place::Code(entity, id));
            }
            Place::Placement(_, id) if let Some((group, _)) = self.within.get(&id) => {
                Place::Within(*group, id)
            }
            Place::Placement(_, id) => Place::Placement(self.placements.get(&id)?.0, id),
            Place::Shot(_, id) => Place::Shot(self.shots.get(&id)?.0, id),
            Place::Row(_, id) => Place::Row(self.rows.get(&id)?.0, id),
            place => place,
        };
        self.has(place).then_some(place)
    }

    /// Which of these records point at what is not there: from where, and to what. What only
    /// loses its meaning then, like the target of a look, is not counted.
    #[must_use]
    pub fn loose(&self, from: &[Place]) -> Vec<(Place, Place)> {
        let mut loose = Vec::new();
        for from in from {
            for to in self.points_at(*from) {
                if !self.has(to) {
                    loose.push((*from, to));
                }
            }
        }
        loose
    }

    /// What records point at and is not there, once for everything that is missing. The records
    /// stay as they are. A shot that was made from another one does not need it any more.
    #[must_use]
    pub fn missing(&self, files: &Files) -> Vec<Remark> {
        // The first record that points there, and how many do.
        let mut all: BTreeMap<String, (Place, Place, usize)> = BTreeMap::new();
        for (from, to) in self.loose(&self.pointing()) {
            let path = to.file();
            let said = matches!((from, to), (Place::Shot(..), Place::Shot(..)))
                || matches!(from, Place::Code(..))
                || self.others.contains_key(&path);
            if said {
                continue;
            }
            let what = match to {
                Place::Placement(scene, id) if scene == SceneId::default() => {
                    format!("{id}, which is missing")
                }
                _ if files.contains_key(&path) => format!("{}, which is not in {path}", to.id()),
                _ => format!("{path}, which is missing"),
            };
            all.entry(what).or_insert((from, to, 0)).2 += 1;
        }
        let kind = |to: &Place| to.id().split('_').next().map(String::from);
        let all = first(all.into_iter().map(|one| (kind(&one.1.1), one)));
        let all = all.map(|((what, (from, to, count)), more)| {
            let file = from.file();
            let line = files.get(&file).map_or(1, |bytes| line_of(bytes, &to.id()));
            let others = match count {
                1 => String::new(),
                2 => " (and 1 more does)".into(),
                _ => format!(" (and {} more do)", count - 1),
            };
            let say = format!("it points at {what}{others}");
            Remark { file, line, say }.and(more)
        });
        all.collect()
    }

    fn points_at(&self, from: Place) -> Vec<Place> {
        let mut to = Vec::new();
        match from {
            Place::Scene(id) => {
                if let Some(scene) = self.scenes.get(&id) {
                    to.push(Place::Location(scene.location));
                    to.extend(scene.story_scene.map(story));
                    let lights = [scene.sky.sun, scene.sky.moon].into_iter().flatten();
                    to.extend(lights.map(|light| Place::Placement(id, light)));
                }
            }
            Place::Placement(scene, id) => {
                if let Some((_, placement)) = self.placements.get(&id).filter(|_| self.has(from)) {
                    to.push(Place::Scene(scene));
                    placed(placement, |parent| Place::Placement(scene, parent), &mut to);
                }
            }
            Place::Within(group, id) => {
                if let Some((_, placement)) = self.within.get(&id).filter(|_| self.has(from)) {
                    to.push(Place::Entity(group));
                    placed(placement, |parent| Place::Within(group, parent), &mut to);
                }
            }
            Place::WithinMotion(group, id) if self.has(from) => to.push(Place::Within(group, id)),
            Place::Code(entity, _) if self.has(from) => to.push(Place::Entity(entity)),
            Place::Entity(id) => {
                let worn = self.entities.get(&id).map(|entity| &entity.wearing);
                to.extend(
                    worn.into_iter()
                        .flatten()
                        .map(|one| Place::Entity(one.entity)),
                );
            }
            Place::Motion(scene, id) if self.has(from) => to.push(Place::Placement(scene, id)),
            Place::Shot(film, id) => {
                let Some((_, shot)) = self.shots.get(&id).filter(|_| self.has(from)) else {
                    return to;
                };
                to.push(Place::Film(film));
                if let Some(scene) = shot.scene {
                    to.push(Place::Scene(scene));
                }
                if let Some(id) = shot.camera {
                    let stands_in = self.placements.get(&id).map(|(scene, _)| *scene);
                    let scene = shot.scene.or(stands_in).unwrap_or_default();
                    to.push(Place::Placement(scene, id));
                }
                if let Some(origin) = &shot.origin {
                    let film = self.shots.get(&origin.shot).map(|(film, _)| *film);
                    to.push(Place::Shot(film.unwrap_or_default(), origin.shot));
                }
            }
            Place::Row(home, id) => {
                let Some((_, row)) = self.rows.get(&id).filter(|_| self.has(from)) else {
                    return to;
                };
                to.extend(home.place());
                match row {
                    Row::Event(event) => {
                        let Home::Scene(scene) = home else { return to };
                        to.push(Place::Placement(scene, event.of));
                    }
                    Row::Continuity(is) => {
                        let ends = [Some(&is.from), is.until.as_ref()].into_iter().flatten();
                        to.push(Place::Entity(is.entity));
                        to.extend(ends.map(|end| story(end.story_scene)));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        to
    }

    fn has(&self, at: Place) -> bool {
        match at {
            Place::Project => true,
            Place::Entity(id) => self.entities.contains_key(&id),
            Place::Location(id) => self.locations.contains_key(&id),
            Place::Scene(id) => self.scenes.contains_key(&id),
            Place::Placement(scene, id) => {
                self.placements.get(&id).is_some_and(|(is, _)| *is == scene)
            }
            Place::Motion(scene, id) => self.motions.contains_key(&(scene, id)),
            Place::Film(id) => self.films.contains_key(&id),
            Place::Shot(film, id) => self.shots.get(&id).is_some_and(|(is, _)| *is == film),
            Place::Row(home, id) => self.rows.get(&id).is_some_and(|(is, _)| *is == home),
            Place::Code(entity, id) => self.codes.contains_key(&(entity, id)),
            Place::Within(group, id) => self.within.get(&id).is_some_and(|(is, _)| *is == group),
            Place::WithinMotion(group, id) => self.within_motions.contains_key(&(group, id)),
        }
    }
}

/// What a placement needs besides that in which it stands.
fn placed(placement: &Placement, parent: impl Fn(PlacementId) -> Place, to: &mut Vec<Place>) {
    to.push(Place::Entity(placement.entity));
    to.extend(placement.was.map(Place::Entity));
    to.extend(placement.parent.as_ref().map(|is| parent(is.placement)));
}

fn story(id: StorySceneId) -> Place {
    Place::Row(Home::Project, RowId::StoryScene(id))
}
