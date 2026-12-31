//! Every value of a record by its name, and what is written in a project and does nothing yet.
//! Both come from `record!` alone.

use crate::change::{Change, Place, Step, does_not_fit, nothing_at, wrong};
use crate::change_json::index;
use crate::entity_records::CodeText;
use crate::field::{Field, Inside, Said};
use crate::files::Project;
use crate::json::{Is, Json, Problem};
use crate::keyable::counts;
use crate::records::Entity;
use crate::scene_records::RowId;

/// One field of a group or one entry of a list.
#[derive(Clone, Debug, PartialEq)]
pub struct Inner {
    /// Its name, or its number.
    pub name: String,
    /// What is written. `None` when it is the usual value.
    pub is: Option<Json>,
    /// Whether nothing happens because of it yet.
    pub asleep: bool,
}

/// Where a language is missing, see [`Project::words`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Missing {
    /// How many texts there are that are not empty in every language.
    pub all: usize,
    /// Those that are there in another language only.
    pub missing: Vec<(Place, Vec<Json>)>,
    /// How many do not say in which language they are.
    pub single: usize,
}

/// How far a path goes through what is known by name.
struct Way<'a> {
    steps: Vec<Step>,
    /// What is written there.
    json: Json,
    inside: Inside<'a>,
    asleep: bool,
}

/// Ends early in front of names that anybody can choose.
fn follow<'a>(at: Place, record: &'a mut dyn Field, path: &[Json]) -> Result<Way<'a>, Problem> {
    let (mut steps, mut asleep) = (Vec::new(), false);
    // Only written where it ends, because a record can be long.
    let mut json = Json::default();
    if path.is_empty() {
        json = record.write();
    }
    let (mut inside, mut keyed) = (record.inside(), None);
    for (n, name) in path.iter().enumerate() {
        let (step, field) = match (inside, &name.is) {
            (Inside::Record(record), Is::Text(name)) => {
                let (step, sleeps, field) = named(record.fields_mut().0, name)?;
                asleep |= sleeps;
                (step, field)
            }
            (Inside::Changing(record), Is::Text(name)) => {
                asleep |= !counts(at, &path[..n], keyed, record);
                let (step, _, field) = named(record.fields_mut().0, name)?;
                (step, field)
            }
            (Inside::Named(all), Is::Text(name)) => {
                (Step::Name(name.as_str().into()), all.one(name))
            }
            (Inside::List(all), Is::Number(_)) => {
                let nth = index(name).ok_or_else(does_not_fit)?;
                let one = all.one_mut(nth).ok_or_else(|| nothing_at(nth))?;
                (Step::At(nth), one)
            }
            (Inside::Free, _) => {
                inside = Inside::Free;
                break;
            }
            (Inside::Plain, _) => return Err(wrong("can only be set as a whole")),
            _ => return Err(does_not_fit()),
        };
        steps.push(step);
        if n + 1 == path.len() || matches!(field.inside(), Inside::Free) {
            json = field.write();
        }
        keyed = field.keyed();
        inside = field.inside();
    }
    Ok(Way {
        steps,
        json,
        inside,
        asleep,
    })
}

type Found<'a> = (Step, bool, &'a mut dyn Field);

fn named<'a>(fields: crate::field::FieldsMut<'a>, name: &str) -> Result<Found<'a>, Problem> {
    let mut fields = fields.into_iter();
    let found = fields.find(|(is, ..)| *is == name);
    let (is, _, asleep, field) = found.ok_or_else(|| wrong("is not known here").named(name))?;
    Ok((Step::Field(is), asleep, field))
}

/// What a group or a list has there.
fn part<'a>(json: &'a mut Json, step: &Json) -> Option<&'a mut Json> {
    match (&mut json.is, &step.is) {
        (Is::Object(all), Is::Text(name)) => {
            let found = all.iter_mut().find(|(is, _)| is == name);
            found.map(|(_, one)| one)
        }
        (Is::List(all), _) => all.get_mut(index(step)?),
        _ => None,
    }
}

