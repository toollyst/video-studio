//! What is different in one shot alone.
//!
//! Such a shot gets a copy of its scene, with its own layers on top of what moves something. So
//! nothing that is calculated of it can ever get into another shot.

use crate::change::Place;
use crate::files::Project;
use crate::id::{EntityId, PlacementId, SceneId};
use crate::json::{Is, Json};
use crate::records::{Layer, Shot, Take};
use crate::scene_records::Override;

const LAYER: &str = "layer";
const SHOT: &str = "shot";

impl Override {
    /// Whether it lays something on top of what moves something.
    #[must_use]
    pub fn is_layer(&self) -> bool {
        self.how == LAYER
    }

    /// The layer.
    ///
    /// # Errors
    /// When it cannot be read. The text says why.
    pub fn layer(&self) -> Result<Layer, String> {
        let json = self.value.as_ref().ok_or("it says nothing")?;
        let from = json.get("from").and_then(|from| from.is.text());
        if let Some(from) = from.filter(|from| *from != SHOT) {
            return Err(format!("it comes from \"{from}\""));
        }
        let mut layer: Layer = json.clone().to().map_err(|why| why.to_string())?;
        layer.from = SHOT.into();
        Ok(layer)
    }
}

impl Layer {
    /// Whether it lies on top of all others in one shot alone.
    #[must_use]
    pub fn is_of_shot(&self) -> bool {
        self.from == SHOT
    }
}

impl Shot {
    /// What moves otherwise in this shot alone.
    pub fn layers_of_its_own(&self) -> impl Iterator<Item = &Override> {
        self.changes.iter().filter(|one| one.is_layer())
    }

    /// The paths to what is different here and does nothing yet.
    pub(crate) fn idle_changes(&self) -> Vec<Vec<Json>> {
        let all = self.changes.iter().enumerate();
        let idle = all.filter(|(_, one)| !one.is_layer());
        let path = |at: usize| {
            let at = Is::Number(at.to_string());
            vec![Is::Text("changes".into()).into(), at.into()]
        };
        idle.map(|(at, _)| path(at)).collect()
    }
}

impl Project {
    /// A copy with nothing but what this scene is made of, for one shot. Only there layers count
    /// that are of a shot. Nothing else is calculated from the rest.
    #[must_use]
    pub fn for_shot(&self, scene: SceneId) -> Self {
        let mut own = Self {
            settings: self.settings.clone(),
            entities: self.entities.clone(),
            broken: self.broken.clone(),
            is_for_shot: true,
            is_unfolded: self.is_unfolded,
            usual: self.usual.clone(),
            ..Self::default()
        };
        if let Some(is) = self.scenes.get(&scene) {
            own.scenes.insert(scene, is.clone());
        }
        for id in self.placements.keys() {
            own.take_from(self, scene, *id);
        }
        own
    }

    /// Whether it is one of those.
    #[must_use]
    pub fn is_for_shot(&self) -> bool {
        self.is_for_shot
    }

    /// Makes something, and how it moves, what it is in the other project, also when it is not
    /// there or not in this scene.
    pub fn take_from(&mut self, other: &Self, scene: SceneId, id: PlacementId) {
        let is = other.placements.get(&id).filter(|(at, _)| *at == scene);
        match is {
            Some(is) => self.placements.insert(id, is.clone()),
            None => _ = self.placements.remove(&id),
        }
        match other.motions.get(&(scene, id)).filter(|_| is.is_some()) {
            Some(is) => self.motions.insert((scene, id), is.clone()),
            None => _ = self.motions.remove(&(scene, id)),
        }
        self.marks.add(Some(Place::Placement(scene, id)));
        self.marks.add(Some(Place::Motion(scene, id)));
    }

    /// The same with an entity. Whether it is still there.
    pub fn take_entity(&mut self, other: &Self, id: EntityId) -> bool {
        let is = other.entities.get(&id);
        if let Some(is) = is {
            self.entities.insert(id, is.clone());
            self.marks.add(Some(Place::Entity(id)));
        }
        is.is_some()
    }

    /// Puts one more layer on top of all that move something.
    ///
    /// # Errors
    /// When there is nothing that it could move, or something is wrong in it. The text says what.
    pub fn lay_on_top(
        &mut self,
        scene: SceneId,
        id: PlacementId,
        layer: Layer,
    ) -> Result<(), String> {
        let there = self.placements.get(&id).filter(|(at, _)| *at == scene);
        there.ok_or("it is not in this scene")?;
        let was = self.motions.get(&(scene, id)).cloned();
        let mut motion = was.clone().unwrap_or_default();
        if motion.takes.is_empty() {
            motion.placement = id;
            motion.takes.push(Take::default());
        }
        let take = motion.hand_layer().0.unwrap_or_default();
        let layers = &mut motion.takes[take].layers;
        let n = layers.len();
        layers.push(layer);
        self.motions.insert((scene, id), motion);
        let Some(why) = self.wrong_in_layer(Place::Motion(scene, id), take, n) else {
            return Ok(());
        };
        match was {
            Some(was) => self.motions.insert((scene, id), was),
            None => _ = self.motions.remove(&(scene, id)),
        }
        Err(why)
    }
}
