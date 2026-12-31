//! Changes to a project, in pieces so small that each has an exact opposite. Only the one
//! record they are about is written, changed and read again. Nothing copies the whole project.

use std::collections::BTreeMap;

use crate::data::{Data, Swap};
use crate::entity_records::CodeText;
use crate::field::{Field, Inside, Notes, made};
use crate::files::{Project, kind_at};
use crate::id::{CodeId, DataId, EntityId, FilmId, LocationId, PlacementId, SceneId, ShotId};
use crate::json::{Is, Json, Problem, is_number};
use crate::old::moved;
use crate::records::{Entity, Film, Location, Motion, Placement, Scene, Shot};
use crate::scene_records::{Home, RowId};

/// Which record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[allow(missing_docs)]
pub enum Place {
    Project,
    Entity(EntityId),
    Location(LocationId),
    Scene(SceneId),
    Placement(SceneId, PlacementId),
    Motion(SceneId, PlacementId),
    Film(FilmId),
    Shot(FilmId, ShotId),
    /// What has a line or a file of its own in a scene, in a film or beside them.
    Row(Home, RowId),
    /// The text of a program of an entity.
    Code(EntityId, CodeId),
    /// What stands in a group, and how it moves there.
    Within(EntityId, PlacementId),
    WithinMotion(EntityId, PlacementId),
    /// Something big, whose pieces are files of their own.
    Data(DataId),
}

/// One step on the way to a value inside a record.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[allow(missing_docs)]
pub enum Step {
    Field(&'static str),
    /// One that somebody chose, in [`crate::field::Names`].
    Name(Box<str>),
    At(usize),
}

impl Step {
    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Field(name) => name,
            Self::Name(name) => name,
            Self::At(_) => "",
        }
    }
}

/// The pieces every change is made of.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)]
pub enum Change {
    Create {
        at: Place,
        is: Json,
    },
    Delete {
        at: Place,
    },
    /// `None` takes the field out, which means its usual value. Groups on the way that are not
    /// there are made. Only for fields this version knows: in a group that is kept as it came,
    /// such as `content`, a field that was taken out comes back as the last one.
    Set {
        at: Place,
        path: Vec<Step>,
        to: Option<Json>,
    },
    Insert {
        at: Place,
        path: Vec<Step>,
        index: usize,
        is: Json,
    },
    Remove {
        at: Place,
        path: Vec<Step>,
        index: usize,
    },
    Move {
        at: Place,
        path: Vec<Step>,
        from: usize,
        to: usize,
    },
    /// Puts other pieces in the places of some of the pieces of data, one after another.
    Parts {
        at: Place,
        swaps: Vec<Swap>,
    },
}

/// What a change of pieces is about.
static PARTS: [Step; 1] = [Step::Field("parts")];

impl Change {
    /// Makes one that was written with these numbers of the formats what it is now. A format
    /// that is not there had the first one. Of all others than those that create something only
    /// the way to the value can be another one, see [`fits`].
    ///
    /// # Errors
    /// See [`crate::raise`].
    pub fn raise(&mut self, formats: &BTreeMap<String, u32>) -> Result<(), Problem> {
        let path = self.at().file();
        let kind = kind_at(&path);
        let from = formats.get(kind).copied().unwrap_or(1);
        let Self::Create { is, .. } = self else {
            if let Self::Set { path, .. } = self
                && let Some(Step::Field(first)) = path.first()
                && let Some([list, name, what]) = moved(kind, from, first)
            {
                let new = [
                    Step::Field(list),
                    Step::Name(name.into()),
                    Step::Field(what),
                ];
                path.splice(..1, new);
            }
            return Ok(());
        };
        crate::raise(kind, from, path.ends_with(".jsonl"), is)
    }

    /// The record it is about.
    #[must_use]
    pub fn at(&self) -> Place {
        match self {
            Self::Create { at, .. }
            | Self::Delete { at }
            | Self::Set { at, .. }
            | Self::Insert { at, .. }
            | Self::Remove { at, .. }
            | Self::Move { at, .. }
            | Self::Parts { at, .. } => *at,
        }
    }

