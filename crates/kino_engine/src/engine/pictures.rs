//! The pictures on surfaces. The engine reads no files: it says which ones it needs, and whoever
//! has them gives it one level after another, in pieces. Until then the surfaces are drawn
//! without. Where there is a folder it does that itself, right when they are needed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Weak};

use kino_assets::{Found, Levels, cached, paths_of, prepare};
use kino_document::{Broken, EntityId, Field, Is, Json, Place, Project, Step, wrong_asset};
use kino_evaluate::{Picture as File, SceneMoment};
use kino_frame::{PictureKey, PictureShape};
use kino_gpu::Gpu;
use kino_render::Pictures;
use kino_store::{Folder, sum};

use super::Engine;
use crate::outline::{object, text};

/// So much is given to the card at once.
const PIECE: usize = 8 << 20;

/// How far a picture is.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct State {
    pub found: Option<Found>,
    /// `None` as long as it is not decided.
    pub end: Option<Result<(), String>>,
    /// What it is like on this card, when that is not as it should be.
    pub smaller: Option<[u32; 2]>,
    /// The path of its file, when that is not what it was, and what is wrong with it.
    pub wrong: Option<(String, Broken)>,
}

impl State {
    fn is_good(&self) -> bool {
        self.end == Some(Ok(()))
    }
}

/// How a file is read. Whoever reads none itself never names this, so that what a browser gets
/// first is without the code that does it.
type Read = fn(&[u8], &str) -> Result<(Found, Levels), String>;

/// All pictures that something in the project asked for.
#[derive(Default)]
pub(crate) struct Album {
    pub on_card: Pictures,
    all: BTreeMap<PictureKey, (File, State)>,
    /// Those that nobody was told about.
    wanted: Vec<PictureKey>,
    /// The projects of the films that are being exported, each for as long as it is there.
    exported: Vec<Weak<Project>>,
    folder: Option<(Folder, Read)>,
}

impl Album {
    /// How far this one is. From now on it is needed.
    pub fn look(&mut self, gpu: &Gpu, file: &File) -> &State {
        let key = file.key();
        let is_new = !self.all.contains_key(&key);
        if is_new {
            self.all.insert(key, (file.clone(), State::default()));
            match self.folder.clone() {
                Some(from) => {
                    let end = self.read(gpu, &from, key, file);
                    self.ends(key, end);
                }
                None => self.wanted.push(key),
            }
        }
        &self.all[&key].1
    }

    fn waits(&self, key: PictureKey) -> bool {
        self.all
            .get(&key)
            .is_some_and(|(_, state)| state.end.is_none())
    }

    /// Reads one from the folder and gives it to the card. What was made of it is kept there.
    fn read(
        &mut self,
        gpu: &Gpu,
        (folder, read): &(Folder, Read),
        key: PictureKey,
        file: &File,
    ) -> Result<(), String> {
        let kept = kept_at(file);
        if let Ok(Some(bytes)) = folder.asset(&kept)
            && let Some((found, mut levels)) = cached(&bytes)
        {
            self.starts(gpu, key, found);
            for level in 0..found.shape.levels() {
                let (now, rest) = levels.split_at(level_bytes(&found.shape, level));
                self.level(gpu, key, &found.shape, level, now);
                levels = rest;
            }
            return Ok(());
        }
        let (mut good, mut wrong) = (None, None);
        for path in paths_of(&file.asset) {
            let Some(bytes) = folder.asset(&path)? else {
                continue;
            };
            let Some(is) = wrong_asset(&path, &sum(&bytes)) else {
                good = Some(bytes);
                break;
            };
            wrong = wrong.or(Some((path, is)));
        }
        let Some(bytes) = good else {
            let why = wrong.as_ref().map(|(_, is)| is.say.clone());
            if let Some((_, state)) = self.all.get_mut(&key) {
                state.wrong = wrong;
            }
            return Err(why.unwrap_or_else(|| "its file is missing".into()));
        };
        let (found, levels) = read(&bytes, file.wanted)?;
        self.starts(gpu, key, found);
        let mut keep = found.line().into_bytes();
        for (level, bytes) in (0..).zip(levels) {
            self.level(gpu, key, &found.shape, level, &bytes);
            keep.extend(bytes);
        }
        // Where that cannot be written it is only slower.
        _ = folder.put_asset(&kept, &keep);
        Ok(())
    }

