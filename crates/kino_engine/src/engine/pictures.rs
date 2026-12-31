//! The pictures on surfaces. The engine reads no files: it says which ones it needs, and whoever
//! has them gives it one level after another, in pieces. Until then the surfaces are drawn
//! without. Where there is a folder it does that itself, right when they are needed.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Weak};

use kino_assets::{Found, Levels as Made, cached, paths_of, prepare};
use kino_document::{
    Broken, EntityId, Field, Is, Json, Place, Project, Rule, SceneId, Step, wrong_asset,
};
use kino_evaluate::{PhotoSky, Picture as File, SceneMoment, maps_not_drawn};
use kino_frame::{Maps, Moment, PictureKey, PictureShape};
use kino_gpu::Gpu;
use kino_render::{Levels, Meshes, Needs, Pictures};
use kino_store::{Folder, sum};

use super::Engine;
use super::room::{self, Album as Known, Room, Who};
use crate::answer::line;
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
    /// Whether somebody is bringing some of its levels.
    coming: bool,
    /// Whether its file came while somebody was still looking for it.
    came: bool,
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
type Read = fn(&[u8], &str) -> Result<(Found, Made), String>;

/// All pictures that something in the project asked for.
#[derive(Default)]
pub(crate) struct Album {
    pub on_card: Pictures,
    all: BTreeMap<PictureKey, (File, State)>,
    /// Those of them that can be used.
    known: Known,
    pub room: Room,
    /// Those that nobody was told about.
    wanted: Vec<PictureKey>,
    /// The projects of the films that are being exported, each for as long as it is there.
    exported: Vec<Weak<Project>>,
    folder: Option<(Folder, Read)>,
}

impl Album {
    /// How far this one is. From now on it is needed.
    pub fn look(&mut self, gpu: &Gpu, file: &File) -> &State {
        self.wants(file);
        self.fetch(gpu);
        &self.all[&file.key()].1
    }

    /// From now on this one is needed. Gives whether nobody has to wait for it.
    fn wants(&mut self, file: &File) -> bool {
        let key = file.key();
        let (_, state) = self.all.entry(key).or_insert_with(|| {
            self.wanted.push(key);
            let coming = State {
                coming: true,
                ..State::default()
            };
            (file.clone(), coming)
        });
        state.end.is_some()
    }

    fn waits(&self, key: PictureKey) -> bool {
        self.all.get(&key).is_some_and(|(_, state)| state.coming)
    }

    /// `who` is about to draw something, and needs that for it. `others` is how many bytes
    /// everything else has on the card. Gives from which levels on it is drawn, once all of that
    /// is there.
    pub fn need(&mut self, gpu: &Gpu, who: &Who, needs: Needs, others: u64) -> Option<Levels> {
        let of: Vec<_> = needs.all().collect();
        self.room.ask(who, needs, others);
        self.fetch(gpu);
        let gets = self.room.gets(who)?;
        // Nobody knows how large it is before something of it came.
        let is_new = |key| (self.all.get(key)).is_some_and(|(_, state)| state.end.is_none());
        if of.iter().any(is_new) {
            return None;
        }
        let is_there = |(key, level): (&PictureKey, &u32)| {
            let first = self.on_card.first(*key);
            !self.known.contains_key(key) || first.is_some_and(|first| first <= *level)
        };
        gets.iter().all(is_there).then(|| gets.clone())
    }

    /// What is drawn next is this moment, in a view of that size. `needs` gets what it needs.
    pub fn shows(&self, needs: &mut Needs, moment: &Moment, size: [u32; 2], meshes: &Meshes) {
        let own = Needs::of(moment, size, meshes);
        let level = |(key, known): (&PictureKey, &room::Known)| {
            Some((*key, own.level(*key, &known.shape)?))
        };
        (self.on_card).see(kino_math::map(self.known.iter().filter_map(level)));
        needs.add(moment, size, meshes);
    }