/// Puts a value into what is kept as it came, or takes it out.
fn put(json: &mut Json, path: &[Json], to: Option<Json>) -> Result<(), Problem> {
    let Some((step, rest)) = path.split_first() else {
        *json = to.ok_or_else(does_not_fit)?;
        return Ok(());
    };
    if json.is == Is::Nothing {
        json.is = Is::Object(Vec::new());
    }
    if let (Is::Object(all), Is::Text(name)) = (&mut json.is, &step.is) {
        if rest.is_empty() && to.is_none() {
            all.retain(|(is, _)| is != name);
            return Ok(());
        }
        if all.iter().all(|(is, _)| is != name) {
            all.push((name.clone(), Json::default()));
        }
    }
    put(part(json, step).ok_or_else(does_not_fit)?, rest, to)
}

/// The whole paths of what is written and asleep.
fn sleeping(
    at: Place,
    field: &mut dyn Field,
    json: &Json,
    path: &mut Vec<Json>,
    all: &mut Vec<Vec<Json>>,
) {
    let keyed = field.keyed();
    match field.inside() {
        Inside::Changing(record) if counts(at, path, keyed, record) => {}
        Inside::Changing(_) => all.push(path.clone()),
        Inside::Record(record) => {
            for (name, _, asleep, field) in record.fields_mut().0 {
                let Some(json) = json.get(name) else { continue };
                path.push(Is::Text(name.into()).into());
                match asleep {
                    true => all.push(path.clone()),
                    false => sleeping(at, field, json, path, all),
                }
                path.pop();
            }
        }
        Inside::Named(all_named) => {
            for (name, field) in all_named.all() {
                let Some(json) = json.get(name) else { continue };
                path.push(Is::Text(name.into()).into());
                sleeping(at, field, json, path, all);
                path.pop();
            }
        }
        Inside::List(fields) => {
            let written = json.is.list().unwrap_or_default();
            fields.each(|nth, field| {
                let Some(json) = written.get(nth) else { return };
                path.push(Is::Number(nth.to_string()).into());
                sleeping(at, field, json, path, all);
                path.pop();
            });
        }
        _ => {}
    }
}

/// Goes to every text for people.
fn texts(field: &mut dyn Field, path: &mut Vec<Json>, found: &mut dyn FnMut(&[Json], Said)) {
    if let Some(said) = field.said() {
        return found(path, said);
    }
    let mut go = |step: Is, field: &mut dyn Field| {
        path.push(step.into());
        texts(field, path, found);
        path.pop();
    };
    match field.inside() {
        Inside::Record(record) => {
            for (name, _, _, field) in record.fields_mut().0 {
                go(Is::Text(name.into()), field);
            }
        }
        Inside::List(fields) => {
            fields.each(|at, field| go(Is::Number(at.to_string()), field));
        }
        _ => {}
    }
}

/// Everything that a record or what is inside it calls its own id. What this version does not
/// know may only point at something, so it is left out.
pub fn own_ids<T: Field + Clone>(of: &T) -> Vec<String> {
    fn find(field: &mut dyn Field, all: &mut Vec<String>) {
        match field.inside() {
            Inside::Record(record) => {
                for (name, _, _, field) in record.fields_mut().0 {
                    if name == "id" {
                        all.extend(field.write().is.text().map(String::from));
                    } else {
                        find(field, all);
                    }
                }
            }
            Inside::List(fields) => fields.each(|_, one| find(one, all)),
            Inside::Named(it) => it.all().into_iter().for_each(|(_, one)| find(one, all)),
            _ => {}
        }
    }
    let mut all = Vec::new();
    find(&mut of.clone(), &mut all);
    all
}

/// What is written in something and does nothing yet, or only a newer version knows: the name of
/// each, and what stands there.
pub fn idle(of: &mut dyn Field) -> Vec<(String, Json)> {
    fn find(field: &mut dyn Field, json: &Json, all: &mut Vec<(String, Json)>) {
        match field.inside() {
            Inside::Record(record) | Inside::Changing(record) => {
                let (fields, unknown) = record.fields_mut();
                all.extend(unknown.iter().map(|(name, is)| (name.clone(), is.clone())));
                for (name, _, asleep, field) in fields {
                    match json.get(name) {
                        Some(json) if asleep => all.push((name.into(), json.clone())),
                        Some(json) => find(field, json, all),
                        None => {}
                    }
                }
            }
            Inside::List(fields) => {
                let written = json.is.list().unwrap_or_default();
                fields.each(|nth, field| {
                    if let Some(json) = written.get(nth) {
                        find(field, json, all);
                    }
                });
            }
            _ => {}
        }
    }
    let mut all = Vec::new();
    let json = of.write();
    find(of, &json, &mut all);
    all
}

