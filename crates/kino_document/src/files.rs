//! A project as a folder of texts, and back. Knows no disk: a folder is a table of paths.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::change::Place;
use crate::entity_records::too_long;
use crate::field::{Field, Notes, Unknown, made, object};
use crate::id::{CodeId, EntityId, FilmId, LocationId, PlacementId, SceneId, ShotId};
use crate::json::{self, Is, Json, Problem};
use crate::records::{Entity, Film, Location, Motion, Placement, Scene, Settings, Shot};
use crate::scene_records::{Home, Kind, Row, RowId};

/// The files of a project: the path inside its folder, with `/` between the parts, and the bytes.
pub type Files = BTreeMap<String, Vec<u8>>;

/// The version of every format this program writes, and the newest it can read.
const VERSION: u32 = 1;

/// A whole project.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(missing_docs)]
pub struct Project {
    pub settings: Settings,
    pub entities: BTreeMap<EntityId, Entity>,
    pub locations: BTreeMap<LocationId, Location>,
    pub scenes: BTreeMap<SceneId, Scene>,
    /// Each with the scene it stands in.
    pub placements: BTreeMap<PlacementId, (SceneId, Placement)>,
    pub motions: BTreeMap<(SceneId, PlacementId), Motion>,
    pub films: BTreeMap<FilmId, Film>,
    /// Each with the film it belongs to.
    pub shots: BTreeMap<ShotId, (FilmId, Shot)>,
    /// Each with whose it is.
    pub rows: BTreeMap<RowId, (Home, Row)>,
    /// The texts of the programs of entities, each as it is in its file.
    pub codes: BTreeMap<(EntityId, CodeId), String>,
    /// What stands in a group instead of a scene, each with that group.
    pub within: BTreeMap<PlacementId, (EntityId, Placement)>,
    pub within_motions: BTreeMap<(EntityId, PlacementId), Motion>,
    pub(crate) lines: BTreeMap<String, KeptLines>,
    /// The files this version does not know, and those that cannot be read.
    pub(crate) others: Files,
}

/// What this version does not know in a file with a record on every line.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct KeptLines {
    /// Further fields of the first line.
    pub first: Unknown,
    /// Records of other kinds, by id.
    pub records: BTreeMap<String, String>,
}

/// What is wrong in a file, or kept but not usable yet.
#[derive(Clone, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Remark {
    pub file: String,
    pub line: u32,
    pub say: String,
}

impl fmt::Display for Remark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}, line {}: {}", self.file, self.line, self.say)
    }
}

impl std::error::Error for Remark {}

impl Remark {
    pub(crate) fn and(mut self, more: usize) -> Self {
        if more > 0 {
            self.say += &format!(". There are {more} more like this");
        }
        self
    }
}

/// The first ones of every kind. The last of them comes with how many more there are, because
/// nobody reads thousands.
pub(crate) fn first<K: Ord, T>(
    all: impl Iterator<Item = (K, T)>,
) -> impl Iterator<Item = (T, usize)> {
    let mut first: Vec<(T, usize)> = Vec::new();
    let mut kinds: BTreeMap<K, (usize, usize)> = BTreeMap::new();
    for (kind, one) in all {
        let (count, last) = kinds.entry(kind).or_default();
        *count += 1;
        if *count > 10 {
            first[*last].1 += 1;
        } else {
            *last = first.len();
            first.push((one, 0));
        }
    }
    first.into_iter()
}

impl Project {
    /// Reads the files of a project, and says what in them cannot be used yet. What this version
    /// does not know is kept.
    ///
    /// # Errors
    /// When a file is damaged, or a newer version of its format wrote it.
    pub fn open(files: &Files) -> Result<(Self, Vec<Remark>), Remark> {
        let remark = |path: &str, problem: &Problem| {
            let (file, line, say) = (path.into(), problem.line, problem.to_string());
            Remark { file, line, say }
        };
        if !files.contains_key("project.json") {
            let why = "this file is missing, so the folder is not a project";
            return Err(remark("project.json", &Problem::new(1, why)));
        }
        let mut project = Self::default();
        let mut remarks = Vec::new();
        for (path, bytes) in files {
            let mut notes = Notes::new();
            let read = project.read(path, bytes, &mut notes);
            read.map_err(|problem| remark(path, &problem))?;
            kino_math::sort_by(&mut notes, |a, b| a.line.cmp(&b.line));
            remarks.extend(notes.iter().map(|note| remark(path, note)));
        }
        remarks.extend(project.codes_apart(files));
        let remarks = first(remarks.into_iter().map(|one| (one.say.clone(), one)));
        let remarks = remarks.map(|(one, more)| one.and(more));
        Ok((project, remarks.collect()))
    }

