//! A project as a folder of texts, and back. Knows no disk: a folder is a table of paths.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::change::{Place, wrong};
use crate::data::Data;
use crate::ends::Ends;
use crate::entity_records::too_long;
use crate::field::{Field, Notes, Unknown, made, object};
use crate::id::{
    CodeId, DataId, EntityId, FilmId, LocationId, PlacementId, SceneId, ShotId, is_id,
};
use crate::json::{self, Is, Json, Problem};
use crate::kept::Kept;
use crate::keyable::calculated;
use crate::marks::Marks;
use crate::old;
use crate::openpbr::Property;
use crate::records::{Entity, Film, Location, Motion, Placement, Scene, Settings, Shot};
use crate::rules::{Breaks, Held};
use crate::scene_records::{Fog, Home, Kind, Row, RowId};
use crate::usual::Given;
use crate::value::Value;

/// The files of a project: the path inside its folder, with `/` between the parts, and the bytes.
pub type Files = BTreeMap<String, Vec<u8>>;

/// Every sort of file that has a format. A set is in no project, but goes into one.
pub(crate) const KINDS: [&str; 29] = [
    "project",
    "entity",
    "location",
    "scene",
    "motion",
    "film",
    "score",
    "edition",
    "placements",
    "shots",
    "contacts",
    "hits",
    "events",
    "beats",
    "crowds",
    "scenes",
    "continuity",
    "transitions",
    "layers",
    "markers",
    "audio",
    "lines",
    "approvals",
    "notes",
    "tasks",
    "plates",
    "results",
    "data",
    "set",
];

/// The number of a format that this program writes, and the newest it can read. When what is in
/// such a file changes, it needs a new one, and a step in `old`.
#[must_use]
pub fn version_of(kind: &str) -> u32 {
    match kind {
        "set" => 32,
        "motion" => 13,
        "entity" => 12,
        "placements" => 6,
        "scene" => 12,
        "project" => 5,
        "audio" => 3,
        "location" => 5,
        "film" => 3,
        "shots" => 3,
        _ => 1,
    }
}

/// The formats of the files of a project, each with its number.
pub fn formats() -> impl Iterator<Item = (&'static str, u32)> {
    let kinds = KINDS.into_iter().filter(|kind| *kind != "set");
    kinds.map(|kind| (kind, version_of(kind)))
}

/// What the format of a file at this path is called.
#[must_use]
pub fn kind_at(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or_default();
    match path.split('/').collect::<Vec<_>>()[..] {
        ["entities", _] => "entity",
        [_, _, "motion", _] => "motion",
        ["data", _] => "data",
        _ => match Kind::at(path) {
            Some((_, kind, _)) => kind.format(),
            None => name.split_once('.').map_or(name, |(name, _)| name),
        },
    }
}

/// Which files another version wrote. It is no part of what the project is, so nothing compares
/// it, and taking something back does not bring it back.
#[derive(Clone, Debug, Default)]
pub struct Formats {
    /// Those that are older, each with the number it had. They are what they were, until they
    /// are written.
    pub raised: BTreeMap<String, u32>,
    /// Whether those are where the project is saved. Otherwise it is a copy of them, and they
    /// stay as they are.
    pub here: bool,
    /// Those that are newer. They are never written, only given on.
    pub newer: BTreeMap<String, Newer>,
    /// The format of what was done last, when that is newer.
    pub journal: Option<String>,
}

impl PartialEq for Formats {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// A file from a newer version.
#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct Newer {
    /// As it stands in the file, such as `scene/99`.
    pub format: String,
    pub bytes: Vec<u8>,
}