    /// Whether it only changes values of one part of an entity, and not which parts there are
    /// or what they go along with.
    #[must_use]
    pub fn is_in_a_part(&self) -> bool {
        const PARENT: Step = Step::Field("parent");
        let path = self.path().unwrap_or_default();
        matches!(path, [Step::Field("parts"), Step::Name(_), what, ..] if *what != PARENT)
    }

    /// Whether both are about the same value, or one is about a part of the other. What puts
    /// into a list or takes out of it is about the whole list, because the others move. Pieces
    /// of data only move when there are more or fewer.
    #[must_use]
    pub fn meets(&self, other: &Self) -> bool {
        if let (Self::Parts { swaps: a, .. }, Self::Parts { swaps: b, .. }) = (self, other) {
            let mut both = a.iter().chain(b);
            let moves = both.any(|swap| swap.from.is_none() || swap.to.is_none());
            let own = kino_math::set::<i64>(a.iter().map(|swap| swap.index));
            let same = || b.iter().any(|swap| own.contains(&swap.index));
            return self.at() == other.at() && (moves || same());
        }
        let paths = self
            .path()
            .into_iter()
            .flatten()
            .zip(other.path().into_iter().flatten());
        self.at() == other.at() && paths.into_iter().all(|(a, b)| a == b)
    }

    /// `None` stands for the whole record.
    pub(crate) fn path(&self) -> Option<&[Step]> {
        match self {
            Self::Create { .. } | Self::Delete { .. } => None,
            Self::Set { path, .. }
            | Self::Insert { path, .. }
            | Self::Remove { path, .. }
            | Self::Move { path, .. } => Some(path),
            Self::Parts { .. } => Some(&PARTS),
        }
    }

    /// The bytes it holds besides itself.
    #[must_use]
    pub fn heap(&self) -> usize {
        if let Self::Parts { swaps, .. } = self {
            return size_of_val(&swaps[..]);
        }
        let json = match self {
            Self::Create { is, .. } | Self::Insert { is, .. } => Some(is),
            Self::Set { to, .. } => to.as_ref(),
            _ => None,
        };
        let path = self.path().map_or(0, |path| {
            let names = path.iter().map(|step| match step {
                Step::Name(name) => name.len(),
                _ => 0,
            });
            size_of_val(path) + names.sum::<usize>()
        });
        path + json.map_or(0, Json::heap)
    }
}

impl Project {
    /// Makes the change and gives back the one that undoes it.
    ///
    /// # Errors
    /// When it does not fit what is there. Then nothing has changed.
    pub fn apply(&mut self, change: Change) -> Result<Change, Problem> {
        let at = change.at();
        let back = match self.quickly(&change) {
            Some((back, _)) => back,
            None => self.slowly(change, None)?,
        };
        self.marks.add(Some(at));
        Ok(back)
    }

    /// The same, and says whether anything is different now.
    ///
    /// # Errors
    /// When it does not fit what is there. Then nothing has changed.
    pub fn change(&mut self, change: &Change) -> Result<(Change, bool), Problem> {
        let at = change.at();
        if let Some(done) = self.quickly(change) {
            self.marks.add(Some(at));
            return Ok(done);
        }
        if matches!(change, Change::Create { .. } | Change::Delete { .. }) {
            return Ok((self.apply(change.clone())?, true));
        }
        let before = self.record(&at);
        let back = self.slowly(change.clone(), before.as_ref())?;
        self.marks.add(Some(at));
        Ok((back, self.record(&at) != before))
    }