    /// Asks for all levels that are needed and not there. Where there is a folder they are there
    /// when this returns.
    fn fetch(&mut self, gpu: &Gpu) {
        loop {
            self.room.plan(&self.known);
            for (key, level) in self.room.taken() {
                let is_there = self.on_card.first(key).is_none_or(|first| first <= level);
                let Some((_, state)) = self.all.get_mut(&key).filter(|_| !is_there) else {
                    continue;
                };
                if !state.coming {
                    state.coming = true;
                    self.wanted.push(key);
                }
            }
            let Some(from) = self.folder.clone() else {
                return;
            };
            let Some(key) = self.wanted.pop() else {
                return;
            };
            if let Some((file, _)) = self.all.get(&key) {
                let file = file.clone();
                let end = self.read(gpu, &from, key, &file);
                self.ends(key, end);
            }
        }
    }

    /// Reads what is needed of one from the folder and gives it to the card. What was made of it
    /// is kept there.
    fn read(
        &mut self,
        gpu: &Gpu,
        (folder, read): &(Folder, Read),
        key: PictureKey,
        file: &File,
    ) -> Result<(), String> {
        let kept = kept_at(file);
        let start = folder.part(&kept, 0, 200).ok().flatten();
        let there = start.zip(folder.size(&kept));
        if let Some((found, mut at)) = there.and_then(|(start, size)| cached(&start, size)) {
            let Some([from, to]) = self.starts(gpu, key, found) else {
                return Ok(());
            };
            for level in 0..to {
                let size = level_bytes(&found.shape, level) as u64;
                if level >= from {
                    let part = folder.part(&kept, at, size)?;
                    let bytes = part.ok_or("what was made of it is gone")?;
                    self.level(gpu, key, &found.shape, level, &bytes);
                }
                at += size;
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
        let (found, levels) = read(&bytes, &file.wanted)?;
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

    /// Makes room for one of them. Gives which levels have to come: from the first of these two
    /// to the one before the second. `None` when nobody waits for any.
    fn starts(&mut self, gpu: &Gpu, key: PictureKey, found: Found) -> Option<[u32; 2]> {
        let (_, state) = self.all.get_mut(&key).filter(|(_, state)| state.coming)?;
        let shape = found.shape;
        let largest = Pictures::largest(gpu, &shape);
        state.smaller = (largest > 0).then(|| shape.level(largest));
        state.found = Some(found);
        let known = room::Known { shape, largest };
        self.known.insert(key, known);
        // Now that its size is known there may not be enough for all of it.
        self.room.plan(&self.known);
        let taken = self.room.taken();
        let level = taken.get(&key).copied().unwrap_or(known.tail());
        let there = self.on_card.first(key).unwrap_or(shape.levels());
        if level >= there {
            state.coming = false;
            return None;
        }
        self.make_room(gpu, (key, level), &taken);
        let level = level.min(self.on_card.room(key).unwrap_or(level));
        self.on_card.start(gpu, key, shape, level);
        Some([level, there])
    }

    /// Others get smaller until this one fits: first those that nobody needs, and then down to
    /// what somebody does.
    fn make_room(&mut self, gpu: &Gpu, (new, level): (PictureKey, u32), taken: &Levels) {
        let has = |all: &Pictures, key, shape: &PictureShape| {
            all.room(key).map_or(0, |level| shape.bytes_from(level))
        };
        let shape = self.known[&new].shape;
        let more = (shape.bytes_from(level)).saturating_sub(has(&self.on_card, new, &shape));
        let others = |is_needed| {
            let which = move |(key, _): &(&PictureKey, &room::Known)| {
                **key != new && taken.contains_key(key) == is_needed
            };
            self.known.iter().filter(which)
        };
        for (key, known) in [false, true].into_iter().flat_map(others) {
            if self.on_card.bytes() + more <= self.room.for_pictures() {
                break;
            }
            let least = taken.get(key).copied().unwrap_or(known.tail());
            if self.on_card.room(*key).is_some_and(|level| level < least) {
                self.on_card.start(gpu, *key, known.shape, least);
            }
        }
    }

    fn ends(&mut self, key: PictureKey, end: Result<(), String>) {
        let Some((_, state)) = self.all.get_mut(&key) else {
            return;
        };
        state.coming = false;
        let end = end.and_then(|()| match self.on_card.first(key) {
            Some(_) => Ok(()),
            None => Err("not all of it could be read".into()),
        });
        let again = std::mem::take(&mut state.came) && end.is_err();
        if end.is_err() {
            self.on_card.is_wrong(key);
            self.known.remove(&key);
        }
        state.end = Some(end);
        if again {
            // It was not found there before, and now it is asked for again.
            self.all.remove(&key);
        }
    }

    /// Nobody brings this one any more. What is there of it stays, and whoever needs more asks
    /// again.
    fn stops(&mut self, key: PictureKey) {
        let state = self.all.get(&key).map(|(_, state)| state);
        if state.is_some_and(|state| state.end.is_none()) {
            self.ends(key, Err("it was cancelled".into()));
        } else if let Some((_, state)) = self.all.get_mut(&key) {
            state.coming = false;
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

    /// Nothing is there on another card, and everything is asked for again.
    pub fn move_on(&mut self) {
        let mut room = Room::default();
        room.set_limit(self.room.limit());
        *self = Self {
            room,
            exported: std::mem::take(&mut self.exported),
            folder: self.folder.take(),
            ..Self::default()
        };
    }

    /// Forgets all but the good ones that the project or a film that is being exported has.
    fn keep(&mut self, project: &Project) {
        let exported = self.exported();
        let all = exported.iter().map(|one| &**one).chain([project]);
        let used: Vec<_> = all.flat_map(on).map(|on| on.file.key()).collect();
        self.all
            .retain(|key, (_, state)| state.is_good() && used.contains(key));
        self.wanted.clear();
        // Whoever brings some of it stops now.
        self.all
            .values_mut()
            .for_each(|(_, state)| state.coming = false);
        self.room.leave();
        let Self {
            on_card,
            all,
            known,
            ..
        } = self;
        known.retain(|key, _| all.contains_key(key));
        on_card.keep(|key| all.contains_key(&key));
    }

    /// How many the project still waits for, and which of its pictures are not as they should be,
    /// with the reason.
    fn told(&self, project: &Project) -> (usize, BTreeSet<(String, String)>) {
        let (mut waiting, mut bad) = (Vec::new(), self.coarser(project, &Who::Screen));
        for on in on(project) {
            let file = &on.file;
            match self
                .all
                .get(&file.key())
                .map(|(_, state)| (state, state.end.as_ref()))
            {
                Some((_, None)) => waiting.push(file.key()),
                // It is seen already, and gets finer.
                Some((state, Some(_))) if state.coming => waiting.push(file.key()),
                Some((state, Some(end))) => {
                    let why = end.as_ref().err().cloned().or_else(|| said_smaller(state));
                    bad.extend(why.map(|why| (on.called().to_string(), why)));
                }
                None => {}
            }
        }
        (kino_math::set(waiting).len(), kino_math::set(bad))
    }

    /// The pictures of a project that are not as fine as `who` needs them, because the card has no
    /// more room, and that this is so.
    pub fn coarser(&self, project: &Project, who: &Who) -> Vec<(String, String)> {
        let (all, gets) = (self.room.coarser(who), self.room.gets(who));
        if all.is_empty() {
            return Vec::new();
        }
        let one = |on: On| {
            let key = on.file.key();
            let known = self.known.get(&key).filter(|_| all.contains(&key))?;
            let [width, height] = known.shape.level(*gets?.get(&key)?);
            let why = format!(
                "the graphics card has no room for all of it, so it is drawn with {width} × {height} points"
            );
            Some((on.called().to_string(), why))
        };
        on(project).into_iter().filter_map(one).collect()
    }

    /// The files of the project that are not what they were, each of them once.
    pub fn wrong(&self, project: &Project) -> Vec<(String, Broken)> {
        let (mut all, mut told) = (Vec::new(), BTreeSet::new());
        for on in on(project) {
            let state = self.all.get(&on.file.key()).map(|(_, state)| state);
            if let Some((path, is)) = state.and_then(|state| state.wrong.as_ref())
                && told.insert(path)
            {
                // The words of a rule about files know only where this one is.
                let say = format!("\"{}\": {}", on.called(), is.say);
                all.push((path.clone(), on.broken(Broken { say, ..is.clone() })));
            }
        }
        for (on, name) in beyond(project) {
            let say = format!("the picture \"{}\" of {name}: {}", on.called(), one_more());
            let fix = "take a picture out, or use one of the others for it";
            let is = Broken::new(Rule::Slots, Place::Project, Vec::new(), say, fix);
            let is = on.broken(is);
            all.push((is.at.file(), is));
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
        let mut all: Vec<_> = on(project).into_iter().filter_map(one).collect();
        // What it is on is seen when another picture of that is.
        let is_seen = |(more, _): &(On, &str)| {
            let mut all = on(project).into_iter();
            all.any(|on| used.contains(&on.file.key()) && on.is_beside(more))
        };
        let more = beyond(project).into_iter().filter(is_seen);
        all.extend(more.map(|(on, _)| (on.called().to_string(), one_more())));
        all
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
    says: Says<'a>,
}

#[derive(Clone, Copy)]
enum Says<'a> {
    /// A material of an entity, for one of its values.
    Surface(EntityId, &'a str, &'a str),
    Sky(SceneId),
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

    /// Whether both are in the same material of an entity.
    fn is_beside(&self, other: &On) -> bool {
        match (self.says, other.says) {
            (Says::Surface(a, one, _), Says::Surface(b, two, _)) => (a, one) == (b, two),
            _ => false,
        }
    }

    /// What it is taken out of when it is not needed.
    pub fn whose(&self) -> &'static str {
        match self.says {
            Says::Surface(..) => "material",
            Says::Sky(_) => "scene",
        }
    }

    /// This is wrong with it.
    pub fn broken(&self, is: Broken) -> Broken {
        let field = Step::Field;
        let (at, path) = match self.says {
            Says::Surface(entity, material, value) => {
                let name = |name: &str| Step::Name(name.into());
                let path = vec![
                    field("materials"),
                    name(material),
                    field("maps"),
                    name(value),
                ];
                (Place::Entity(entity), path)
            }
            Says::Sky(scene) => (Place::Scene(scene), vec![field("sky"), field("photo")]),
        };
        Broken { at, path, ..is }
    }
}

/// Why a picture is not used that is on a surface with enough others.
pub(crate) fn one_more() -> String {
    let most = Maps::MOST;
    format!("it is not used, because a surface has room for {most} different pictures")
}

/// The pictures that their surfaces have no room for, with the values they are for.
fn beyond(project: &Project) -> Vec<(On<'_>, &str)> {
    let full = |id: &EntityId| {
        let its = project.entities.get(id).map(|is| is.materials.iter());
        its.is_some_and(|mut all| all.any(|(_, is)| is.maps.len() > Maps::MOST))
    };
    let mut all = Vec::new();
    for on in on(project) {
        let Says::Surface(id, material, value) = on.says else {
            continue;
        };
        let is = |(slot, name, why): &(&str, &str, &str)| {
            (*slot, *name, *why) == (material, value, "tooMany")
        };
        if full(&id) && maps_not_drawn(&project.entities[&id]).iter().any(is) {
            all.push((on, value));
        }
    }
    all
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
                    says: Says::Surface(entity.id, material, value),
                })
            });
            all.extend(maps);
        }
    }
    for scene in project.scenes.values() {
        let Some((is, photo)) = PhotoSky::of(&scene.sky).zip(scene.sky.photo.as_ref()) else {
            continue;
        };
        all.extend(is.seen.into_iter().chain([is.light]).map(|file| On {
            file,
            name: &photo.name,
            says: Says::Sky(scene.id),
        }));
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
    /// [{"key":"8a91…", "asset":"9f86…", "name":"moon.jpg", "wanted":"srgb", "files":["assets/9f/9f86….png"],
    ///   "kept":".cache/pictures/9f86…-srgb-2"}]
    /// ```
    pub fn take_wanted(&mut self) -> String {
        let album = self.album.get_mut();
        // Mostly there is none, and this is asked after every picture.
        let named = match album.wanted.is_empty() {
            true => Vec::new(),
            false => on(&self.project),
        };
        let one = |key: PictureKey| {
            let (file, _) = album.all.get(&key)?;
            let its = named.iter().find(|on| on.file.asset == file.asset);
            Some(object([
                ("key", text(format!("{:x}", key.0))),
                ("asset", text(&file.asset)),
                ("name", text(its.map_or("", On::called))),
                ("wanted", text(&file.wanted)),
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
        // One that is there as fine as it can be needs no file.
        let is_whole = |file: &File| {
            let known = album.known.get(&file.key());
            known.is_some_and(|is| album.on_card.first(file.key()) == Some(is.largest))
        };
        let exported = album.exported();
        let files = exported.iter().flat_map(|one| on(one));
        let missing = files.filter(|on| !is_whole(&on.file));
        let paths: Vec<_> = missing
            .flat_map(|on| {
                let kept = kept_at(&on.file);
                std::iter::once(kept).chain(paths_of(&on.file.asset))
            })
            .collect();
        crate::answer::line(&paths.write())
    }

    /// One of them comes now. `line` is what [`Found::line`] says. Gives which of its levels are
    /// needed: from the first of these two to the one before the second. `None` when nobody waits
    /// for it any more.
    pub fn picture_starts(&mut self, key: PictureKey, line: &str) -> Option<[u32; 2]> {
        self.album
            .get_mut()
            .starts(&self.gpu, key, Found::read(line)?)
    }

    /// Whoever brings one of them stops before all of it is there.
    pub fn picture_stops(&mut self, key: PictureKey) {
        let album = self.album.get_mut();
        if album.waits(key) {
            album.stops(key);
            self.still = None;
        }
    }

    /// Whole rows of one of its levels, from the row `first` on. Those that are not needed can
    /// come too.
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

    /// A file came into the folder of the project. Where it was missing, it is asked for again,
    /// also when somebody who began to look for it before finds nothing.
    pub fn picture_came(&mut self, asset: &str) {
        self.looked.came(asset);
        let wrong = |state: &State| matches!(state.end, Some(Err(_)));
        let all = &mut self.album.get_mut().all;
        all.retain(|_, (file, state)| {
            let is = file.asset == asset;
            state.came |= is && state.coming;
            !is || !wrong(state)
        });
        self.still = None;
    }

    /// All files of the open project, for whoever looks whether they are what they were: a list
    /// of what each is called and every place where it can be. What was found before is forgotten.
    pub fn look_over(&mut self) -> String {
        line(&self.looked.begin(&self.project))
    }

    /// What is in the file of an asset: the path where it is, and its SHA-256 or why nobody can
    /// read it. Without a path there is none. Gives whether something else is known now.
    pub fn looked_at(&mut self, asset: &str, path: Option<&str>, sum: Result<&str, &str>) -> bool {
        self.looked.found(asset, path, sum)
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

    /// Asks for all pictures of a moment. Gives whether something can be seen of all of them.
    pub(super) fn has_pictures<'a>(&self, all: impl IntoIterator<Item = &'a File>) -> bool {
        let mut album = self.album.borrow_mut();
        let waits = |file: &&File| !album.wants(file);
        all.into_iter().filter(waits).count() == 0
    }

    /// The same for as fine as a picture of `moment` with this size needs them. Gives from which
    /// levels on `who` draws it, once they are there.
    pub(super) fn pictures_for(
        &self,
        who: &Who,
        moment: &Moment,
        size: [u32; 2],
    ) -> Option<Levels> {
        let needs = Needs::of(moment, size, &self.meshes);
        let others = self.ledger().others();
        let mut album = self.album.borrow_mut();
        album.need(&self.gpu, who, needs, others)
    }

    /// From now on everything has at most so many bytes on the graphics card, as far as that is
    /// possible. Pictures get coarser for that.
    pub fn set_card_limit(&mut self, bytes: u64) {
        self.album.get_mut().room.set_limit(bytes);
        self.still = None;
    }

    /// One number for those of them that cannot be drawn, and 0 when all of them can.
    pub(super) fn not_drawn<'a>(&self, all: impl IntoIterator<Item = &'a File>) -> u64 {
        let album = self.album.borrow();
        let keys = all.into_iter().map(File::key);
        let bad = keys.filter(|key| !album.all.get(key).is_some_and(|(_, state)| state.is_good()));
        bad.fold(0, |sum, key| sum ^ key.0)
    }
}