/// A whole project.
#[derive(Clone, Debug, Default, PartialEq)]
#[allow(missing_docs)]
pub struct Project {
    pub settings: Settings,
    pub entities: Kept<EntityId, Entity>,
    pub locations: Kept<LocationId, Location>,
    pub scenes: Kept<SceneId, Scene>,
    /// Each with the scene it stands in.
    pub placements: Kept<PlacementId, (SceneId, Placement)>,
    pub motions: Kept<(SceneId, PlacementId), Motion>,
    pub films: Kept<FilmId, Film>,
    /// Each with the film it belongs to.
    pub shots: Kept<ShotId, (FilmId, Shot)>,
    /// Each with whose it is.
    pub rows: Kept<RowId, (Home, Row)>,
    /// The texts of the programs of entities, each as it is in its file.
    pub codes: BTreeMap<(EntityId, CodeId), String>,
    /// What stands in a group instead of a scene, each with that group.
    pub within: Kept<PlacementId, (EntityId, Placement)>,
    pub within_motions: Kept<(EntityId, PlacementId), Motion>,
    /// What is too big for a text, and in which pieces it is.
    pub data: Kept<DataId, Data>,
    pub(crate) lines: BTreeMap<String, KeptLines>,
    /// The files this version does not know, and the programs that cannot be read.
    pub(crate) others: Files,
    /// Where a rule is broken, by record. Nothing of it is in a file.
    pub(crate) broken: Breaks,
    pub(crate) marks: Marks,
    /// What could not be read, by file.
    pub held: Vec<Held>,
    pub(crate) ends: Ends,
    pub formats: Formats,
    /// Whether it is only what one shot sees, see [`Project::for_shot`].
    pub(crate) is_for_shot: bool,
    /// Whether all that is in others has a placement of its own in it.
    pub(crate) is_unfolded: bool,
    /// What is taken where nobody says anything. Nothing of it is in a file.
    pub usual: Given,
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
    /// Reads the files of a project, looks at everything in it, and says what cannot be used
    /// yet. What this version does not know is kept, and what is damaged is in
    /// [`Project::held`].
    ///
    /// # Errors
    /// When `project.json` cannot be read, or a file has the format of another one. What a newer
    /// version wrote is there as far as it can be read, see [`Project::read_only`].
    pub fn open(files: &Files) -> Result<(Self, Vec<Remark>), Remark> {
        let (mut project, remarks) = Self::open_as_is(files)?;
        project.check();
        Ok((project, remarks))
    }

