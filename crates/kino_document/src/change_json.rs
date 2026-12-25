//! Changes and places as JSON, for a journal. A change is a list:
//!
//! ```json
//! ["set", "sc_…/pl_…", ["at","p"], [1,0,2]]      without the last one the field is taken out
//! ["create", "sc_…/pl_…/motion", {}]             ["delete", "en_…"]
//! ["insert", "fi_…", ["list",0,"points"], 3, {}]
//! ["set", "en_…", ["parts",["p2"],"size"], [1,2,1]]      a name somebody chose is a list
//! ["remove", "fi_…", ["list"], 3]                ["move", "fi_…", ["list"], 3, 1]
//! ["parts", "da_…", [[3, ["9f86…",181204,262140], ["03ac…",181000,262140]], …]]
//!                                                what was there and what will be, or null
//! ```

use crate::change::{Change, Place, Step};
use crate::data::{self, Swap};
use crate::field::Plain;
use crate::id::{CodeId, DataId, EntityId, FilmId, LocationId, PlacementId, SceneId, ShotId};
use crate::json::{Is, Json};
use crate::scene_records::{self, Home, RowId};
use crate::{entity_records, film_records, records, value};

impl Place {
    /// As it stands in a journal.
    #[must_use]
    pub fn write(&self) -> String {
        match self {
            Self::Placement(scene, id) => format!("{scene}/{id}"),
            Self::Motion(scene, id) => format!("{scene}/{id}/motion"),
            Self::Shot(film, id) => format!("{film}/{id}"),
            Self::Row(Home::Scene(scene), id) => format!("{scene}/{id}"),
            Self::Row(Home::Film(film), id) => format!("{film}/{id}"),
            Self::Code(entity, id) => format!("{entity}/{id}"),
            Self::Within(group, id) => format!("{group}/{id}"),
            Self::WithinMotion(group, id) => format!("{group}/{id}/motion"),
            Self::Project => "project".into(),
            _ => self.id(),
        }
    }

    /// `None` when it is no place.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        Some(match text.split('/').collect::<Vec<_>>()[..] {
            ["project"] => Self::Project,
            [id] => EntityId::parse(id)
                .map(Self::Entity)
                .or_else(|| LocationId::parse(id).map(Self::Location))
                .or_else(|| SceneId::parse(id).map(Self::Scene))
                .or_else(|| FilmId::parse(id).map(Self::Film))
                .or_else(|| DataId::parse(id).map(Self::Data))
                .or_else(|| Self::row(Home::Project, id))?,
            [in_, id] if let Some(entity) = EntityId::parse(in_) => CodeId::parse(id)
                .map(|id| Self::Code(entity, id))
                .or_else(|| PlacementId::parse(id).map(|id| Self::Within(entity, id)))?,
            [group, id, "motion"] if let Some(group) = EntityId::parse(group) => {
                Self::WithinMotion(group, PlacementId::parse(id)?)
            }
            [in_, id] => match SceneId::parse(in_) {
                Some(scene) => PlacementId::parse(id)
                    .map(|id| Self::Placement(scene, id))
                    .or_else(|| Self::row(Home::Scene(scene), id))?,
                None => {
                    let film = FilmId::parse(in_)?;
                    ShotId::parse(id)
                        .map(|id| Self::Shot(film, id))
                        .or_else(|| Self::row(Home::Film(film), id))?
                }
            },
            [scene, id, "motion"] => Self::Motion(SceneId::parse(scene)?, PlacementId::parse(id)?),
            _ => return None,
        })
    }

    /// Only when a record of this kind can stand there.
    fn row(home: Home, id: &str) -> Option<Self> {
        let id = RowId::parse(id).filter(|id| id.kind().home == home.folder())?;
        Some(Self::Row(home, id))
    }

    /// The file the record stands in.
    #[must_use]
    pub fn file(&self) -> String {
        match self {
            Self::Project => "project.json".into(),
            Self::Entity(id) => format!("entities/{id}.json"),
            Self::Location(id) => format!("locations/{id}/location.json"),
            Self::Scene(id) => format!("scenes/{id}/scene.json"),
            Self::Placement(scene, _) => format!("scenes/{scene}/placements.jsonl"),
            Self::Motion(scene, id) => format!("scenes/{scene}/motion/{id}.json"),
            Self::Film(id) => format!("films/{id}/film.json"),
            Self::Shot(film, _) => format!("films/{film}/shots.jsonl"),
            Self::Row(home, id) => {
                let file = match id.kind() {
                    kind if kind.alone() => format!("{}{id}.json", kind.file),
                    kind => kind.file.into(),
                };
                match home {
                    Home::Project => file,
                    Home::Scene(scene) => format!("scenes/{scene}/{file}"),
                    Home::Film(film) => format!("films/{film}/{file}"),
                }
            }
            Self::Code(entity, id) => format!("entities/{entity}/{id}.wgsl"),
            Self::Within(group, _) => format!("entities/{group}/placements.jsonl"),
            Self::WithinMotion(group, id) => format!("entities/{group}/motion/{id}.json"),
            Self::Data(id) => format!("data/{id}.json"),
        }
    }
}