    fn level(
        &mut self,
        gpu: &Gpu,
        key: PictureKey,
        shape: &PictureShape,
        level: u32,
        bytes: &[u8],
    ) {
        let rows = (PIECE / shape.row(level)).max(1);
        for (piece, bytes) in (0..).zip(bytes.chunks(rows * shape.row(level))) {
            self.on_card
                .rows(gpu, key, level, piece * rows as u32, bytes);
        }
    }

    fn starts(&mut self, gpu: &Gpu, key: PictureKey, found: Found) -> bool {
        let Some((_, state)) = self
            .all
            .get_mut(&key)
            .filter(|(_, state)| state.end.is_none())
        else {
            return false;
        };
        let there = self.on_card.start(gpu, key, found.shape);
        state.smaller = (there != found.shape.size).then_some(there);
        state.found = Some(found);
        true
    }

    fn ends(&mut self, key: PictureKey, end: Result<(), String>) {
        if let Some((_, state)) = self.all.get_mut(&key) {
            self.on_card.end(key, end.is_ok());
            state.end = Some(end);
        }
    }

    /// The pictures of this project stay for as long as somebody else has it too.
    pub fn hold(&mut self, project: &Arc<Project>) {
        self.exported.retain(|one| one.strong_count() > 0);
        self.exported.push(Arc::downgrade(project));
    }

    fn exported(&self) -> Vec<Arc<Project>> {
        self.exported.iter().filter_map(Weak::upgrade).collect()
    }

    /// Forgets all but the good ones that the project or a film that is being exported has.
    fn keep(&mut self, project: &Project) {
        let exported = self.exported();
        let all = exported.iter().map(|one| &**one).chain([project]);
        let used: Vec<_> = all.flat_map(on).map(|on| on.file.key()).collect();
        self.all
            .retain(|key, (_, state)| state.is_good() && used.contains(key));
        self.wanted.clear();
        let Self { on_card, all, .. } = self;
        on_card.keep(|key| all.contains_key(&key));
    }

    /// How many the project still waits for, and which of its pictures are not as they should be,
    /// with the reason.
    fn told(&self, project: &Project) -> (usize, BTreeSet<(String, String)>) {
        let (mut waiting, mut bad) = (Vec::new(), Vec::new());
        for on in on(project) {
            let file = &on.file;
            match self
                .all
                .get(&file.key())
                .map(|(_, state)| (state, state.end.as_ref()))
            {
                Some((_, None)) => waiting.push(file.key()),
                Some((state, Some(end))) => {
                    let why = end.as_ref().err().cloned().or_else(|| said_smaller(state));
                    bad.extend(why.map(|why| (on.called().to_string(), why)));
                }
                None => {}
            }
        }
        (kino_math::set(waiting).len(), kino_math::set(bad))
    }

    /// The files of the project that are not what they were, each of them once.
    pub fn wrong(&self, project: &Project) -> Vec<(String, Broken)> {
        let (mut all, mut told) = (Vec::new(), BTreeSet::new());
        for on in on(project) {
            let state = self.all.get(&on.file.key()).map(|(_, state)| state);
            if let Some((path, is)) = state.and_then(|state| state.wrong.as_ref())
                && told.insert(path)
            {
                all.push((path.clone(), on.broken(is.clone())));
            }
        }
        all
    }

