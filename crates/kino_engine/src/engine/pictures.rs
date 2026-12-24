//! The pictures on surfaces. The engine reads no files: it says which ones it needs, and whoever
//! has them gives it one level after another, in pieces. Until then the surfaces are drawn
//! without. Where there is a folder it does that itself, right when they are needed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Weak};

use kino_assets::{Found, cached, paths_of, prepare};
use kino_document::{Field, Is, Json, Project};
use kino_evaluate::Picture as File;
use kino_frame::{PictureKey, PictureShape};
use kino_gpu::Gpu;
use kino_render::Pictures;
use kino_store::Folder;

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
}

impl State {
    fn is_good(&self) -> bool {
        self.end == Some(Ok(()))
    }
}

/// All pictures that something in the project asked for.
#[derive(Default)]
pub(crate) struct Album {
    pub on_card: Pictures,
    all: BTreeMap<PictureKey, (File, State)>,
    /// Those that nobody was told about.
    wanted: Vec<PictureKey>,
    /// The projects of the films that are being exported, each for as long as it is there.
    exported: Vec<Weak<Project>>,
    folder: Option<Folder>,
}

impl Album {
    /// How far this one is. From now on it is needed.
    pub fn look(&mut self, gpu: &Gpu, file: &File) -> &State {
        let key = file.key();
        let is_new = !self.all.contains_key(&key);
        if is_new {
            self.all.insert(key, (file.clone(), State::default()));
            match self.folder.clone() {
                Some(folder) => {
                    let end = self.read(gpu, &folder, key, file);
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
        folder: &Folder,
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
        let there = paths_of(&file.asset)
            .into_iter()
            .find_map(|path| folder.asset(&path).transpose());
        let bytes = there.transpose()?.ok_or("its file is missing")?;
        let (found, levels) = prepare(&bytes, file.wanted)?;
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
        let used: Vec<_> = all.flat_map(on).map(|(file, _)| file.key()).collect();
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
        for (file, name) in on(project) {
            match self
                .all
                .get(&file.key())
                .map(|(_, state)| (state, state.end.as_ref()))
            {
                Some((_, None)) => waiting.push(file.key()),
                Some((state, Some(end))) => {
                    let short = file.asset.get(..8).unwrap_or(&file.asset);
                    let name = if name.is_empty() { short } else { name };
                    let why = end.as_ref().err().cloned().or_else(|| said_smaller(state));
                    bad.extend(why.map(|why| (name.to_string(), why)));
                }
                None => {}
            }
        }
        (kino_math::set(waiting).len(), kino_math::set(bad))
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

/// All pictures of a project, and what their files were called.
fn on(project: &Project) -> Vec<(File, &str)> {
    let materials = project
        .entities
        .values()
        .flat_map(|one| one.materials.values());
    let maps = materials.flat_map(|material| &material.maps);
    maps.filter_map(|(name, map)| Some((File::of(name, map)?, map.name.as_str())))
        .collect()
}

fn kept_at(file: &File) -> String {
    format!(".cache/pictures/{}-{}-1", file.asset, file.wanted)
}

fn level_bytes(shape: &PictureShape, level: u32) -> usize {
    shape.row(level) * shape.level(level)[1] as usize
}

impl Engine {
    /// From now on pictures are read from this folder, before anything is drawn with them.
    pub fn read_pictures_from(&mut self, folder: Folder) {
        self.album.borrow_mut().folder = Some(folder);
    }

    /// The pictures that are needed and that nobody was told about yet, as JSON. `file` is
    /// everywhere where it can be, and `kept` where that should be that was made of it before.
    ///
    /// ```json
    /// [{"key":"8a91…", "asset":"9f86…", "wanted":"srgb", "files":["assets/9f/9f86….png"],
    ///   "kept":".cache/pictures/9f86…-srgb-1"}]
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
        let missing = files.filter(|(file, _)| !is_there(file));
        let paths: Vec<_> = missing
            .flat_map(|(file, _)| paths_of(&file.asset))
            .collect();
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
}