    /// Writes, changes and reads the whole record. It is `known` when somebody wrote it already.
    pub(crate) fn slowly(
        &mut self,
        change: Change,
        known: Option<&Json>,
    ) -> Result<Change, Problem> {
        match change {
            Change::Parts { at, swaps } => Ok(self.swap(at, &swaps)?.0),
            Change::Create { at, is } => {
                let taken = match at {
                    // These are found by their id alone, wherever they stand.
                    Place::Placement(_, id) | Place::Within(_, id) => {
                        self.placements.contains_key(&id) || self.within.contains_key(&id)
                    }
                    Place::Shot(_, id) => self.shots.contains_key(&id),
                    Place::Row(_, id) => self.rows.contains_key(&id),
                    _ => self.has(at),
                };
                if taken {
                    return Err(wrong(format!("{} is already used", at.what())));
                }
                self.is_free(&at)?;
                self.put(&at, is)?;
                self.came(&at);
                Ok(Change::Delete { at })
            }
            Change::Delete { at } => {
                let is = self.there(&at, &[], known)?;
                match at {
                    Place::Project => return Err(wrong("a project cannot delete itself")),
                    Place::Entity(id) => _ = self.entities.remove(&id),
                    Place::Location(id) => _ = self.locations.remove(&id),
                    Place::Scene(id) => _ = self.scenes.remove(&id),
                    Place::Placement(_, id) => _ = self.placements.remove(&id),
                    Place::Motion(scene, id) => _ = self.motions.remove(&(scene, id)),
                    Place::Film(id) => _ = self.films.remove(&id),
                    Place::Shot(_, id) => _ = self.shots.remove(&id),
                    Place::Row(_, id) => _ = self.rows.remove(&id),
                    Place::Code(entity, id) => _ = self.codes.remove(&(entity, id)),
                    Place::Within(_, id) => _ = self.within.remove(&id),
                    Place::WithinMotion(group, id) => {
                        _ = self.within_motions.remove(&(group, id));
                    }
                    Place::Data(id) => _ = self.data.remove(&id),
                }
                self.ends.forget(&at);
                Ok(Change::Create { at, is })
            }
            Change::Set { at, ref path, .. } => {
                whole(&at, path, true)?;
                let lists = path.iter().rposition(|step| matches!(step, Step::At(_)));
                let mut json = self.there(&at, &path[..lists.map_or(0, |at| at + 1)], known)?;
                let is_order = path[0] == Step::Field("order");
                let back = inside(&mut json, &path.clone(), change)?;
                self.put(&at, json)?;
                if is_order {
                    self.ends.forget(&at);
                }
                Ok(back)
            }
            Change::Insert { at, ref path, .. }
            | Change::Remove { at, ref path, .. }
            | Change::Move { at, ref path, .. } => {
                whole(&at, path, false)?;
                let mut json = self.there(&at, path, known)?;
                let back = inside(&mut json, &path.clone(), change)?;
                self.put(&at, json)?;
                Ok(back)
            }
        }
    }

    /// Refuses a record that would be written over what could not be read.
    fn is_free(&self, at: &Place) -> Result<(), Problem> {
        if self.held.is_empty() {
            return Ok(());
        }
        let (file, id) = (at.file(), at.what());
        let mut all = self.held.iter();
        let held = all.find(|one| match one.whole {
            true => one.file == file,
            false => !one.twin && one.id.as_ref() == Some(&id),
        });
        held.map_or(Ok(()), |one| {
            if one.bytes.is_empty() {
                return Err(wrong(format!(
                    "{file} is empty, and writing to it could hide what is lost: put an older \
                     copy in its place, or delete it, and open the project again"
                )));
            }
            let what = if one.whole {
                "it"
            } else {
                "a line with this id"
            };
            Err(wrong(format!(
                "{id} belongs into {}, but {what} cannot be read and would be lost: repair that \
                 file and open the project again",
                one.file
            )))
        })
    }