    /// The programs without a text, and the texts without a program.
    fn codes_apart(&self, files: &Files) -> Vec<Remark> {
        let mut all = Vec::new();
        for entity in self.entities.values() {
            for code in &entity.code {
                if !files.contains_key(&Place::Code(entity.id, code.id).file()) {
                    let file = Place::Entity(entity.id).file();
                    let line = files.get(&file).map_or(1, |bytes| line_of(bytes, &code.id));
                    let say = "the text of this code is missing".into();
                    all.push(Remark { file, line, say });
                }
            }
        }
        for (entity, id) in self.codes.keys() {
            let has = |is: &Entity| is.code.iter().any(|code| code.id == *id);
            if !self.entities.get(entity).is_some_and(has) {
                let (file, line) = (Place::Code(*entity, *id).file(), 1);
                let say = "no entity has this code any more, so it is only kept".into();
                all.push(Remark { file, line, say });
            }
        }
        all
    }

    /// Whether a file at this place belongs to a project. All others are only kept.
    #[must_use]
    pub fn knows(path: &str) -> bool {
        match path.split('/').collect::<Vec<_>>()[..] {
            ["project.json"] => true,
            ["entities", name] => file_id(name, EntityId::parse).is_some(),
            ["locations", id, "location.json"] => LocationId::parse(id).is_some(),
            ["scenes", id, "scene.json" | "placements.jsonl"] => SceneId::parse(id).is_some(),
            ["scenes", id, "motion", name] => {
                SceneId::parse(id).is_some() && file_id(name, PlacementId::parse).is_some()
            }
            ["entities", id, "placements.jsonl"] => EntityId::parse(id).is_some(),
            ["entities", id, "motion", name] => {
                EntityId::parse(id).is_some() && file_id(name, PlacementId::parse).is_some()
            }
            ["entities", id, name] => EntityId::parse(id).is_some() && code_id(name).is_some(),
            ["films", id, "film.json" | "shots.jsonl"] => FilmId::parse(id).is_some(),
            _ => Kind::at(path).is_some(),
        }
    }