impl Change {
    /// As it stands in a journal.
    #[must_use]
    pub fn write(&self) -> Json {
        let steps = |path: &[Step]| {
            let step = |step: &Step| match step {
                Step::Field(name) => Is::Text((*name).into()),
                Step::Name(name) => Is::List(vec![Is::Text((&**name).into()).into()]),
                Step::At(index) => number(*index),
            };
            Is::List(path.iter().map(|one| step(one).into()).collect())
        };
        let (kind, rest) = match self {
            Self::Create { is, .. } => ("create", vec![is.clone()]),
            Self::Delete { .. } => ("delete", Vec::new()),
            Self::Set { path, to, .. } => {
                let path = Json::from(steps(path));
                (
                    "set",
                    [Some(path), to.clone()].into_iter().flatten().collect(),
                )
            }
            Self::Insert {
                path, index, is, ..
            } => (
                "insert",
                vec![steps(path).into(), number(*index).into(), is.clone()],
            ),
            Self::Remove { path, index, .. } => {
                ("remove", vec![steps(path).into(), number(*index).into()])
            }
            Self::Move { path, from, to, .. } => (
                "move",
                vec![steps(path).into(), number(*from).into(), number(*to).into()],
            ),
            Self::Parts { swaps, .. } => {
                let all = swaps.iter().map(Swap::write_short).collect();
                ("parts", vec![Is::List(all).into()])
            }
        };
        let begin = [Is::Text(kind.into()), Is::Text(self.at().write())];
        let begin = begin.into_iter().map(Json::from);
        Is::List(begin.chain(rest).collect()).into()
    }

    /// `None` when it is no change this version knows.
    #[must_use]
    pub fn read(json: Json) -> Option<Self> {
        let Is::List(all) = json.is else { return None };
        let mut all = all.into_iter();
        let kind = all.next()?;
        let at = Place::read(all.next()?.is.text()?)?;
        let change = match kind.is.text()? {
            "create" => Self::Create {
                at,
                is: all.next()?,
            },
            "delete" => Self::Delete { at },
            "set" => Self::Set {
                at,
                path: path(&all.next()?)?,
                to: all.next(),
            },
            "insert" => Self::Insert {
                at,
                path: path(&all.next()?)?,
                index: index(&all.next()?)?,
                is: all.next()?,
            },
            "remove" => Self::Remove {
                at,
                path: path(&all.next()?)?,
                index: index(&all.next()?)?,
            },
            "move" => Self::Move {
                at,
                path: path(&all.next()?)?,
                from: index(&all.next()?)?,
                to: index(&all.next()?)?,
            },
            "parts" => {
                let Is::List(swaps) = all.next()?.is else {
                    return None;
                };
                let swaps = swaps.into_iter().map(Swap::read_short);
                Self::Parts {
                    at,
                    swaps: swaps.collect::<Option<_>>()?,
                }
            }
            _ => return None,
        };
        all.next().is_none().then_some(change)
    }
}

fn number(index: usize) -> Is {
    Is::Number(index.to_string())
}

pub(crate) fn index(json: &Json) -> Option<usize> {
    usize::try_from(i64::of(&json.is)?).ok()
}

/// The name of a field as this version has it.
fn known(name: &str) -> Option<&'static str> {
    let all = [
        records::NAMES,
        value::NAMES,
        scene_records::NAMES,
        film_records::NAMES,
        entity_records::NAMES,
        data::NAMES,
    ];
    let mut all = all.into_iter().flatten();
    all.find(|is| **is == name).copied()
}

fn path(json: &Json) -> Option<Vec<Step>> {
    let step = |one: &Json| match &one.is {
        Is::Text(text) => known(text).map(Step::Field),
        Is::List(one) => match &one[..] {
            [name] => name.is.text().map(|name| Step::Name(name.into())),
            _ => None,
        },
        _ => index(one).map(Step::At),
    };
    json.is.list()?.iter().map(step).collect()
}