    /// Those of `used` that cannot be drawn at all, by what their files are called in `project`.
    pub fn missing(&self, project: &Project, used: &SceneMoment) -> Vec<(String, String)> {
        let used = kino_math::set(used.all_pictures().map(File::key));
        let one = |on: On| {
            let key = on.file.key();
            let (_, state) = self.all.get(&key).filter(|_| used.contains(&key))?;
            let why = state.end.as_ref()?.as_ref().err()?;
            Some((on.called().to_string(), why.clone()))
        };
        on(project).into_iter().filter_map(one).collect()
    }

    /// The same for the answer to `engine.views`.
    pub fn answer(&self, project: &Project) -> [(&'static str, Json); 2] {
        let (waiting, bad) = self.told(project);
        let bad = bad.into_iter();
        let bad = bad.map(|(name, why)| object([("name", text(name)), ("why", text(why))]));
        [
            ("pictures", (waiting as i64).write()),
            ("badPictures", Is::List(bad.collect()).into()),
        ]
    }
}

pub(crate) fn said_smaller(state: &State) -> Option<String> {
    let [width, height] = state.smaller?;
    Some(format!(
        "it is too large for this graphics card, so it is drawn with {width} × {height} points"
    ))
}

/// A picture, and where the project says it.
pub(crate) struct On<'a> {
    pub file: File,
    name: &'a str,
    entity: EntityId,
    material: &'a str,
    value: &'a str,
}

impl On<'_> {
    /// What its file was called, or how the hash begins when nobody knows that.
    pub fn called(&self) -> &str {
        let asset = &self.file.asset;
        let short = asset.get(..8).unwrap_or(asset);
        if self.name.is_empty() {
            short
        } else {
            self.name
        }
    }

    /// This is wrong with it.
    pub fn broken(&self, is: Broken) -> Broken {
        let name = |name: &str| Step::Name(name.into());
        let path = vec![
            Step::Field("materials"),
            name(self.material),
            Step::Field("maps"),
            name(self.value),
        ];
        let at = Place::Entity(self.entity);
        Broken { at, path, ..is }
    }
}

/// All pictures of a project.
pub(crate) fn on(project: &Project) -> Vec<On<'_>> {
    let mut all = Vec::new();
    for entity in project.entities.values() {
        for (material, is) in entity.materials.iter() {
            let maps = is.maps.iter().filter_map(|(value, map)| {
                Some(On {
                    file: File::of(value, map)?,
                    name: &map.name,
                    entity: entity.id,
                    material,
                    value,
                })
            });
            all.extend(maps);
        }
    }
    all
}

fn kept_at(file: &File) -> String {
    format!(".cache/pictures/{}-{}-2", file.asset, file.wanted)
}

fn level_bytes(shape: &PictureShape, level: u32) -> usize {
    shape.row(level) * shape.level(level)[1] as usize
}

impl Engine {
    /// From now on pictures are read from this folder, before anything is drawn with them.
    pub fn read_pictures_from(&mut self, folder: Folder) {
        self.album.borrow_mut().folder = Some((folder, prepare));
    }

    /// The pictures that are needed and that nobody was told about yet, as JSON. `file` is
    /// everywhere where it can be, and `kept` where that should be that was made of it before.
    ///
    /// ```json
    /// [{"key":"8a91…", "asset":"9f86…", "wanted":"srgb", "files":["assets/9f/9f86….png"],
    ///   "kept":".cache/pictures/9f86…-srgb-2"}]
    /// ```
    pub fn take_wanted(&mut self) -> String {
        let album = self.album.get_mut();
        let one = |key: PictureKey| {
            let (file, _) = album.all.get(&key)?;
            Some(object([
                ("key", text(format!("{:x}", key.0))),
                ("asset", text(&file.asset)),
                ("wanted", text(file.wanted)),
                ("files", paths_of(&file.asset).to_vec().write()),
                ("kept", text(kept_at(file))),
            ]))
        };
        let all = std::mem::take(&mut album.wanted)
            .into_iter()
            .filter_map(one);
        let all: Json = Is::List(all.collect()).into();
        crate::answer::line(&all)
    }