    // What this reads and what `knows` says have to be the same places.
    fn read(&mut self, path: &str, bytes: &[u8], notes: &mut Notes) -> Result<(), Problem> {
        if bytes.is_empty() && Self::knows(path) {
            // An empty text is one. In all others there is at least the format.
            if path.ends_with(".wgsl") {
                notes.push(Problem::new(1, "this code is empty"));
            } else if path == "project.json" {
                let why = "this file is empty, so the folder cannot be opened as a project";
                return Err(Problem::new(1, why));
            } else {
                let why = "this file is empty, so what was in it is missing here: put an older \
                           copy in its place and open the project again";
                notes.push(Problem::new(1, why));
                self.others.insert(path.into(), Vec::new());
                return Ok(());
            }
        }
        let parts: Vec<&str> = path.split('/').collect();
        match parts[..] {
            ["project.json"] => self.settings = made(one(bytes, "project", "")?, notes)?,
            ["entities", name] if let Some((id, key)) = file_id(name, EntityId::parse) => {
                let mut entity: Entity = made(one(bytes, "entity", id)?, notes)?;
                entity.read_body(notes)?;
                if let Some([edit, later]) = entity.wrong_order() {
                    let why = format!(
                        "\"{}\" has to come before \"{}\" in the list of edits",
                        edit.slot, later.slot
                    );
                    notes.push(Problem::new(line_of(bytes, &edit.id), why));
                }
                self.entities.insert(key, entity);
            }
            ["entities", id, name]
                if let Some(entity) = EntityId::parse(id)
                    && let Some(code) = code_id(name) =>
            {
                // To the last byte as somebody saved it, whatever wrote it.
                match utf8(bytes) {
                    Ok(text) => {
                        notes.extend(too_long(text).map(|line| {
                            let why = "the code goes on past 256 KB here, more than can be used";
                            Problem::new(line, why)
                        }));
                        self.codes.insert((entity, code), text.into());
                    }
                    Err(problem) => {
                        notes.push(problem);
                        self.others.insert(path.into(), bytes.into());
                    }
                }
            }
            ["entities", id, "placements.jsonl"] if let Some(group) = EntityId::parse(id) => {
                for (line, placement) in self.read_placements(path, bytes, notes)? {
                    let id = placement.id;
                    let old = self.within.insert(id, (group, placement)).map(|_| ());
                    let stands = self.placements.get(&id).map(|_| ());
                    only_once(old.or(stands), &id, line)?;
                }
            }
            ["entities", group, "motion", name]
                if let Some(group) = EntityId::parse(group)
                    && let Some((id, key)) = file_id(name, PlacementId::parse) =>
            {
                self.within_motions
                    .insert((group, key), made(one(bytes, "motion", id)?, notes)?);
            }
            ["locations", id, "location.json"] if let Some(key) = LocationId::parse(id) => {
                self.locations
                    .insert(key, made(one(bytes, "location", id)?, notes)?);
            }
            ["scenes", id, "scene.json"] if let Some(key) = SceneId::parse(id) => {
                self.scenes
                    .insert(key, made(one(bytes, "scene", id)?, notes)?);
            }
            ["films", id, "film.json"] if let Some(key) = FilmId::parse(id) => {
                let json = one(bytes, "film", id)?;
                let line = json.get("output").map_or(1, |output| output.line);
                let film: Film = made(json, notes)?;
                if !film.output.is_known() {
                    let (name, version) = (&film.output.transform, film.output.version);
                    let why = format!(
                        "the color transform \"{name}\" {version} is not known here, colors are shown as they are"
                    );
                    notes.push(Problem::new(line, why));
                }
                self.films.insert(key, film);
            }
            ["scenes", scene, "motion", name]
                if let Some(scene) = SceneId::parse(scene)
                    && let Some((id, key)) = file_id(name, PlacementId::parse) =>
            {
                self.motions
                    .insert((scene, key), made(one(bytes, "motion", id)?, notes)?);
            }
            ["scenes", id, "placements.jsonl"] if let Some(scene) = SceneId::parse(id) => {
                for (line, placement) in self.read_placements(path, bytes, notes)? {
                    let id = placement.id;
                    let old = self.placements.insert(id, (scene, placement)).map(|_| ());
                    let stands = self.within.get(&id).map(|_| ());
                    only_once(old.or(stands), &id, line)?;
                }
            }
            ["films", id, "shots.jsonl"] if let Some(film) = FilmId::parse(id) => {
                for json in self.read_lines(path, bytes, "sh_")? {
                    let line = json.line;
                    let shot: Shot = made(json, notes)?;
                    let id = shot.id;
                    only_once(self.shots.insert(id, (film, shot)), &id, line)?;
                }
            }
            _ => match Kind::at(path) {
                Some((home, kind, Some(id))) => {
                    let row = id.read(one(bytes, kind.name, &id.to_string())?, notes)?;
                    self.rows.insert(id, (home, row));
                }
                Some((home, kind, None)) => {
                    self.read_rows(path, bytes, kind.letters, home, notes)?;
                }
                None => _ = self.others.insert(path.into(), bytes.into()),
            },
        }
        Ok(())
    }

    /// Each with its line.
    fn read_placements(
        &mut self,
        path: &str,
        bytes: &[u8],
        notes: &mut Notes,
    ) -> Result<Vec<(u32, Placement)>, Problem> {
        let all = self.read_lines(path, bytes, "pl_")?.into_iter();
        all.map(|json| Ok((json.line, made(json, notes)?)))
            .collect()
    }

    fn read_rows(
        &mut self,
        path: &str,
        bytes: &[u8],
        letters: &str,
        home: Home,
        notes: &mut Notes,
    ) -> Result<(), Problem> {
        for json in self.read_lines(path, bytes, letters)? {
            let line = json.line;
            let id = id_of(&json).ok_or_else(|| Problem::new(line, "is missing").named("id"))?;
            let id = RowId::parse(id).ok_or_else(|| {
                let why = format!("should be an id that begins with \"{letters}\"");
                Problem::new(line, why).named("id")
            })?;
            let row = id.read(json, notes)?;
            only_once(self.rows.insert(id, (home, row)), &id, line)?;
        }
        Ok(())
    }

