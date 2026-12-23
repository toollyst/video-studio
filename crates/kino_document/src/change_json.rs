//! Changes and places as JSON, for a journal. A change is a list:
//!
//! ```json
//! ["set", "sc_…/pl_…", ["at","p"], [1,0,2]]      without the last one the field is taken out
//! ["create", "sc_…/pl_…/motion", {}]             ["delete", "en_…"]
//! ["insert", "fi_…", ["list",0,"points"], 3, {}]
//! ["remove", "fi_…", ["list"], 3]                ["move", "fi_…", ["list"], 3, 1]
//! ```

use crate::change::{Change, Place, Step};
use crate::field::Plain;
use crate::id::{EntityId, FilmId, LocationId, PlacementId, SceneId, ShotId};
use crate::json::{Is, Json};
use crate::{records, value};

impl Place {
    /// As it stands in a journal.
    #[must_use]
    pub fn write(&self) -> String {
        match self {
            Self::Placement(scene, id) => format!("{scene}/{id}"),
            Self::Motion(scene, id) => format!("{scene}/{id}/motion"),
            Self::Shot(film, id) => format!("{film}/{id}"),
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
                .or_else(|| FilmId::parse(id).map(Self::Film))?,
            [in_, id] => match SceneId::parse(in_) {
                Some(scene) => Self::Placement(scene, PlacementId::parse(id)?),
                None => Self::Shot(FilmId::parse(in_)?, ShotId::parse(id)?),
            },
            [scene, id, "motion"] => Self::Motion(SceneId::parse(scene)?, PlacementId::parse(id)?),
            _ => return None,
        })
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
            _ => return None,
        };
        all.next().is_none().then_some(change)
    }
}

fn number(index: usize) -> Is {
    Is::Number(index.to_string())
}

fn index(json: &Json) -> Option<usize> {
    usize::try_from(i64::of(&json.is)?).ok()
}

fn path(json: &Json) -> Option<Vec<Step>> {
    let names = records::NAMES.iter().chain(value::NAMES);
    let step = |one: &Json| match &one.is {
        Is::Text(text) => names
            .clone()
            .find(|name| *name == text)
            .map(|name| Step::Field(name)),
        _ => index(one).map(Step::At),
    };
    json.is.list()?.iter().map(step).collect()
}