    /// Everywhere where the files can be that films on their way into a file still need, as
    /// JSON. When another project is opened, whoever has files keeps these at hand.
    #[must_use]
    pub fn files_for_exports(&self) -> String {
        let album = self.album.borrow();
        let is_there = |file: &File| {
            let one = album.all.get(&file.key());
            one.is_some_and(|(_, state)| state.is_good())
        };
        let exported = album.exported();
        let files = exported.iter().flat_map(|one| on(one));
        let missing = files.filter(|on| !is_there(&on.file));
        let paths: Vec<_> = missing.flat_map(|on| paths_of(&on.file.asset)).collect();
        crate::answer::line(&paths.write())
    }

    /// One of them comes now. `line` is what [`Found::line`] says. Gives `false` when nobody
    /// waits for it any more.
    pub fn picture_starts(&mut self, key: PictureKey, line: &str) -> bool {
        let found = Found::read(line);
        found.is_some_and(|found| self.album.get_mut().starts(&self.gpu, key, found))
    }

    /// Whole rows of one of its levels, from the row `first` on.
    pub fn picture_rows(&mut self, key: PictureKey, level: u32, first: u32, bytes: &[u8]) -> bool {
        let album = self.album.get_mut();
        album.waits(key) && album.on_card.rows(&self.gpu, key, level, first, bytes)
    }

    /// Now all of it is there, or it cannot be used and why.
    pub fn picture_ends(&mut self, key: PictureKey, end: Result<(), String>) {
        let album = self.album.get_mut();
        if album.waits(key) {
            album.ends(key, end);
            self.still = None;
        }
    }

    /// The file at `path` cannot be used for it: `sum` is the SHA-256 of what is in there. Gives
    /// what is wrong with it.
    pub fn picture_is_wrong(&mut self, key: PictureKey, path: &str, sum: &str) -> Option<String> {
        let is = wrong_asset(path, sum)?;
        let say = is.say.clone();
        let album = self.album.get_mut();
        if album.waits(key) {
            album.ends(key, Err(say.clone()));
            if let Some((_, state)) = album.all.get_mut(&key) {
                state.wrong = Some((path.into(), is));
            }
            self.still = None;
        }
        Some(say)
    }

    /// A file came into the folder of the project. Where it was missing, it is asked for again.
    pub fn picture_came(&mut self, asset: &str) {
        let wrong = |state: &State| matches!(state.end, Some(Err(_)));
        let all = &mut self.album.get_mut().all;
        all.retain(|_, (file, state)| file.asset != asset || !wrong(state));
        self.still = None;
    }

    /// The pictures of the project that cannot be drawn as they should be: what the file was
    /// called, and why.
    #[must_use]
    pub fn bad_pictures(&self) -> BTreeSet<(String, String)> {
        self.album.borrow().told(&self.project).1
    }

    pub(super) fn forget_pictures(&mut self) {
        self.album.get_mut().keep(&self.project);
    }

    /// Asks for all pictures of a moment. Gives whether they are all there.
    pub(super) fn has_pictures<'a>(&self, all: impl IntoIterator<Item = &'a File>) -> bool {
        let mut album = self.album.borrow_mut();
        let waits = |file: &&File| album.look(&self.gpu, file).end.is_none();
        all.into_iter().filter(waits).count() == 0
    }

    /// One number for those of them that cannot be drawn, and 0 when all of them can.
    pub(super) fn not_drawn<'a>(&self, all: impl IntoIterator<Item = &'a File>) -> u64 {
        let album = self.album.borrow();
        let keys = all.into_iter().map(File::key);
        let bad = keys.filter(|key| !album.all.get(key).is_some_and(|(_, state)| state.is_good()));
        bad.fold(0, |sum, key| sum ^ key.0)
    }
}