impl Place {
    /// Whether nothing happens because of anything in it yet.
    fn sleeps(&self) -> bool {
        match self {
            Self::Row(_, id) => !matches!(id, RowId::Sound(_) | RowId::Marker(_)),
            Self::Code(..) | Self::Within(..) | Self::WithinMotion(..) => true,
            _ => false,
        }
    }
}

impl Project {
    pub(crate) fn copy(&self, at: Place) -> Option<Box<dyn Field>> {
        Some(match at {
            Place::Project => Box::new(self.settings.clone()),
            Place::Entity(id) => Box::new(self.entities.get(&id)?.clone()),
            Place::Location(id) => Box::new(self.locations.get(&id)?.clone()),
            Place::Scene(id) => Box::new(self.scenes.get(&id)?.clone()),
            Place::Placement(_, id) => Box::new(self.placements.get(&id)?.1.clone()),
            Place::Motion(scene, id) => Box::new(self.motions.get(&(scene, id))?.clone()),
            Place::Film(id) => Box::new(self.films.get(&id)?.clone()),
            Place::Shot(_, id) => Box::new(self.shots.get(&id)?.1.clone()),
            Place::Row(_, id) => self.rows.get(&id)?.1.copy(),
            Place::Code(entity, id) => {
                let (text, unknown) = (self.codes.get(&(entity, id)).cloned(), Default::default());
                Box::new(CodeText { text, unknown })
            }
            Place::Within(_, id) => Box::new(self.within.get(&id)?.1.clone()),
            Place::WithinMotion(group, id) => {
                Box::new(self.within_motions.get(&(group, id))?.clone())
            }
            Place::Data(id) => Box::new(self.data.get(&id)?.clone()),
        })
    }

    /// Everything that can be at the end of `path`, also what is not written: the fields of a
    /// group or the entries of a list. A path is made of names and numbers.
    ///
    /// # Errors
    /// When there is no such record, or it has no such path.
    pub fn inside(&self, at: Place, path: &[Json]) -> Result<Vec<Inner>, Problem> {
        let mut record = self.copy(at).ok_or_else(does_not_fit)?;
        let way = follow(at, &mut *record, path)?;
        // The rest of it is in a field that does something.
        let more = match at {
            Place::Entity(id) => self.entities.get(&id).map_or(Vec::new(), Entity::asleep),
            _ => self.idle_lines(at),
        };
        let asleep = way.asleep || at.sleeps() || more.iter().any(|one| path.starts_with(one));
        let sleeps = |name: &str| {
            let mut all = more.iter().filter_map(|one| one.split_last());
            all.any(|(last, before)| before == path && last.is.text() == Some(name))
        };
        if let Inside::Record(record) | Inside::Changing(record) = way.inside {
            let (fields, unknown) = record.fields_mut();
            let known = fields.into_iter().map(|(name, _, own, field)| {
                let keyed = field.keyed();
                let changes = match field.inside() {
                    Inside::Changing(record) => {
                        let path = [path, &[Is::Text(name.into()).into()]].concat();
                        !counts(at, &path, keyed, record)
                    }
                    _ => false,
                };
                Inner {
                    name: name.into(),
                    is: way.json.get(name).cloned(),
                    asleep: asleep || sleeps(name) || own || changes,
                }
            });
            let unknown = unknown.iter().map(|(name, json)| Inner {
                name: name.clone(),
                is: Some(json.clone()),
                asleep: true,
            });
            return Ok(known.chain(unknown).collect());
        }
        if matches!(way.inside, Inside::Plain) {
            return Ok(Vec::new());
        }
        let mut json = way.json;
        let mut free = path[way.steps.len()..].iter();
        let found = free.try_fold(&mut json, |json, step| part(json, step));
        let all = match found.map(|json| std::mem::take(json).is) {
            Some(Is::Object(all)) => all,
            Some(Is::List(all)) => (0..).map(|n: usize| n.to_string()).zip(all).collect(),
            _ => Vec::new(),
        };
        let all = all.into_iter().map(|(name, is)| Inner {
            asleep: asleep || sleeps(&name),
            name,
            is: Some(is),
        });
        Ok(all.collect())
    }

