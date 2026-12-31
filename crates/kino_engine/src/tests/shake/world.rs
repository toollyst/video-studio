//! A project that is shaken, and what always has to be so in it.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::rc::Rc;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use kino_commands::{About, Args, Cost, Envelope, History, about};
use kino_document::{Files, Is, Json, Place, PlacementId, Project};
use kino_evaluate::{FilmFrames, SceneMoment, evaluate_film, evaluate_scene, whereabouts};
use kino_frame::{Behind, Camera, Light};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};
use kino_store::{Found, Memory, Store, Write};

use super::Act;
use crate::tests::here::random::envelope;

/// The real time, for what must not take long.
#[allow(clippy::disallowed_methods)]
pub fn now() -> Instant {
    Instant::now()
}

/// How long this thread was at work, where the system says so. Others use the computer too.
fn worked() -> Duration {
    static BEGAN: LazyLock<Instant> = LazyLock::new(now);
    let said = std::fs::read_to_string("/proc/thread-self/schedstat").unwrap_or_default();
    let nanos = said.split(' ').next().and_then(|nanos| nanos.parse().ok());
    nanos.map_or_else(|| BEGAN.elapsed(), Duration::from_nanos)
}

/// What always has to be so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Alive,
    Quick,
    Refused,
    Back,
    Kept,
    Again,
    Picture,
    Hidden,
    Files,
}

impl Rule {
    pub fn broken(self) -> &'static str {
        match self {
            Self::Alive => "it panicked",
            Self::Quick => "one command took more than a second",
            Self::Refused => "what was refused changed something",
            Self::Back => "going back did not lead to what was there",
            Self::Kept => "what was saved is not what was found",
            Self::Again => "doing it again did not lead to what was there",
            Self::Picture => "a number of a picture is none",
            Self::Hidden => "taking one step back hid a later one",
            Self::Files => "a record says something else about its files than what is there",
        }
    }
}

pub type Held = Result<(), (Rule, String)>;

/// The project after a command, and the list of what was done.
#[derive(Clone, PartialEq)]
pub struct State {
    pub files: Rc<Files>,
    steps: Vec<u64>,
    at: u64,
    last: u64,
}

/// Something that a step put somewhere.
type Put = (PlacementId, Time, [f64; 3]);

pub struct World {
    store: Store<Memory>,
    pub project: Project,
    pub history: History,
    now: u64,
    acts: usize,
    /// After how many of them the pictures are looked at.
    every: usize,
    pub is: State,
    pub list: String,
    /// What there was before a step, and after it.
    before: BTreeMap<u64, Rc<Files>>,
    after: BTreeMap<u64, Rc<Files>>,
    puts: BTreeMap<u64, Vec<Put>>,
    /// The disk at the last sync, what was written since, and what a program that ends there can
    /// leave behind.
    disk: Files,
    writes: Vec<Write>,
    saved: Vec<State>,
    /// What was done, as `kino run` reads it.
    pub said: Vec<String>,
    pub refused: usize,
}

fn state(project: &Project, history: &History) -> State {
    let steps = history.done().chain(history.undone());
    State {
        files: Rc::new(project.to_files()),
        steps: steps.map(|entry| entry.step).collect(),
        at: history.at(),
        last: history.last(),
    }
}

fn list(project: &Project, history: &History) -> String {
    let args = Args::new(Is::Object(Vec::new()).into()).unwrap();
    let mut text = String::new();
    let all = history.ask(project, "history.list", args).unwrap();
    all.write_line(&mut text);
    text
}

/// All that is known of the steps, one by one. Only the order of what they touched may differ.
fn steps(history: &History) -> Vec<String> {
    let all = history.done().chain(history.undone());
    let one = all.map(|one| {
        let mut touched = one.touched.to_vec();
        kino_math::sort_by(&mut touched, Ord::cmp);
        let who = (&one.said, &one.name, &one.by, one.when);
        format!(
            "{} {who:?} {touched:?} {:?} {:?}",
            one.step, one.takes, one.turned
        )
    });
    one.collect()
}