    /// The record as it stands in its file.
    #[must_use]
    pub fn record(&self, at: &Place) -> Option<Json> {
        Some(match at {
            Place::Project => self.settings.write(),
            Place::Entity(id) => self.entities.get(id)?.write(),
            Place::Location(id) => self.locations.get(id)?.write(),
            Place::Scene(id) => self.scenes.get(id)?.write(),
            Place::Placement(scene, id) => {
                let (stands_in, placement) = self.placements.get(id)?;
                (stands_in == scene).then(|| placement.write())?
            }
            Place::Motion(scene, id) => self.motions.get(&(*scene, *id))?.write(),
            Place::Film(id) => self.films.get(id)?.write(),
            Place::Shot(film, id) => {
                let (belongs_to, shot) = self.shots.get(id)?;
                (belongs_to == film).then(|| shot.write())?
            }
            Place::Row(home, id) => {
                let (stands_in, row) = self.rows.get(id)?;
                (stands_in == home).then(|| row.field().write())?
            }
            Place::Code(entity, id) => {
                let text = Some(self.codes.get(&(*entity, *id))?.clone());
                let (text, unknown) = (text, Default::default());
                CodeText { text, unknown }.write()
            }
            Place::Within(group, id) => {
                let (stands_in, placement) = self.within.get(id)?;
                (stands_in == group).then(|| placement.write())?
            }
            Place::WithinMotion(group, id) => self.within_motions.get(&(*group, *id))?.write(),
            Place::Data(id) => self.data.get(id)?.write(),
        })
    }

    /// What is usual and stands on the way to a list is written out, so that it can be changed.
    fn there(&self, at: &Place, path: &[Step], known: Option<&Json>) -> Result<Json, Problem> {
        let none = || wrong(format!("there is no {}", at.what()));
        let is = known.cloned().or_else(|| self.record(at));
        let mut json = is.ok_or_else(none)?;
        if !path.is_empty()
            && let Some(mut record) = self.copy(*at)
        {
            spell(&mut *record, &mut json, path);
        }
        Ok(json)
    }

    fn put(&mut self, at: &Place, json: Json) -> Result<(), Problem> {
        written(&json)?;
        let notes = &mut Notes::new();
        let same = |same| {
            let why = || wrong("another id is in the record than on its place");
            if same { Ok(()) } else { Err(why()) }
        };
        match *at {
            Place::Project => self.settings = made(json, notes)?,
            Place::Entity(id) => {
                let mut entity: Entity = made(json, notes)?;
                entity.read_bodies(notes)?;
                same(entity.id == id)?;
                self.entities.insert(id, entity);
            }
            Place::Location(id) => {
                let location: Location = made(json, notes)?;
                same(location.id == id)?;
                self.locations.insert(id, location);
            }
            Place::Scene(id) => {
                let scene: Scene = made(json, notes)?;
                same(scene.id == id)?;
                self.scenes.insert(id, scene);
            }
            Place::Placement(scene, id) => {
                let placement: Placement = made(json, notes)?;
                same(placement.id == id)?;
                self.placements.insert(id, (scene, placement));
            }
            Place::Motion(scene, id) => {
                let motion: Motion = made(json, notes)?;
                same(motion.placement == id)?;
                self.motions.insert((scene, id), motion);
            }
            Place::Film(id) => {
                let film: Film = made(json, notes)?;
                same(film.id == id)?;
                self.films.insert(id, film);
            }
            Place::Shot(film, id) => {
                let shot: Shot = made(json, notes)?;
                same(shot.id == id)?;
                self.shots.insert(id, (film, shot));
            }
            Place::Row(home, id) => {
                let row = id.read(json, notes)?;
                same(row.id() == id)?;
                self.rows.insert(id, (home, row));
            }
            Place::Code(entity, id) => {
                if self.others.contains_key(&at.file()) {
                    let why = "the text of this code cannot be read, so it would be lost: save it \
                               as UTF-8 and open the project again";
                    return Err(wrong(why));
                }
                let CodeText { text, .. } = made(json, notes)?;
                self.codes
                    .insert((entity, id), text.ok_or_else(does_not_fit)?);
            }
            Place::Within(group, id) => {
                let placement: Placement = made(json, notes)?;
                same(placement.id == id)?;
                self.within.insert(id, (group, placement));
            }
            Place::WithinMotion(group, id) => {
                let motion: Motion = made(json, notes)?;
                same(motion.placement == id)?;
                self.within_motions.insert((group, id), motion);
            }
            Place::Data(id) => {
                let data: Data = made(json, notes)?;
                same(data.id == id)?;
                self.data.insert(id, data);
            }
        }
        Ok(())
    }
}