    /// The change that puts `to` at the end of `path`, or takes out what is there.
    ///
    /// # Errors
    /// When there is no such record, or it has no such path.
    pub fn change_of(&self, at: Place, path: &[Json], to: Option<Json>) -> Result<Change, Problem> {
        let mut record = self.copy(at).ok_or_else(does_not_fit)?;
        let mut steps = follow(at, &mut *record, path)?.steps;
        // How the rest of a body was written cannot be brought back piece by piece.
        if let (Place::Entity(_), [_, _, Step::Field("body"), ..]) = (at, &steps[..]) {
            if let Some(Step::Field(name @ "id")) = steps.last() {
                return Err(Problem::new(0, "cannot change").named(name));
            }
            steps.truncate(3);
        }
        let (known, free) = path.split_at(steps.len());
        let to = if free.is_empty() {
            to
        } else {
            let mut whole = follow(at, &mut *record, known)?.json;
            put(&mut whole, free, to)?;
            Some(whole)
        };
        let path = steps;
        // The text of a program is a whole file.
        if let Place::Code(entity, id) = at {
            let there = self.codes.contains_key(&(entity, id));
            return Ok(match to {
                None => Change::Delete { at },
                Some(to) if !there => {
                    let is = Is::Object(vec![("text".into(), to)]).into();
                    Change::Create { at, is }
                }
                to => Change::Set { at, path, to },
            });
        }
        Ok(Change::Set { at, path, to })
    }

    /// All records but the project itself, in the order of the files.
    fn by_file(&self) -> Vec<Place> {
        let mut places = self.pointing();
        places.extend(self.locations.keys().map(|id| Place::Location(*id)));
        places.extend(self.data.keys().map(|id| Place::Data(*id)));
        let mut places: Vec<_> = places.into_iter().map(|at| (at.file(), at)).collect();
        kino_math::sort_by(&mut places, |a, b| a.cmp(b));
        places.into_iter().map(|(_, at)| at).collect()
    }

    /// Counts the texts for people, and says which of them are not there in this language, in
    /// the order of the files.
    #[must_use]
    pub fn words(&self, language: &str) -> Missing {
        let is_it = |one: &str| one.eq_ignore_ascii_case(language.trim());
        let mut are = Missing::default();
        for at in self.by_file() {
            let Some(mut record) = self.copy(at) else {
                continue;
            };
            texts(&mut *record, &mut Vec::new(), &mut |path, said| {
                are.all += 1;
                match said {
                    Said::One => are.single += 1,
                    Said::In(all) if all.iter().any(|one| is_it(one)) => {}
                    Said::In(_) => are.missing.push((at, path.into())),
                }
            });
        }
        are
    }

    /// What nothing comes of in lists where that does not go for all.
    fn idle_lines(&self, at: Place) -> Vec<Vec<Json>> {
        match at {
            Place::Shot(_, id) => {
                let shot = self.shots.get(&id);
                shot.map_or(Vec::new(), |(_, shot)| shot.idle_changes())
            }
            _ => self.idle_keys(at),
        }
    }

    /// Everything that is written and does nothing yet, in the order of the files: the record,
    /// and the path to it, which is empty when that is the whole record.
    #[must_use]
    pub fn sleeping(&self) -> Vec<(Place, Vec<Json>)> {
        let mut found = Vec::new();
        for at in self.by_file() {
            let mut all = Vec::new();
            match (at, self.copy(at)) {
                _ if at.sleeps() => all.push(Vec::new()),
                (_, Some(mut record)) => {
                    let json = record.write();
                    sleeping(at, &mut *record, &json, &mut Vec::new(), &mut all);
                }
                _ => {}
            }
            if let Place::Entity(id) = at {
                all.extend(self.entities.get(&id).map_or(Vec::new(), Entity::asleep));
            }
            let idle = self.idle_lines(at);
            all.retain(|path| !idle.iter().any(|one| path.starts_with(one)));
            all.extend(idle);
            found.extend(all.into_iter().map(|path| (at, path)));
        }
        found
    }
}