    /// Reads a file with a record on every line. Gives back those whose id begins with `known`
    /// and keeps the others.
    fn read_lines(&mut self, path: &str, bytes: &[u8], known: &str) -> Result<Vec<Json>, Problem> {
        let lines = text(bytes)?.split('\n').map(str::trim_ascii).zip(1..);
        let mut lines = lines.filter(|(line, _)| !line.is_empty());
        let (line, number) = lines.next().unwrap_or(("", 1));
        let mut first = object(json::read(line, number)?)?;
        check_format(&mut first, format_of(path), number)?;
        let mut kept = KeptLines {
            first: kino_math::map(first),
            ..Default::default()
        };
        let mut mine = Vec::new();
        for (line, number) in lines {
            let json = json::read(line, number)?;
            match id_of(&json) {
                Some(id) if !id.starts_with(known) => {
                    let id = id.to_string();
                    let old = kept.records.insert(id.clone(), line.into());
                    only_once(old, &id, number)?;
                }
                _ => mine.push(json),
            }
        }
        if kept != KeptLines::default() {
            self.lines.insert(path.into(), kept);
        }
        Ok(mine)
    }

    /// How many lines of a scene are about something else than what stands in it.
    #[must_use]
    pub fn more_in(&self, scene: SceneId) -> usize {
        let of_scene = format!("scenes/{scene}/");
        let kept = self
            .lines
            .iter()
            .filter(|(path, _)| path.starts_with(&of_scene));
        let rows = self
            .rows
            .values()
            .filter(|(is, _)| *is == Home::Scene(scene));
        kept.map(|(_, kept)| kept.records.len()).sum::<usize>() + rows.count()
    }

    /// The files to write. The same project always gives the same bytes.
    #[must_use]
    pub fn to_files(&self) -> Files {
        self.write(&|_| true)
    }

    /// Only these files, and `None` for each that the project does not have.
    #[must_use]
    pub fn files_at(&self, paths: &BTreeSet<String>) -> BTreeMap<String, Option<Vec<u8>>> {
        let mut files = self.write(&|path| paths.contains(path));
        let paths = paths.iter();
        kino_math::map(paths.map(|path| (path.clone(), files.remove(path))))
    }

    fn write(&self, wanted: &dyn Fn(&str) -> bool) -> Files {
        let others = self.others.iter().filter(|(path, _)| wanted(path));
        let mut to: Files = kino_math::map(others.map(|(path, is)| (path.clone(), is.clone())));
        let mut add = |path: String, format: &str, record: &dyn Field| {
            if !wanted(&path) {
                return;
            }
            let mut json = record.write();
            if let Is::Object(fields) = &mut json.is {
                fields.insert(0, format_field(format));
            }
            let mut text = String::new();
            json.write_file(&mut text);
            to.insert(path, text.into_bytes());
        };
        add("project.json".into(), "project", &self.settings);
        for (id, entity) in &self.entities {
            add(format!("entities/{id}.json"), "entity", entity);
        }
        for ((group, id), motion) in &self.within_motions {
            add(Place::WithinMotion(*group, *id).file(), "motion", motion);
        }
        for (id, location) in &self.locations {
            add(
                format!("locations/{id}/location.json"),
                "location",
                location,
            );
        }
        for (id, scene) in &self.scenes {
            add(format!("scenes/{id}/scene.json"), "scene", scene);
        }
        for ((scene, id), motion) in &self.motions {
            add(format!("scenes/{scene}/motion/{id}.json"), "motion", motion);
        }
        for (id, film) in &self.films {
            add(format!("films/{id}/film.json"), "film", film);
        }
        let (alone, rows): (Vec<_>, Vec<_>) =
            self.rows.iter().partition(|(id, _)| id.kind().alone());
        for (id, (home, row)) in alone {
            add(Place::Row(*home, *id).file(), id.name(), row.field());
        }
        for ((entity, id), text) in &self.codes {
            let path = Place::Code(*entity, *id).file();
            if wanted(&path) {
                to.insert(path, text.clone().into_bytes());
            }
        }

        // Lines stand in the order of their ids, so that a new place in the row changes one line.
        let lines = self.lines.iter().filter(|(path, _)| wanted(path));
        let mut files: BTreeMap<_, _> =
            kino_math::map(lines.map(|(path, is)| (path.clone(), is.clone())));
        let mut add = |path: String, id: &dyn fmt::Display, record: &dyn Fn() -> Json| {
            if !wanted(&path) {
                return;
            }
            let mut line = String::new();
            record().write_line(&mut line);
            let file: &mut KeptLines = files.entry(path).or_default();
            file.records.insert(id.to_string(), line);
        };
        for (id, (scene, placement)) in &self.placements {
            let path = format!("scenes/{scene}/placements.jsonl");
            add(path, id, &|| placement.write());
        }
        for (id, (group, placement)) in &self.within {
            add(Place::Within(*group, *id).file(), id, &|| placement.write());
        }
        for (id, (film, shot)) in &self.shots {
            add(format!("films/{film}/shots.jsonl"), id, &|| shot.write());
        }
        for (id, (home, row)) in rows {
            add(Place::Row(*home, *id).file(), id, &|| row.field().write());
        }
        for (path, lines) in files {
            let first = std::iter::once(format_field(format_of(&path)))
                .chain(lines.first)
                .collect();
            let mut text = String::new();
            Json::from(Is::Object(first)).write_line(&mut text);
            for line in lines.records.values() {
                text += line.trim_end();
                text.push('\n');
            }
            to.insert(path, text.into_bytes());
        }
        to
    }
}