impl Place {
    /// The id of the record. A motion has the one of what it moves.
    #[must_use]
    pub fn id(&self) -> String {
        match self {
            Self::Motion(_, id) | Self::WithinMotion(_, id) => id.to_string(),
            _ => self.what(),
        }
    }

    pub(crate) fn what(&self) -> String {
        match self {
            Self::Project => "project".into(),
            Self::Entity(id) => id.to_string(),
            Self::Location(id) => id.to_string(),
            Self::Scene(id) => id.to_string(),
            Self::Placement(_, id) | Self::Within(_, id) => id.to_string(),
            Self::Motion(_, id) | Self::WithinMotion(_, id) => format!("motion of {id}"),
            Self::Film(id) => id.to_string(),
            Self::Shot(_, id) => id.to_string(),
            Self::Row(_, id) => id.to_string(),
            Self::Code(_, id) => id.to_string(),
            Self::Data(id) => id.to_string(),
        }
    }
}

/// What can only be set as a whole, or not at all: a set has no order to insert at, and one
/// value put back into a body would not bring back how the rest of it was written.
pub(crate) fn whole(at: &Place, path: &[Step], set: bool) -> Result<(), Problem> {
    let alone = set && path.len() == 1;
    match (at, path.first()) {
        (_, None) => Err(does_not_fit()),
        (Place::Entity(_), Some(Step::Field("parts"))) => match path {
            [_, _, Step::Field("kind"), ..] => Err(wrong("cannot change").named("kind")),
            [_, _, Step::Field(name @ "body"), rest @ ..] if !(set && rest.is_empty()) => {
                Err(wrong("can only be set as a whole").named(name))
            }
            _ => Ok(()),
        },
        (Place::Film(_), Some(Step::Field(name @ "retiredNumbers")))
        | (_, Some(Step::Field(name @ "has")))
            if !alone =>
        {
            Err(wrong("can only be set as a whole").named(name))
        }
        _ => Ok(()),
    }
}

/// Puts every value that is there but usual into `json`, as far as `path` goes. An `Option` that
/// is `None` is not there, and stays that way.
pub(crate) fn spell(field: &mut dyn Field, json: &mut Json, path: &[Step]) {
    let Some((step, rest)) = path.split_first() else {
        return;
    };
    if !field.is_there() {
        return;
    }
    match (step, field.inside(), &mut json.is) {
        (Step::Field(name), Inside::Record(it) | Inside::Changing(it), Is::Object(all)) => {
            let mut fields = it.fields_mut().0.into_iter();
            let Some((.., field)) = fields.find(|(is, ..)| is == name) else {
                return;
            };
            if all.iter().all(|(is, _)| is != name) {
                let usual = field.write();
                all.extend((usual.is != Is::Nothing).then(|| ((*name).into(), usual)));
            }
            if let Some((_, json)) = all.iter_mut().find(|(is, _)| is == name) {
                spell(field, json, rest);
            }
        }
        (Step::Name(name), Inside::Named(it), Is::Object(all)) => {
            if let Some((_, json)) = all.iter_mut().find(|(is, _)| **is == **name) {
                spell(it.one(name), json, rest);
            }
        }
        (Step::At(at), Inside::List(fields), Is::List(all)) => {
            if let Some((field, json)) = fields.one_mut(*at).zip(all.get_mut(*at)) {
                spell(field, json, rest);
            }
        }
        _ => {}
    }
}

/// Makes a change inside `json`, to what is at the end of `path`. Gives the one that undoes it,
/// with its path from there on.
pub(crate) fn inside(json: &mut Json, path: &[Step], change: Change) -> Result<Change, Problem> {
    Ok(match change {
        Change::Create { .. } | Change::Delete { .. } | Change::Parts { .. } => {
            return Err(does_not_fit());
        }
        Change::Set { at, to, .. } => {
            let (mut path, to) = set(json, path, to)?;
            // Many of these are kept for a long time.
            path.shrink_to_fit();
            Change::Set { at, path, to }
        }
        Change::Insert { at, index, is, .. } => {
            let all = list(json, path)?;
            if index > all.len() {
                return Err(nothing_at(index));
            }
            all.insert(index, is);
            let path = path.into();
            Change::Remove { at, path, index }
        }
        Change::Remove { at, index, .. } => {
            let is = take(list(json, path)?, index)?;
            let path = path.into();
            Change::Insert {
                at,
                path,
                index,
                is,
            }
        }
        Change::Move { at, from, to, .. } => {
            let all = list(json, path)?;
            if to >= all.len() {
                return Err(nothing_at(to));
            }
            let one = take(all, from)?;
            all.insert(to, one);
            let (path, from, to) = (path.into(), to, from);
            Change::Move { at, path, from, to }
        }
    })
}

