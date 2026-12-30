//! The short way to a change: of the whole record only the one point or part it is about is
//! written, changed and read again.

use crate::change::{Change, Place, Step, inside, spell, whole, written};
use crate::entity_records::Part;
use crate::field::{Field, Inside, Notes};
use crate::files::Project;
use crate::id::EntityId;
use crate::json::Json;

/// A part of an entity that becomes this, when `way` leads to one. Its body cannot be read without
/// its kind, so it is made anew. The outer `None` is when it cannot be that.
#[allow(clippy::option_option)]
fn part_of(at: Place, way: &[Step], json: &Json) -> Option<Option<(EntityId, String, Part)>> {
    let (Place::Entity(id), [Step::Field("parts"), Step::Name(name)]) = (at, way) else {
        return Some(None);
    };
    let (mut part, notes) = (Part::default(), &mut Notes::new());
    part.anew(json.clone(), notes).ok()?;
    part.read_body(notes).ok()?;
    Some(Some((id, name.to_string(), part)))
}

impl Project {
    /// Makes a change that is inside one entry of a list, or inside something that somebody gave
    /// a name. Gives the one that undoes it, and whether anything is different now. `None` when
    /// it cannot be made this way. Then nothing has changed, and [`Project::slowly`] makes it or
    /// says what is wrong.
    pub(crate) fn quickly(&mut self, change: &Change) -> Option<(Change, bool)> {
        if let Change::Parts { at, swaps } = change {
            return self.swap(*at, swaps).ok();
        }
        let (at, path) = (change.at(), change.path()?);
        // What is usual is left out of a file only behind the last list. So up to the last entry
        // of one everything is there.
        let last = path
            .iter()
            .rposition(|step| !matches!(step, Step::Field(_)))?;
        let (way, rest) = path.split_at(last + 1);
        let is_set = matches!(change, Change::Set { .. });
        whole(&at, path, is_set).ok()?;

        let one = find(self.field(&at)?, way)?;
        let before = one.write();
        let mut json = before.clone();
        if !is_set {
            spell(one, &mut json, rest);
        }
        let mut back = inside(&mut json, rest, change.clone()).ok()?;
        written(&json).ok()?;
        let part = part_of(at, way, &json)?;
        if part.is_none() {
            one.anew(json, &mut Notes::new()).ok()?;
        }
        let now = part
            .as_ref()
            .map_or_else(|| one.write(), |(.., part)| part.write());
        if let Change::Set { path, .. }
        | Change::Insert { path, .. }
        | Change::Remove { path, .. }
        | Change::Move { path, .. } = &mut back
        {
            *path = [way, path].concat();
        }
        if let Some((id, name, part)) = part {
            self.entities.get_mut(&id)?.parts.insert(name, part);
        }
        Some((back, now != before))
    }

    /// The record itself, when all of it is one value that knows what is inside.
    fn field(&mut self, at: &Place) -> Option<&mut dyn Field> {
        Some(match at {
            Place::Project => &mut self.settings,
            Place::Entity(id) => self.entities.get_mut(id)?,
            Place::Location(id) => self.locations.get_mut(id)?,
            Place::Scene(id) => self.scenes.get_mut(id)?,
            Place::Placement(scene, id) => {
                let (stands_in, placement) = self.placements.get_mut(id)?;
                (stands_in == scene).then_some(placement)?
            }
            Place::Motion(scene, id) => self.motions.get_mut(&(*scene, *id))?,
            Place::Film(id) => self.films.get_mut(id)?,
            Place::Shot(film, id) => {
                let (belongs_to, shot) = self.shots.get_mut(id)?;
                (belongs_to == film).then_some(shot)?
            }
            Place::Within(group, id) => {
                let (stands_in, placement) = self.within.get_mut(id)?;
                (stands_in == group).then_some(placement)?
            }
            Place::WithinMotion(group, id) => self.within_motions.get_mut(&(*group, *id))?,
            Place::Data(id) => self.data.get_mut(id)?,
            Place::Row(..) | Place::Code(..) => return None,
        })
    }
}

/// What is at the end of `path`, if all of it is there.
fn find<'a>(mut field: &'a mut dyn Field, path: &[Step]) -> Option<&'a mut dyn Field> {
    for step in path {
        // Looking into what is not there would make it.
        if !field.is_there() {
            return None;
        }
        field = match (field.inside(), step) {
            (Inside::Record(it) | Inside::Changing(it), Step::Field(name)) => {
                let mut fields = it.fields_mut().0.into_iter();
                fields.find(|(is, ..)| is == name)?.3
            }
            (Inside::Named(all), Step::Name(name)) => all.found(name)?,
            (Inside::List(all), Step::At(at)) => all.one_mut(*at)?,
            _ => return None,
        };
    }
    Some(field)
}