/// What a file with a record on every line is called, which is the name of its format too.
fn format_of(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or_default();
    name.strip_suffix(".jsonl").unwrap_or(name)
}

/// The id in the name of a file, as it stands there and as a key.
fn file_id<T>(name: &str, parse: impl Fn(&str) -> Option<T>) -> Option<(&str, T)> {
    let id = name.strip_suffix(".json")?;
    Some((id, parse(id)?))
}

/// The id in the name of the text of a program.
fn code_id(name: &str) -> Option<CodeId> {
    CodeId::parse(name.strip_suffix(".wgsl")?)
}

/// The first line on which this id is.
pub(crate) fn line_of(bytes: &[u8], id: &dyn fmt::Display) -> u32 {
    let text = String::from_utf8_lossy(bytes);
    let before = text.split_once(&id.to_string());
    1 + before.map_or(0, |(before, _)| before.matches('\n').count() as u32)
}

fn id_of(json: &Json) -> Option<&str> {
    let Is::Object(fields) = &json.is else {
        return None;
    };
    fields.iter().find(|(name, _)| name == "id")?.1.is.text()
}

fn only_once<T>(old: Option<T>, id: &dyn fmt::Display, line: u32) -> Result<(), Problem> {
    let why = || Problem::new(line, format!("{id} is already used"));
    old.map_or(Ok(()), |_| Err(why()))
}

fn utf8(bytes: &[u8]) -> Result<&str, Problem> {
    str::from_utf8(bytes).map_err(|e| {
        let before = bytes.iter().take(e.valid_up_to());
        let line = 1 + before.filter(|byte| **byte == b'\n').count() as u32;
        Problem::new(line, "this is not readable text")
    })
}

fn text(bytes: &[u8]) -> Result<&str, Problem> {
    let text = utf8(bytes)?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

/// Reads a file that holds one record. `name` is the id its path says.
fn one(bytes: &[u8], format: &str, name: &str) -> Result<Json, Problem> {
    let json = json::read(text(bytes)?, 1)?;
    let line = json.line;
    let mut fields = object(json)?;
    check_format(&mut fields, format, line)?;
    let key = match format {
        "project" => "",
        "motion" => "placement",
        _ => "id",
    };
    if let Some((_, id)) = fields.iter().find(|(field, _)| field == key)
        && id.is.text().is_some_and(|id| id != name)
    {
        let why = "the id in the file and the name of the file are different";
        return Err(Problem::new(id.line, why));
    }
    let is = Is::Object(fields);
    Ok(Json { line, is })
}

fn format_field(format: &str) -> (String, Json) {
    let format = Is::Text(format!("{format}/{VERSION}"));
    ("format".into(), format.into())
}

/// Takes the format out of `fields`, when it is one this version can read.
fn check_format(fields: &mut Vec<(String, Json)>, wanted: &str, line: u32) -> Result<(), Problem> {
    let Some(at) = fields.iter().position(|(name, _)| name == "format") else {
        return Err(Problem::new(line, "is missing").named("format"));
    };
    let (_, Json { line, is }) = fields.remove(at);
    let found = is.text().unwrap_or_default();
    let version = found
        .strip_prefix(wanted)
        .and_then(|rest| rest.strip_prefix('/'));
    let why = match version.and_then(|version| version.parse::<u32>().ok()) {
        Some(1..=VERSION) => return Ok(()),
        Some(1..) => {
            format!("a newer version made this ({found}, this one reads up to {wanted}/{VERSION})")
        }
        _ => format!("this should be \"{wanted}/{VERSION}\", not \"{found}\""),
    };
    Err(Problem::new(line, why))
}