/// Sets what is at the end of `path` inside `json`. Gives the path and the value that bring
/// back what was there.
fn set(
    json: &mut Json,
    path: &[Step],
    to: Option<Json>,
) -> Result<(Vec<Step>, Option<Json>), Problem> {
    let Some((step, rest)) = path.split_first() else {
        let to = to.ok_or_else(does_not_fit)?;
        return Ok((Vec::new(), Some(std::mem::replace(json, to))));
    };
    let (mut back, old) = match (step, &mut json.is) {
        (Step::At(index), Is::List(all)) => {
            let one = all.get_mut(*index).ok_or_else(|| nothing_at(*index))?;
            set(one, rest, to)?
        }
        (Step::Field(_) | Step::Name(_), Is::Object(all)) => {
            match all.iter().position(|(is, _)| is == step.name()) {
                Some(at) if rest.is_empty() && to.is_none() => (Vec::new(), Some(all.remove(at).1)),
                Some(at) => set(&mut all[at].1, rest, to)?,
                None if to.is_none() => return Ok((path.into(), None)),
                None => {
                    let mut new = Is::Object(Vec::new()).into();
                    set(&mut new, rest, to)?;
                    all.push((step.name().into(), new));
                    // Taking out only the innermost would leave an empty group behind.
                    (Vec::new(), None)
                }
            }
        }
        _ => return Err(does_not_fit()),
    };
    back.insert(0, step.clone());
    Ok((back, old))
}

/// The list at the end of `path`. One that is not in the file is empty.
fn list<'a>(json: &'a mut Json, path: &[Step]) -> Result<&'a mut Vec<Json>, Problem> {
    let mut inside = json;
    for (i, step) in path.iter().enumerate() {
        inside = match (step, &mut inside.is) {
            (Step::At(index), Is::List(all)) => {
                all.get_mut(*index).ok_or_else(|| nothing_at(*index))?
            }
            (Step::Field(_) | Step::Name(_), Is::Object(all)) => {
                let name = step.name();
                let at = match all.iter().position(|(is, _)| is == name) {
                    None if i + 1 == path.len() => {
                        all.push((name.into(), Is::List(Vec::new()).into()));
                        all.len() - 1
                    }
                    at => at.ok_or_else(|| wrong("is missing").named(name))?,
                };
                &mut all[at].1
            }
            _ => return Err(does_not_fit()),
        };
    }
    match &mut inside.is {
        Is::List(all) => Ok(all),
        _ => Err(does_not_fit()),
    }
}

fn take(all: &mut Vec<Json>, index: usize) -> Result<Json, Problem> {
    let there = index < all.len();
    there
        .then(|| all.remove(index))
        .ok_or_else(|| nothing_at(index))
}

/// Refuses numbers that a file cannot hold.
pub(crate) fn written(json: &Json) -> Result<(), Problem> {
    match &json.is {
        Is::Number(text) if !is_number(text) => Err(wrong(format!("{text} is not a number"))),
        Is::List(all) => all.iter().try_for_each(written),
        Is::Object(all) => all.iter().try_for_each(|(_, one)| written(one)),
        _ => Ok(()),
    }
}

pub(crate) fn wrong(why: impl Into<String>) -> Problem {
    Problem::new(0, why)
}

pub(crate) fn nothing_at(index: usize) -> Problem {
    wrong(format!("nothing is at {index}"))
}

pub(crate) fn does_not_fit() -> Problem {
    wrong("this change does not fit what is there")
}