fn open(disk: Files) -> Result<(Store<Memory>, Found), (Rule, String)> {
    let found = Store::open(Memory::new(disk), &Project::default());
    let (store, found) =
        found.map_err(|why| (Rule::Kept, format!("it cannot be opened: {why}")))?;
    if !found.outside.is_empty() {
        let why = format!("somebody else changed {:?}", found.outside);
        return Err((Rule::Kept, why));
    }
    Ok((store, found))
}

fn kept<T>(done: Result<T, String>) -> Result<T, (Rule, String)> {
    done.map_err(|why| (Rule::Kept, why))
}

impl World {
    pub fn new(files: &Files, every: usize) -> Self {
        let (store, found) = open(files.clone()).unwrap();
        let is = state(&found.project, &found.history);
        Self {
            store,
            list: list(&found.project, &found.history),
            project: found.project,
            history: found.history,
            now: 0,
            acts: 0,
            every,
            saved: vec![is.clone()],
            is,
            before: BTreeMap::new(),
            after: BTreeMap::new(),
            puts: BTreeMap::new(),
            disk: files.clone(),
            writes: Vec::new(),
            said: Vec::new(),
            refused: 0,
        }
    }

    pub fn act(&mut self, act: &Act) -> Held {
        match act {
            Act::Say(name, args) => self.run(name, args)?,
            Act::Undo => self.run("history.undo", "{}")?,
            Act::Redo => self.run("history.redo", "{}")?,
            Act::GoTo(back) => {
                let step = self.is.steps.iter().rev().nth(*back);
                self.go_to(step.copied().unwrap_or(0))?;
            }
            Act::UndoThis(id) => {
                self.run("history.undoThis", &format!(r#"{{"records":["{id}"]}}"#))?;
            }
            Act::Rest => {
                self.said.push("(rest)".into());
                self.now += 2000;
                self.tick()?;
            }
            Act::Reopen => self.reopen()?,
            Act::Kill(part) => self.kill(*part)?,
        }
        self.acts += 1;
        match self.acts % self.every {
            0 => self.looks(),
            _ => Ok(()),
        }
    }

    fn go_to(&mut self, step: u64) -> Held {
        self.run("history.goTo", &format!(r#"{{"step":{step}}}"#))
    }

    /// All the way back, and all the way forth.
    pub fn end(&mut self) -> Held {
        self.looks()?;
        let newest = self.is.steps.last().copied().unwrap_or(0);
        let now = self.history.done().last().map_or(0, |entry| entry.step);
        self.go_to(newest)?;
        let whole = Rc::clone(&self.is.files);
        self.go_to(0)?;
        let again = |(rule, why)| {
            (
                if rule == Rule::Back {
                    Rule::Again
                } else {
                    rule
                },
                why,
            )
        };
        self.go_to(newest).map_err(again)?;
        if self.is.files != whole {
            return Err((Rule::Again, differ(&self.is.files, &whole)));
        }
        self.go_to(now)
    }

    fn run(&mut self, name: &str, args: &str) -> Held {
        self.said.push(format!("{name} {args}"));
        let Ok(said) = Envelope::read(&envelope(&self.project, name, args)) else {
            self.refused += 1;
            return Ok(());
        };
        let said = Envelope {
            when: Some(self.now as i64),
            ..said
        };
        let seen = self.seen(name);
        let began = worked();
        let done = self.history.run(&mut self.project, said.clone());
        self.is_quick(worked() - began, &said)?;

        let was = state(&self.project, &self.history);
        let was = std::mem::replace(&mut self.is, was);
        let same = |rule, now: &State| {
            let why = || format!("{name}: {}", differ(&now.files, &was.files));
            (*now == was).then_some(()).ok_or_else(|| (rule, why()))
        };
        if let Err(refusal) = done {
            self.refused += 1;
            same(Rule::Refused, &self.is)?;
            if self.history.take_logged().is_some()
                || self.list != list(&self.project, &self.history)
            {
                return Err((Rule::Refused, format!("{name}: the list is another one")));
            }
            let goes = ["history.undo", "history.redo", "history.goTo"];
            return match goes.contains(&name) {
                true => Err((Rule::Back, format!("{name} was refused: {}", refusal.say))),
                false => Ok(()),
            };
        }
        self.list = list(&self.project, &self.history);
        if self.is.last > was.last {
            let step = self.is.last;
            self.before.insert(step, Rc::clone(&was.files));
            self.after.insert(step, Rc::clone(&self.is.files));
            let new = self.history.done().last().unwrap();
            let puts = put_by(name, &said.args, &new.touched).into_iter();
            let puts =
                puts.filter_map(|(id, t)| Some((id, t, whereabouts(&self.project, id, t).ok()?.p)));
            self.puts.insert(step, puts.collect());
            self.still_seen(&seen)?;
        } else {
            let after = self.history.done().last();
            let before = self.history.undone().next();
            let there = after.map(|entry| &self.after[&entry.step]);
            let there = there.or_else(|| Some(&self.before[&before?.step]));
            if let Some(there) = there.filter(|there| **there != self.is.files) {
                let why = differ(&self.is.files, there);
                return Err((Rule::Back, format!("{name}: {why}")));
            }
        }
        self.save(was, name.len() + args.len())
    }

    /// Only what is still too slow the third time is slow. One that says so itself has longer.
    fn is_quick(&self, mut took: Duration, said: &Envelope) -> Held {
        let text = said.write();
        let is_long = |one: &About| one.cost != Cost::Quick && text.contains(one.name);
        let most = Duration::from_secs(if about().any(is_long) { 20 } else { 1 });
        for _ in 0..2 {
            if took < most {
                return Ok(());
            }
            let disk = std::mem::take(&mut self.store_as_it_was());
            let (_, mut found) = open(disk)?;
            let began = worked();
            _ = found.history.run(&mut found.project, said.clone());
            took = took.min(worked() - began);
        }
        let slow = took >= most;
        let why = || (Rule::Quick, format!("{}: {took:?}", said.name));
        (!slow).then_some(()).ok_or_else(why)
    }

    /// The whole disk, also with what is not synced.
    fn store_as_it_was(&self) -> Files {
        let mut files = self.disk.clone();
        self.writes.iter().for_each(|write| redo(&mut files, write));
        files
    }

    fn save(&mut self, was: State, letters: usize) -> Held {
        kept(self.store.keep(&mut self.history))?;
        // The journal is only synced here when it begins, before it has this command.
        self.written(&was);
        if self.is != was {
            self.saved.push(self.is.clone());
        }
        if !letters.is_multiple_of(4) {
            kept(self.store.sync())?;
        }
        self.now += 100;
        self.tick()
    }

    fn tick(&mut self) -> Held {
        kept(self.store.tick(&self.project, self.now))?;
        self.written(&self.is.clone());
        Ok(())
    }

    /// Up to the last sync of the journal everything is on the disk, and with it this.
    fn written(&mut self, all: &State) {
        self.writes.extend(self.store.disk().take_writes());
        let journal = |write: &Write| matches!(write, Write::Sync { path } if path == JOURNAL);
        if let Some(at) = self.writes.iter().rposition(journal) {
            let writes = self.writes.drain(..=at);
            writes.for_each(|write| redo(&mut self.disk, &write));
            self.saved = vec![all.clone()];
        }
    }

    fn reopen(&mut self) -> Held {
        self.said.push("(reopen)".into());
        kept(self.store.close(&self.project))?;
        self.written(&self.is.clone());
        let was = steps(&self.history);
        let stay = was.len().min(200.max(self.history.undone().len() + 1));
        let disk: Files = self.store.disk().clone().into();
        self.again(disk)?;
        if self.is.files != self.saved[0].files {
            return Err((Rule::Kept, differ(&self.is.files, &self.saved[0].files)));
        }
        let now = steps(&self.history);
        if now != was[was.len() - stay..] {
            let both = now.iter().zip(&was[was.len() - stay..]);
            let other = both.filter(|(now, was)| now != was).map(|(now, _)| now);
            let (count, first) = (now.len(), other.clone().next());
            let why = format!("{count} steps are left and should be {stay}: {first:?}");
            return Err((Rule::Kept, why));
        }
        let [now, was] = [&self.is, &self.saved[0]].map(|state| (state.at, state.last));
        if now != was {
            return Err((Rule::Kept, format!("it is at {now:?} and was at {was:?}")));
        }
        self.saved = vec![self.is.clone()];
        Ok(())
    }

    fn kill(&mut self, part: u16) -> Held {
        self.said.push(format!("(kill {part})"));
        let size = |write: &Write| match write {
            Write::Append { bytes, .. } => bytes.len(),
            _ => 1,
        };
        let all: usize = self.writes.iter().map(size).sum();
        let mut left = all * usize::from(part) / usize::from(u16::MAX);
        let mut disk = self.disk.clone();
        for write in &self.writes {
            if size(write) <= left {
                left -= size(write);
                redo(&mut disk, write);
                continue;
            }
            if let Write::Append { path, bytes } = write {
                let (path, bytes) = (path.clone(), bytes[..left].into());
                redo(&mut disk, &Write::Append { path, bytes });
            }
            break;
        }
        self.again(disk)?;
        let is_one = self.saved.iter().any(|one| {
            let same = (one.at, one.last, &one.files) == (self.is.at, self.is.last, &self.is.files);
            same && one.steps.ends_with(&self.is.steps)
        });
        if !is_one {
            let (at, saved) = (self.is.at, &self.saved);
            let saved: Vec<_> = saved.iter().map(|one| one.at).collect();
            let why = format!("it is at step {at}, and was saved at one of {saved:?}");
            return Err((Rule::Kept, why));
        }
        self.saved = vec![self.is.clone()];
        Ok(())
    }

    /// The program ended with this on the disk, and is there again.
    fn again(&mut self, disk: Files) -> Held {
        let (store, found) = open(disk.clone())?;
        (self.store, self.disk) = (store, disk);
        (self.project, self.history) = (found.project, found.history);
        self.is = state(&self.project, &self.history);
        self.list = list(&self.project, &self.history);
        self.writes.clear();
        // What it wrote while it was opened. A sync of the journal is not among it.
        self.writes.extend(self.store.disk().take_writes());
        Ok(())
    }

    /// Everything that a step put somewhere and that is still there, when one is taken back.
    fn seen(&self, name: &str) -> Vec<(u64, Put)> {
        if name != "history.undoThis" {
            return Vec::new();
        }
        let taken: Vec<_> = self.history.done().filter_map(|one| one.takes).collect();
        let steps = self.history.done();
        let steps = steps.filter(|one| one.takes.is_none() && !taken.contains(&one.step));
        let puts = steps.flat_map(|one| {
            let puts = self.puts.get(&one.step).into_iter().flatten();
            puts.map(|put| (one.step, *put))
        });
        puts.filter(|(_, (id, t, p))| {
            whereabouts(&self.project, *id, *t).is_ok_and(|is| is.p == *p)
        })
        .collect()
    }

    fn still_seen(&self, seen: &[(u64, Put)]) -> Held {
        let this = self.history.done().last().and_then(|one| one.takes);
        let later = |step| this.is_some_and(|this| step > this);
        let this = self.history.done().find(|one| Some(one.step) == this);
        let went = |id: &PlacementId| {
            let about = |at: &Place| matches!(at, Place::Placement(_, is) | Place::Motion(_, is) if is == id);
            this.is_some_and(|this| this.touched.iter().any(about))
        };
        // Whatever goes along with something goes back with it.
        let went_along = |id: PlacementId| {
            let mut on = Some(id);
            for _ in 0..100 {
                let one = on.and_then(|id| self.project.placements.get(&id));
                on = one.and_then(|(_, one)| Some(one.parent.as_ref()?.placement));
                if on.as_ref().is_some_and(went) {
                    return true;
                }
            }
            false
        };
        for (step, (id, t, p)) in seen.iter().filter(|(step, _)| later(*step)) {
            if went_along(*id) {
                continue;
            }
            let now = whereabouts(&self.project, *id, *t).map(|is| is.p);
            if let Ok(now) = now
                && length(subtract(now, *p)) > 1e-9
            {
                let why = format!("step {step} put {id} at {p:?}, and now it is at {now:?}");
                return Err((Rule::Hidden, why));
            }
        }
        Ok(())
    }

    /// The scenes at three moments, and a picture of every film.
    fn looks(&self) -> Held {
        let mut all = vec![(kino_document::Place::Project, false)];
        let pointing = self.project.pointing().into_iter();
        all.extend(pointing.map(|at| (at, false)));
        if let Some(wrong) = self.project.say_files(&all).first() {
            return Err((Rule::Files, format!("{wrong:?}")));
        }
        let some = (self.acts as i64 * 7919 % 2000) * FLICKS_PER_SECOND / 24;
        for scene in self.project.scenes.keys() {
            let mut all = self.project.placements.iter();
            let camera = |(_, (at, one)): &(_, &(_, kino_document::Placement))| {
                let entity = self.project.entities.get(&one.entity);
                at == scene && entity.is_some_and(|entity| entity.kind() == "camera")
            };
            let camera = all.find(camera).map(|(id, _)| *id);
            for t in [0, some, 9_007_199_254_740_993] {
                let at = evaluate_scene(&self.project, *scene, camera, Time::from_flicks(t));
                all_finite(&at).map_err(|why| (Rule::Picture, format!("{scene} at {t}: {why}")))?;
            }
        }
        for film in self.project.films.keys() {
            let Ok(frames) = FilmFrames::of(&self.project, *film) else {
                continue;
            };
            let n = some % frames.frames.max(1);
            if let Some(is) = evaluate_film(&self.project, &frames, n, 0.0) {
                all_finite(&is.at).map_err(|why| (Rule::Picture, format!("{film}, {n}: {why}")))?;
            }
        }
        Ok(())
    }
}

const JOURNAL: &str = ".history/journal";

fn redo(files: &mut Files, write: &Write) {
    match write {
        Write::Append { path, bytes } => files.get_mut(path).unwrap().extend(bytes),
        Write::Write { path, bytes } => _ = files.insert(path.clone(), bytes.clone()),
        Write::Rename { from, to } => {
            let bytes = files.remove(from).unwrap();
            files.insert(to.clone(), bytes);
        }
        Write::Remove { path } => _ = files.remove(path),
        Write::Sync { .. } => {}
    }
}

/// The first line in which two projects are not the same.
fn differ(now: &Files, was: &Files) -> String {
    let paths = kino_math::set(now.keys().chain(was.keys()));
    let Some(path) = paths
        .into_iter()
        .find(|path| now.get(*path) != was.get(*path))
    else {
        return "the files are the same, and the list is not".into();
    };
    let [now, was] = [now, was].map(|files| {
        let bytes = files.get(path).map(Vec::as_slice).unwrap_or_default();
        String::from_utf8_lossy(bytes).into_owned()
    });
    let mut both = now.lines().zip(was.lines());
    let (now, was) = both.find(|(now, was)| now != was).unwrap_or((&now, &was));
    let cut = |line: &str| line.chars().take(300).collect::<String>();
    format!("{path}\n    now {}\n    was {}", cut(now), cut(was))
}

/// What a command says about where something is or stays, unless it was so already. A moment of a
/// film is no moment of a scene.
fn put_by(name: &str, args: &Json, touched: &[Place]) -> Vec<(PlacementId, Time)> {
    let id = || PlacementId::parse(args.get("placement")?.is.text()?);
    let time = || args.get("t")?.clone().to::<Time>().ok();
    let there = args.get("p").is_some_and(|p| p.is != Is::Nothing);
    let stopped = |id: &PlacementId| {
        let mut all = touched.iter();
        there || all.any(|at| matches!(at, Place::Motion(_, one) if one == id))
    };
    let start = |id| (id, Time::default());
    match (name, args.get("commands").map(|all| &all.is)) {
        ("placement.move", _) => id().map(start).into_iter().collect(),
        ("motion.clear", _) => id().filter(stopped).map(start).into_iter().collect(),
        ("motion.setPointAt", _) => id().zip(time()).into_iter().collect(),
        ("batch", Some(Is::List(all))) => {
            let name = |one: &Json| Some(one.get("name")?.is.text()?.to_string());
            let one = |one: &Json| Some(put_by(&name(one)?, one.get("args")?, touched));
            all.iter().filter_map(one).flatten().collect()
        }
        _ => Vec::new(),
    }
}

/// Whether every number is one that a card can draw. The first that is not is named.
fn all_finite(at: &SceneMoment) -> Result<(), String> {
    fn all<T: Copy + Debug + Into<f64>>(what: &str, numbers: &[T]) -> Result<(), String> {
        let fine = numbers.iter().all(|x| (*x).into().is_finite());
        fine.then_some(())
            .ok_or_else(|| format!("{what} {numbers:?}"))
    }
    let is = &at.moment;
    for thing in is.all() {
        all("the place", &thing.place.at)?;
        all("the turn", thing.place.turn.0.as_flattened())?;
        all("the surface", &thing.surface.numbers())?;
        for take in thing.maps.iter().flat_map(|maps| &maps.takes) {
            all("instead of a picture", &take.instead)?;
            all("the range of a picture", take.from.as_flattened())?;
        }
    }
    for light in &is.lights {
        let (toward, lux, color) = match light {
            Light::Sun {
                toward, lux, color, ..
            } => (*toward, lux, color),
            Light::Around { lux, color } => ([0.0; 3], lux, color),
            Light::Photo(photo) => ([photo.turn as f32; 3], &photo.lux, &[1.0; 3]),
            Light::Lamp(lamp) => {
                all("the place of a lamp", &lamp.at)?;
                let cone = lamp.cone.map(|cone| cone.toward);
                (cone.unwrap_or_default(), &lamp.candela, &lamp.color)
            }
        };
        all("the direction of the light", &toward)?;
        all("the light", &[*lux])?;
        all("the color of the light", color)?;
    }
    let Camera {
        place,
        focal_mm: focal,
        sensor_mm: [w, h],
        near,
        all_across: _,
        focus_m,
        shift,
        blurs,
        flat: None,
        exposure: _,
        ev: _,
    } = is.camera
    else {
        return Err("a camera of a scene that is flat".into());
    };
    all("the place of the camera", &place.at)?;
    all("the turn of the camera", place.turn.0.as_flattened())?;
    all("the lens", &[focal, w, h, near, shift[0], shift[1], blurs])?;
    all("the focus", focus_m.as_slice())?;
    match &is.background {
        Behind::Light(color) | Behind::Screen(color) => all("the background", color)?,
        Behind::Photo(photo) => all("the photo of the sky", &[photo.lux, photo.turn as f32])?,
        Behind::Sky(sky, much) => {
            for sun in &sky.suns {
                all("the sky", sun.table.as_flattened())?;
                all("the sun of the sky", &sun.toward)?;
                all("the disc of the sun", &sun.disc)?;
            }
            all("how much of the sky there is", &[*much])?;
        }
    }
    let finish = &is.finish;
    let grade = [
        finish.bright,
        finish.contrast,
        finish.temperature,
        finish.tint,
    ];
    all("the finish", &grade)?;
    all("the sky", at.sky.as_ref().map_or(&[][..], |sky| sky))?;
    if let Some(view) = &at.camera {
        all(
            "the view",
            &[&view.p[..], &view.q, &[view.lens], &view.sensor].concat(),
        )?;
    }
    at.boxes.values().try_for_each(|at| all("a grey box", at))?;
    let points = at.overlays.iter();
    let mut points = points.map(|(_, is)| [is.place.at, is.facing, is.color.map(f64::from)]);
    points.try_for_each(|is| all("a point", is.as_flattened()))?;
    let mut shapes = at.all_shapes();
    shapes.try_for_each(|(_, is)| all("a shape", &[&is.size[..], &[is.part]].concat()))
}
