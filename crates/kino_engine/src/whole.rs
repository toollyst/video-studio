//! Whether the files of a project are what they were. Who reads them, and when, is not known here:
//! that one asks which there are, and says what is in them.

use std::collections::BTreeMap;

use kino_assets::paths_of;
use kino_document::{
    Broken, Data, Hash, Is, Json, Piece, Place, Project, Row, RowId, Rule, Sound, Step, wrong_asset,
};
use kino_store::{NoPart, Why};

use crate::engine::pictures::{On, on};
use crate::outline::text;
use crate::sounds::{sound_paths, sound_place};

/// Something of the project that has a file.
enum Of<'p> {
    Sound(Place, &'p Sound),
    Picture(On<'p>),
    /// Which piece of it, from 1 on.
    Piece(&'p Data, usize, &'p Piece),
}

/// What was found for something that has a file.
#[derive(Clone, Debug)]
enum Found {
    Nothing,
    /// This is at the path, and it is not what it was.
    Other(String, Broken),
    /// Why what is at the path cannot be read.
    Unread(String, String),
}

/// What is wrong with files, by what the project calls them.
#[derive(Default)]
pub struct Looked(BTreeMap<String, Found>);

/// Once for every file: what has it, and every place where it can be. Sounds come first, because
/// nobody sees that one of them is gone.
fn all(project: &Project) -> Vec<(String, Vec<String>, Of<'_>)> {
    let mut all = Vec::new();
    for (home, row) in project.rows.values() {
        let Row::Sound(sound) = row else { continue };
        if let Some(asset) = sound.asset.as_ref().filter(|is| Hash::parse(is).is_some()) {
            let at = Place::Row(*home, RowId::Sound(sound.id));
            let paths = sound_paths(asset).to_vec();
            all.push((asset.clone(), paths, Of::Sound(at, sound)));
        }
    }
    for on in on(project) {
        let asset = on.file.asset.clone();
        if Hash::parse(&asset).is_some() {
            all.push((asset.clone(), paths_of(&asset).to_vec(), Of::Picture(on)));
        }
    }
    for data in project.data.values() {
        for (piece, at) in data.parts.iter().zip(1..) {
            let (asset, paths) = (piece.hash.to_string(), vec![piece.hash.path()]);
            all.push((asset, paths, Of::Piece(data, at, piece)));
        }
    }
    let mut told = std::collections::BTreeSet::new();
    all.retain(|(asset, ..)| told.insert(asset.clone()));
    all
}

/// The picture is not there.
pub(crate) fn lost_picture(on: &On<'_>) -> Broken {
    let place = paths_of(&on.file.asset)[0].replace(".png", ".*");
    let say = format!(
        "the picture \"{}\" is not there: {place} is missing",
        on.called()
    );
    let whose = on.whose();
    let fix = format!("put the file back, or take the picture out of the {whose}");
    let is = Broken::new(Rule::There, Place::Project, Vec::new(), say, &fix);
    on.broken(is)
}

fn called(sound: &Sound) -> &str {
    match &sound.name[..] {
        "" => "a sound",
        name => name,
    }
}

/// The file of the sound is not there.
pub(crate) fn lost_sound(at: Place, sound: &Sound) -> Broken {
    let place = sound_place(sound.asset.as_deref().unwrap_or_default());
    let say = format!(
        "the file of \"{}\" is not there: {place} is missing",
        called(sound)
    );
    let fix = "put it back, or delete the sound";
    Broken::new(Rule::There, at, vec![Step::Field("asset")], say, fix)
}

impl Of<'_> {
    fn broken(&self, found: &Found) -> Broken {
        let name = match self {
            Self::Sound(_, sound) => called(sound),
            Self::Picture(on) => on.called(),
            Self::Piece(data, ..) => &data.name,
        };
        let (say, fix) = match (found, self) {
            (Found::Nothing, Self::Sound(at, sound)) => return lost_sound(*at, sound),
            (Found::Nothing, Self::Picture(on)) => return lost_picture(on),
            (Found::Nothing | Found::Other(..), Self::Piece(_, at, piece)) => {
                let why = match found {
                    Found::Nothing => Why::Missing,
                    _ => Why::Changed,
                };
                let hash = piece.hash;
                let why = NoPart { hash, why };
                let say = format!("piece {at} of \"{name}\" cannot be read: {why}");
                (say, "put the file back from a copy of the project")
            }
            (Found::Other(_, is), _) => (format!("\"{name}\": {}", is.say), &is.fix[..]),
            (Found::Unread(path, why), _) => (
                format!("\"{name}\": {path} cannot be read: {why}"),
                "put the file back from a copy of the project",
            ),
        };
        let is = |at, path| Broken::new(Rule::Asset, at, path, say, fix);
        match self {
            Self::Sound(at, _) => is(*at, vec![Step::Field("asset")]),
            Self::Picture(on) => on.broken(is(Place::Project, Vec::new())),
            Self::Piece(data, ..) => is(Place::Data(data.id), Vec::new()),
        }
    }
}

impl Looked {
    /// Begins anew. Gives all files of the project: what each is called, and every place where it
    /// can be.
    ///
    /// ```json
    /// [["9f86…", "assets/9f/9f86….wav", "assets/9f/9f86….mp3"]]
    /// ```
    pub fn begin(&mut self, project: &Project) -> Json {
        self.0.clear();
        let one = |(asset, paths, _): (String, Vec<String>, Of<'_>)| {
            let row = [asset].into_iter().chain(paths);
            Json::from(Is::List(row.map(text).collect()))
        };
        Is::List(all(project).into_iter().map(one).collect()).into()
    }

    /// Somebody looked: at `path` is something with this SHA-256, or nobody can read it for this
    /// reason. Without a path there is nothing. Gives whether something else is known now.
    pub fn found(&mut self, asset: &str, path: Option<&str>, sum: Result<&str, &str>) -> bool {
        let found = match (path, sum) {
            (None, _) => Some(Found::Nothing),
            (Some(path), Ok(sum)) => {
                wrong_asset(path, sum).map(|is| Found::Other(path.to_string(), is))
            }
            (Some(path), Err(why)) => Some(Found::Unread(path.to_string(), why.to_string())),
        };
        match found {
            Some(found) => self.0.insert(asset.into(), found).is_none(),
            None => self.came(asset),
        }
    }

    /// Its file came, so nothing is known of it any more. Gives whether something was.
    pub fn came(&mut self, asset: &str) -> bool {
        self.0.remove(asset).is_some()
    }

    /// What is wrong, each with the file it is about. Those that are `told` already are not in it.
    pub fn wrong(&self, project: &Project, told: &[(String, Broken)]) -> Vec<(String, Broken)> {
        if self.0.is_empty() {
            return Vec::new();
        }
        let one = |(asset, _, of): (String, Vec<String>, Of<'_>)| {
            let found = self.0.get(&asset)?;
            let is = of.broken(found);
            let file = match found {
                Found::Nothing => is.at.file(),
                Found::Other(path, _) | Found::Unread(path, _) => path.clone(),
            };
            let is_new = !told.iter().any(|(path, _)| *path == file);
            (is_new || matches!(found, Found::Nothing)).then_some((file, is))
        };
        all(project).into_iter().filter_map(one).collect()
    }
}