    /// The same without looking whether what was read makes sense.
    ///
    /// # Errors
    /// See [`Project::open`].
    pub fn open_as_is(files: &Files) -> Result<(Self, Vec<Remark>), Remark> {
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
            let mut found = 0;
            let read = project.read(path, bytes, &mut notes, &mut found);
            let now = version_of(kind_at(path));
            if found > now {
                let (format, bytes) = (format!("{}/{found}", kind_at(path)), bytes.clone());
                let newer = Newer { format, bytes };
                project.formats.newer.insert(path.clone(), newer);
                project.held.retain(|held| held.file != *path);
                continue;
            }
            match read {
                Ok(()) if (1..now).contains(&found) => {
                    project.formats.raised.insert(path.clone(), found);
                }
                Ok(()) => {}
                Err(Wrong::Format(problem)) => return Err(remark(path, &problem)),
                Err(Wrong::Damaged(problem)) if path == "project.json" => {
                    return Err(remark(path, &problem));
                }
                Err(Wrong::Damaged(problem)) => {
                    let name = path.rsplit('/').next().unwrap_or_default();
                    let id = name.strip_suffix(".json").filter(|id| is_id(id));
                    let id = id.map(String::from);
                    project.hold(path, true, id, bytes, &problem);
                    notes.clear();
                }
            }
            kino_math::sort_by(&mut notes, |a, b| a.line.cmp(&b.line));
            remarks.extend(notes.iter().map(|note| remark(path, note)));
        }
        remarks.extend(project.codes_apart(files));
        // The first one that can be read has the id, wherever it stands.
        let twins: Vec<bool> = project
            .held
            .iter()
            .map(|held| project.has_twin(held))
            .collect();
        for (held, twin) in project.held.iter_mut().zip(twins) {
            held.twin = twin;
        }
        let old = project.formats.raised.keys().cloned();
        project.say_in(&kino_math::set(old));
        let remarks = first(remarks.into_iter().map(|one| (one.say.clone(), one)));
        let remarks = remarks.map(|(one, more)| one.and(more));
        Ok((project, remarks.collect()))
    }

    /// Why nothing in it can be changed: a newer version wrote a part of it.
    #[must_use]
    pub fn read_only(&self) -> Option<String> {
        let newer = &self.formats.newer;
        let mut why = Vec::new();
        if let Some((path, Newer { format, .. })) = newer.first_key_value() {
            let kind = kind_at(path);
            let now = version_of(kind);
            let more = match newer.len() {
                1 => String::new(),
                2 => ", and 1 more file".into(),
                all => format!(", and {} more files", all - 1),
            };
            why.push(format!(
                "a newer version wrote {path} ({format}, this one reads up to {kind}/{now}){more}"
            ));
        }
        if let Some(format) = &self.formats.journal {
            let is = format!("a newer version wrote what was done last ({format})");
            why.push(is + ", so the last commands may be missing");
        }
        let calc = &self.settings.calc;
        let shots = self.shots.values();
        let mut strange = shots.filter_map(|(_, shot)| calc.in_shot(&shot.calc).strange());
        if let Some((name, is)) = calc.strange().or_else(|| strange.next()) {
            let is = format!("it is made with \"{name}\" {is}, which is not known here");
            let pictures = crate::calc::Way::named(name).is_some_and(|way| way.pictures);
            let what = if pictures {
                ", so its pictures may look different"
            } else {
                ", so positions may differ"
            };
            why.push(is + what);
        }
        (!why.is_empty()).then(|| why.join(". ") + ". What you see may differ")
    }

    /// What cannot be read, the first ones of every kind.
    #[must_use]
    pub fn unread(&self) -> Vec<Remark> {
        let all = first(self.held.iter().map(|one| (&one.say, one)));
        let all = all.map(|(one, more)| {
            let (file, line, say) = (one.file.clone(), one.line, one.say.clone());
            Remark { file, line, say }.and(more)
        });
        all.collect()
    }

    fn has_twin(&self, held: &Held) -> bool {
        let id = held.id.as_ref().filter(|_| !held.whole);
        id.is_some_and(|id| {
            let kept = self.lines.get(&held.file);
            self.place(id).is_some() || kept.is_some_and(|kept| kept.records.contains_key(id))
        })
    }

    fn hold(&mut self, path: &str, whole: bool, id: Option<String>, bytes: &[u8], why: &Problem) {
        self.held.push(Held {
            file: path.into(),
            line: why.line,
            whole,
            twin: false,
            id,
            bytes: bytes.into(),
            say: why.to_string(),
        });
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
            ["data", name] => file_id(name, DataId::parse).is_some(),
            _ => Kind::at(path).is_some(),
        }
    }

    // What this reads and what `knows` says have to be the same places.
    /// `found` becomes the number of its format, also when the rest cannot be read.
    fn read(
        &mut self,
        path: &str,
        bytes: &[u8],
        notes: &mut Notes,
        found: &mut u32,
    ) -> Result<(), Wrong> {
        if bytes.is_empty() && Self::knows(path) {
            // An empty text is one. In all others there is at least the format.
            if path.ends_with(".wgsl") {
                notes.push(Problem::new(1, "this code is empty"));
            } else {
                let why = match path {
                    "project.json" => {
                        "this file is empty, so the folder cannot be opened as a project"
                    }
                    _ => {
                        "this file is empty, so what was in it is missing here: put an older copy \
                          in its place and open the project again"
                    }
                };
                return Err(Problem::new(1, why).into());
            }
        }
        let parts: Vec<&str> = path.split('/').collect();
        match parts[..] {
            ["project.json"] => {
                let json = one(bytes, found, "project", "")?;
                // Whatever else a newer one has in it, it is good to know which one it is.
                if let Some(Is::Text(name)) = json.get("name").map(|name| &name.is) {
                    self.settings.name.clone_from(name);
                }
                self.settings = made(json, notes)?;
            }
            ["entities", name] if let Some((id, key)) = file_id(name, EntityId::parse) => {
                let mut entity: Entity = made(one(bytes, found, "entity", id)?, notes)?;
                entity.read_bodies(notes)?;
                let seen = entity.materials.iter();
                let seen = seen.filter(|(slot, _)| entity.is_seen_as(slot));
                for (name, value) in seen.flat_map(|(_, material)| &material.base) {
                    let drawn = Property::named(name).is_some_and(|known| known.drawn);
                    if drawn && matches!(value, Value::Keys(_)) {
                        calculated(notes, 0, name);
                    }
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
                self.read_lines(path, bytes, found, "pl_", notes, |project, json, notes| {
                    let placement: Placement = made(json, notes)?;
                    project.is_new(Place::Within(group, placement.id))?;
                    project.within.insert(placement.id, (group, placement));
                    Ok(())
                })?;
            }
            ["entities", group, "motion", name]
                if let Some(group) = EntityId::parse(group)
                    && let Some((id, key)) = file_id(name, PlacementId::parse) =>
            {
                self.within_motions
                    .insert((group, key), made(one(bytes, found, "motion", id)?, notes)?);
            }
            ["locations", id, "location.json"] if let Some(key) = LocationId::parse(id) => {
                self.locations
                    .insert(key, made(one(bytes, found, "location", id)?, notes)?);
            }
            ["scenes", id, "scene.json"] if let Some(key) = SceneId::parse(id) => {
                let noted = notes.len();
                let scene: Scene = made(one(bytes, found, "scene", id)?, notes)?;
                let sky = &scene.sky;
                let cover = sky.clouds.as_ref().map(|clouds| &clouds.cover);
                let all = [
                    (Some(&sky.time), "time"),
                    (Some(&sky.haze), "haze"),
                    (cover, "cover"),
                ];
                let fog = scene.fog.iter().flat_map(Fog::values);
                for (is, name) in all
                    .into_iter()
                    .chain(fog.map(|(name, is)| (Some(is), name)))
                    .chain(scene.corners.values().map(|(name, is)| (Some(is), name)))
                {
                    if matches!(is, Some(Value::Keys(_))) {
                        calculated(notes, noted, name);
                    }
                }
                self.scenes.insert(key, scene);
            }
            ["films", id, "film.json"] if let Some(key) = FilmId::parse(id) => {
                let json = one(bytes, found, "film", id)?;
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
            ["data", name] if let Some((id, key)) = file_id(name, DataId::parse) => {
                self.data
                    .insert(key, made(one(bytes, found, "data", id)?, notes)?);
            }
            ["scenes", scene, "motion", name]
                if let Some(scene) = SceneId::parse(scene)
                    && let Some((id, key)) = file_id(name, PlacementId::parse) =>
            {
                let noted = notes.len();
                let motion: Motion = made(one(bytes, found, "motion", id)?, notes)?;
                for layer in motion.takes.iter().flat_map(|take| &take.layers) {
                    if matches!(layer.weight, Value::Keys(_)) {
                        calculated(notes, noted, "weight");
                    }
                    let far = layer.focus.iter().map(|focus| &focus.distance);
                    for _ in far.filter(|far| matches!(far, Some(Value::Keys(_)))) {
                        calculated(notes, noted, "distance");
                    }
                }
                self.motions.insert((scene, key), motion);
            }
            ["scenes", id, "placements.jsonl"] if let Some(scene) = SceneId::parse(id) => {
                self.read_lines(path, bytes, found, "pl_", notes, |project, json, notes| {
                    let noted = notes.len();
                    let placement: Placement = made(json, notes)?;
                    if matches!(placement.at.s, Value::Keys(_)) {
                        calculated(notes, noted, "s");
                    }
                    project.is_new(Place::Placement(scene, placement.id))?;
                    project.placements.insert(placement.id, (scene, placement));
                    Ok(())
                })?;
            }
            ["films", id, "shots.jsonl"] if let Some(film) = FilmId::parse(id) => {
                self.read_lines(path, bytes, found, "sh_", notes, |project, json, notes| {
                    let shot: Shot = made(json, notes)?;
                    project.is_new(Place::Shot(film, shot.id))?;
                    project.shots.insert(shot.id, (film, shot));
                    Ok(())
                })?;
            }
            _ => match Kind::at(path) {
                Some((home, kind, Some(id))) => {
                    let row = id.read(one(bytes, found, kind.name, &id.to_string())?, notes)?;
                    self.rows.insert(id, (home, row));
                }
                Some((home, kind, None)) => {
                    let letters = kind.letters;
                    self.read_lines(
                        path,
                        bytes,
                        found,
                        letters,
                        notes,
                        |project, json, notes| {
                            let id = id_of(&json).ok_or_else(|| wrong("is missing").named("id"))?;
                            let id = RowId::parse(id).ok_or_else(|| {
                                let why = format!("should be an id that begins with \"{letters}\"");
                                wrong(why).named("id")
                            })?;
                            let noted = notes.len();
                            let row = id.read(json, notes)?;
                            if matches!(&row, Row::Sound(is) if matches!(is.gain, Value::Keys(_))) {
                                calculated(notes, noted, "gain");
                            }
                            project.is_new(Place::Row(home, id))?;
                            project.rows.insert(id, (home, row));
                            Ok(())
                        },
                    )?;
                }
                None => _ = self.others.insert(path.into(), bytes.into()),
            },
        }
        Ok(())
    }

    /// Whether nothing with this id was read before. It is found by its id alone.
    fn is_new(&self, at: Place) -> Result<(), Problem> {
        match self.place(&at.id()) {
            Some(_) => Err(wrong(format!("{} is already used", at.id()))),
            None => Ok(()),
        }
    }

    /// Reads a file with a record on every line. Gives those whose id begins with `known` to
    /// `add`, keeps the others, and holds those that cannot be read.
    fn read_lines(
        &mut self,
        path: &str,
        bytes: &[u8],
        found: &mut u32,
        known: &str,
        notes: &mut Notes,
        add: impl Fn(&mut Self, Json, &mut Notes) -> Result<(), Problem>,
    ) -> Result<(), Wrong> {
        let mut lines = text(bytes)?.split('\n').zip(1..);
        let mut lines = lines
            .by_ref()
            .filter(|(line, _)| !line.trim_ascii().is_empty());
        let (line, number) = lines.next().unwrap_or(("", 1));
        let kind = format_of(path);
        let mut first = json::read(line.trim_ascii(), number)?;
        *found = check_format(&mut first, kind)?;
        old::raise(kind, *found, false, &mut first)?;
        let mut kept = KeptLines {
            first: kino_math::map(object(first)?),
            ..Default::default()
        };
        for (whole, number) in lines {
            let line = whole.trim_ascii();
            let noted = notes.len();
            let mut id = None;
            let mut read = || {
                let mut json = json::read(line, number)?;
                id = id_of(&json).map(String::from);
                old::raise(kind, *found, true, &mut json)?;
                match &id {
                    Some(id) if !id.starts_with(known) => {
                        if kept.records.contains_key(id) {
                            return Err(wrong(format!("{id} is already used")));
                        }
                        kept.records.insert(id.clone(), line.into());
                        Ok(())
                    }
                    _ => add(self, json, notes),
                }
            };
            if let Err(mut why) = read() {
                notes.truncate(noted);
                why.line = number;
                self.hold(path, false, id, whole.as_bytes(), &why);
            }
        }
        if kept != KeptLines::default() {
            self.lines.insert(path.into(), kept);
        }
        Ok(())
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

    /// How many records there are.
    #[must_use]
    pub fn records(&self) -> usize {
        let whole = self.entities.len() + self.locations.len() + self.scenes.len();
        let moving = self.placements.len() + self.motions.len();
        let within = self.within.len() + self.within_motions.len();
        let films = self.films.len() + self.shots.len() + self.rows.len();
        whole + moving + within + films + self.codes.len() + self.data.len()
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
        for (id, data) in &self.data {
            add(Place::Data(*id).file(), "data", data);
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
        let held = self.held.iter().filter(|one| wanted(&one.file));
        for one in held.clone().filter(|one| !one.whole) {
            files.entry(one.file.clone()).or_default();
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
        for one in held {
            let file = to.entry(one.file.clone()).or_default();
            file.extend(&one.bytes);
            file.extend((!one.whole).then_some(b'\n'));
        }
        let newer = self.formats.newer.iter().filter(|(path, _)| wanted(path));
        to.extend(newer.map(|(path, is)| (path.clone(), is.bytes.clone())));
        to
    }
}

/// Why a file cannot be read.
enum Wrong {
    /// It is of another kind. Nobody here may write into such a project.
    Format(Problem),
    Damaged(Problem),
}

impl From<Problem> for Wrong {
    fn from(problem: Problem) -> Self {
        Self::Damaged(problem)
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
fn one(bytes: &[u8], found: &mut u32, format: &str, name: &str) -> Result<Json, Wrong> {
    let mut json = json::read(text(bytes)?, 1)?;
    *found = check_format(&mut json, format)?;
    old::raise(format, *found, false, &mut json)?;
    let key = match format {
        "project" => "",
        "motion" => "placement",
        _ => "id",
    };
    if let Some(id) = json.get(key)
        && id.is.text().is_some_and(|id| id != name)
    {
        let why = "the id in the file and the name of the file are different";
        return Err(Problem::new(id.line, why).into());
    }
    Ok(json)
}

fn format_field(kind: &str) -> (String, Json) {
    let format = Is::Text(format!("{kind}/{}", version_of(kind)));
    ("format".into(), format.into())
}

/// The number of a format such as `scene/1`, when it is one of this kind.
#[must_use]
pub fn number_of(kind: &str, format: &str) -> Option<u32> {
    let number = format.strip_prefix(kind)?.strip_prefix('/')?;
    number.parse().ok().filter(|number| *number > 0)
}

/// Takes the format out of a record, and says its number. It can be one that nobody here knows.
fn check_format(json: &mut Json, kind: &str) -> Result<u32, Wrong> {
    let line = json.line;
    let mut fields = object(std::mem::take(json))?;
    let Some(at) = fields.iter().position(|(name, _)| name == "format") else {
        return Err(Problem::new(line, "is missing").named("format").into());
    };
    let (_, format) = fields.remove(at);
    let is = Is::Object(fields);
    *json = Json { line, is };
    let found = format.is.text().unwrap_or_default();
    number_of(kind, found).ok_or_else(|| {
        let now = version_of(kind);
        let why = format!("this should be \"{kind}/{now}\", not \"{found}\"");
        Wrong::Format(Problem::new(format.line, why))
    })
}
