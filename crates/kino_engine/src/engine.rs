use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use kino_commands::{Args, Code, History, Refusal, newer};
use kino_document::{
    EntityId, Files, FilmId, Given, Json, LayerId, OwnCalc, PlacementId, PlainDay, Project, Remark,
    SceneId, ShotId, View,
};
use kino_evaluate::{
    DOWN, FilmFrames, FilmMoment, Hour, Kept, SceneMoment, Through, WholeFrame, above,
    chosen_finish, evaluate_entity, finish_in, shapes_in,
};
use kino_finish::{Finishing, LIGHT, Nth};
use kino_frame::{Behind, MeshKey, Moment};
use kino_gpu::{Gpu, GpuError, Picture, wgpu};
use kino_math::{FLICKS_PER_SECOND, Time};
use kino_mesh::Mesh;
use kino_render::{Levels, Marked, Meshes, Needs, Pictures, Quality, ScenePass, Skipped, TestCard};
use kino_session::{Clock, Drag, Play};
use kino_store::{Kind, Memory, Store, Trouble, Write};

use crate::answer::{answer, files_as_text, line, refused};
use crate::ask::{Around, LeftOut, ask};
use crate::film::{seen, shown};
use crate::problems::Lines;
use crate::sample::{SkyIs, daylight};
use crate::whole::Looked;
use photo::Cut;
use places::Places;

#[cfg(test)]
pub(crate) mod answer_tests;
#[cfg(test)]
mod better_tests;
#[cfg(test)]
mod card_tests;
mod choose;
#[cfg(test)]
mod choose_tests;
mod compare;
pub use compare::Other;
#[cfg(test)]
mod compare_tests;
pub mod export;
#[cfg(test)]
mod exposure_tests;
#[cfg(test)]
mod keys_tests;
mod lamps;
#[cfg(test)]
mod lamps_tests;
#[cfg(test)]
mod landing_tests;
mod onion;
mod places;
mod shown;
#[cfg(test)]
mod shown_tests;
#[cfg(test)]
mod snap_tests;
#[cfg(test)]
mod stack_tests;
#[cfg(test)]
mod step_tests;
pub use onion::Onion;
mod paths;
pub mod photo;
#[cfg(test)]
mod photo_tests;
pub(crate) mod pictures;
#[cfg(test)]
mod plan_tests;
pub mod play;
mod room;
#[cfg(test)]
mod room_tests;
pub mod views;

use pictures::Album;
pub use room::Ledger;
use room::Who;
use views::{Off, OnScreen, Stack, Views};

/// How long the line on the test card takes from left to right.
const SWEEP: Time = Time::from_flicks(10 * FLICKS_PER_SECOND);

/// One open project and the card it is drawn with.
pub struct Engine {
    /// Copied when it changes while a film of it is being exported, and otherwise never.
    project: Arc<Project>,
    history: History,
    drag: Drag,
    play: Play,
    /// By which a film plays.
    clock: Clock,
    remarks: Vec<Remark>,
    lines: Lines,
    /// Where it is kept, when it was opened for that.
    store: Option<Store<Memory>>,
    /// Whether something was done to the project since it was opened.
    changed: bool,
    /// Why nothing may be done to it, when somebody else is at it.
    read_only: Option<Refusal>,
    gpu: Rc<Gpu>,
    views: Views<OnScreen>,
    /// Whose colors a scene has on screen.
    film: Option<FilmId>,
    /// The frame of a film that was shown last, while nothing on screen has changed since.
    still: Option<Moment>,
    /// Whether the picture that is there has to be drawn again while the film plays.
    soon: bool,
    meshes: Meshes,
    album: RefCell<Album>,
    /// What somebody found who looked whether the files are what they were.
    looked: Looked,
    /// What does not have to be calculated again for every picture and every answer.
    kept: RefCell<Kept>,
    /// Draws the pictures that never reach the screen.
    away: Option<Drawing>,
    /// A frame of a file that is drawn bit by bit. Whatever else is drawn there ends it.
    begun: Option<Begun>,
    /// What has a line around it on screen, in its order, and the layer whose paths are seen.
    marks: (Vec<PlacementId>, Option<LayerId>),
    /// Whether the ways of everything else are seen too, and not only in a plan.
    all_paths: bool,
    /// What is seen of the moments before and after.
    onion: Option<Onion>,
    /// Whether what is shown next is only what is there already, but better.
    better: bool,
    /// How much is done for what is not on screen.
    off: Off,
    /// Whether somebody wants to know what the next picture takes.
    passes: Cell<bool>,
}

/// All that is done to get from a moment to a picture.
struct Drawing {
    scene: ScenePass,
    finishing: Finishing,
}

impl Drawing {
    fn new(gpu: &Gpu) -> Self {
        Self {
            scene: ScenePass::new(gpu, LIGHT),
            finishing: Finishing::new(gpu),
        }
    }

    /// One for other pictures. What takes long to get ready is there only once.
    fn another(&self, gpu: &Gpu) -> Self {
        Self {
            scene: self.scene.another(gpu),
            finishing: self.finishing.another(),
        }
    }

    /// The bytes of the shadows, which all share, and those of what only this one has.
    fn bytes(&self) -> [u64; 2] {
        let [shadows, own] = self.scene.bytes();
        [shadows, own + self.finishing.bytes()]
    }

    /// What is marked gets its lines over all that a picture is. With an `n` it is the mean of so
    /// many pictures and this one.
    fn draw(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        (moment, marked, nth): (&Moment, Marked, Option<Nth>),
        meshes: &Meshes,
        pictures: &Pictures,
    ) -> Skipped {
        self.scene.mark(marked);
        self.scene.set_nth(nth.map_or(0, |nth| nth.n));
        let skipped = self.finishing.draw(gpu, view, moment, nth, |light, left| {
            let skipped = self.scene.draw(gpu, light, moment, meshes, pictures);
            if let Some(left) = left {
                self.scene.draw_left(gpu, left);
            }
            skipped
        });
        self.scene.draw_marks(gpu, view);
        skipped
    }
}

fn ledger(
    views: &Views<OnScreen>,
    away: Option<&Drawing>,
    meshes: &Meshes,
    album: &Album,
) -> Ledger {
    Ledger {
        shapes: meshes.size().1,
        pictures: album.on_card.bytes(),
        shadows: views.any().or(away).map_or(0, |any| any.bytes()[0]),
        views: views.bytes() + away.map_or(0, |away| away.bytes()[1]),
        limit: album.room.limit(),
    }
}

/// A picture, and what was left out of it.
type Drawn = Result<(Picture, Skipped), GpuError>;

/// A frame of which not all pictures are drawn yet.
struct Begun {
    who: Who,
    /// Which one of the file it is, and how large.
    n: i64,
    size: [u32; 2],
    frame: WholeFrame,
    stack: Stack,
    seen: Levels,
    places: Places,
    picture: kino_gpu::Begun,
    /// How many of them are.
    done: u32,
    /// Which part of it, when it is a large one.
    cut: Cut,
    is_photo: bool,
}

/// What a small picture is of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Small {
    /// The frame in the middle of this shot.
    Shot(ShotId),
    /// This frame of a shot, so large that two ways of calculating can be told apart. With these
    /// numbers it is as another way would make it.
    Frame(ShotId, i64, Other),
    /// This one alone.
    Entity(EntityId),
    /// What this camera of a scene sees at a moment of that, in a shot or without any.
    Camera(PlacementId, Time, Option<ShotId>),
}

impl Small {
    /// Reads `{"shot":"sh_…"}`, `{"entity":"en_…"}` or `{"camera":"pl_…","t":0}`, which can have
    /// a `shot` too. A shot can have a frame `n`, and then `calc`, such as `{"light":2}`.
    ///
    /// # Errors
    /// When it is neither.
    pub fn read(text: &str) -> Result<Self, Refusal> {
        let mut args = Args::new(Json::read(text, 1)?)?;
        let of = match (args.maybe("camera")?, args.maybe("shot")?) {
            (Some(camera), shot) => Self::Camera(camera, args.take("t")?, shot),
            (None, Some(shot)) => match args.maybe("n")? {
                Some(n) => {
                    let calc: Option<OwnCalc> = args.maybe("calc")?;
                    Self::Frame(shot, n, calc.unwrap_or_default().all().map(|(_, is)| is))
                }
                None => Self::Shot(shot),
            },
            (None, None) => Self::Entity(args.take("entity")?),
        };
        args.end()?;
        Ok(of)
    }
}

/// Gives which part of a frame a picture shows, the first of these numbers of so many.
type PartOf<'a> = dyn Fn(&mut Engine, &WholeFrame, [u32; 2]) -> Option<SceneMoment> + 'a;

impl Engine {
    /// An engine. It shows its pictures where [`Engine::add_view`] says, which can be nowhere.
    ///
    /// # Errors
    /// When there is no card this system can use.
    pub async fn start() -> Result<Self, GpuError> {
        Ok(Self {
            project: Arc::default(),
            history: History::default(),
            drag: Drag::default(),
            play: Play::default(),
            clock: Clock::default(),
            remarks: Vec::new(),
            lines: Lines::default(),
            store: None,
            changed: false,
            read_only: None,
            gpu: Rc::new(Gpu::open().await?),
            views: Views::default(),
            film: None,
            still: None,
            soon: false,
            meshes: Meshes::default(),
            album: RefCell::default(),
            looked: Looked::default(),
            kept: RefCell::default(),
            away: None,
            begun: None,
            marks: Default::default(),
            all_paths: false,
            onion: None,
            better: false,
            off: Off::default(),
            passes: Cell::new(false),
        })
    }

    /// Replaces the open project with the one in `files`. Keeps the old one when that fails.
    ///
    /// # Errors
    /// When the files are not a project this version can read.
    pub fn open(&mut self, files: &Files) -> Result<(), Remark> {
        let (mut project, mut remarks) = Project::open(files)?;
        remarks.extend(project.missing(files));
        self.lines = Lines::of(&project, files);
        project.usual = self.project.usual.clone();
        (self.project, self.remarks) = (Arc::new(project), remarks);
        self.history = History::default();
        self.drag = Drag::default();
        self.play = Play::default();
        (self.store, self.changed) = (None, false);
        self.forget_pictures();
        Ok(())
    }

    /// What is taken from now on where nobody says anything, as in `defaults/new.json`, how
    /// what is drawn over a picture looks, as in `defaults/marks.json`, what skies can be made of,
    /// as in `defaults/worlds.json`, and how the program works, as in `defaults/work.json`. What
    /// was made before stays as it is.
    ///
    /// # Errors
    /// What is wrong with it. Then all of it stays as it was.
    pub fn set_usual(
        &mut self,
        new: &str,
        marks: &str,
        worlds: &str,
        work: &str,
    ) -> Result<(), String> {
        self.take_usual(Given::of(new, marks, worlds, work)?);
        Ok(())
    }

    /// The same for somebody who has read them already.
    pub fn take_usual(&mut self, usual: Given) {
        Arc::make_mut(&mut self.project).usual = usual;
        self.still = None;
    }

    /// The files of a new project, see [`crate::new_project`]. The open one stays as it is.
    ///
    /// # Errors
    /// When something in the commands is wrong.
    pub fn new_project(
        &self,
        name: &str,
        seed: &str,
        commands: &str,
        with: &str,
    ) -> Result<Files, Refusal> {
        crate::new_project(name, seed, commands, with, self.project.usual.clone())
    }

    /// After how many seconds in which nothing was done [`Engine::tick`] writes the files.
    #[must_use]
    pub fn rests_after(&self) -> f64 {
        self.project.usual.work().save.after
    }

    /// Whether something was done to the open project that can be taken back.
    #[must_use]
    pub fn touched(&self) -> bool {
        self.history.at() > 0
    }

    /// The same for a folder that everything is saved in from now on, and with what was done
    /// before. `files` are all of it, also the hidden ones of ours. What has to be done to the
    /// real folder comes out of [`Engine::take_writes`].
    ///
    /// `take` is for an open project that would be gone, or could not be found again. Where no
    /// project is, it goes there with all that was done to it. When there is one and this one
    /// is [`Engine::touched`], this says `false` and leaves everything as it is, and with
    /// `lose` the other is opened all the same. Without `take`, or when nothing is in the open
    /// project, a new one begins where none is.
    ///
    /// # Errors
    /// When what is in the folder is no project this version can read.
    pub fn open_to_save(&mut self, files: Files, take: bool, lose: bool) -> Result<bool, Trouble> {
        self.open_in(files, take, lose, false)
    }

    /// Opens a project that somebody else had until now, see [`Store::take_over`].
    ///
    /// # Errors
    /// When what is there is no project this version can read.
    pub fn take_over(&mut self, files: Files) -> Result<(), Trouble> {
        self.open_in(files, false, true, true).map(|_| ())
    }

    fn open_in(
        &mut self,
        files: Files,
        take: bool,
        lose: bool,
        over: bool,
    ) -> Result<bool, Trouble> {
        let mut new = Project::default();
        new.settings.name = "Untitled".into();
        new.usual = self.project.usual.clone();
        let open = self.project.to_files();
        let empty = open == Project::default().to_files() || open == new.to_files();
        let moves = take && (self.history.last() > 0 || !empty);
        let new = if moves { &self.project } else { &new };
        let how = if over { Store::take_over } else { Store::open };
        let (mut store, found) = how(Memory::new(files), new)?;
        if found.kind != Kind::Project && moves {
            store.begin(Arc::make_mut(&mut self.project), &mut self.history)?;
        } else if take && self.touched() && !lose {
            return Ok(false);
        } else {
            self.lines = Lines::of(&found.project, &found.files);
            (self.project, self.remarks) = (Arc::new(found.project), found.remarks);
            self.history = found.history;
        }
        let say = |file: String, say: String| Remark { file, line: 1, say };
        if found.kind == Kind::NewBesideOthers {
            let why = "this project is new, and other files are in its folder too";
            self.remarks.push(say("project.json".into(), why.into()));
        }
        for path in found.outside {
            let why = "changed outside, so what was done before cannot be taken back";
            self.remarks.push(say(path, why.into()));
        }
        if found.missed > 0 {
            let why = format!(
                "{} commands are not in the files that changed",
                found.missed
            );
            self.remarks.push(say("project.json".into(), why));
        }
        self.drag = Drag::default();
        self.play = Play::default();
        (self.store, self.changed) = (Some(store), false);
        self.forget_pictures();
        Ok(true)
    }

    /// From here on every command is refused, because somebody else is at the project: `why`
    /// that is and how to change it. Without that they are possible again. What is being dragged
    /// is where it was. This is about who has the project and not about what is in it, so it
    /// stays when another one is opened.
    pub fn set_read_only(&mut self, why: Option<(String, String)>) {
        self.drag = Drag::default();
        self.read_only = why.map(|(say, fix)| Refusal {
            code: Code::ReadOnly,
            say,
            fix: Some(fix),
            at: None,
            shared: None,
        });
    }

    /// Runs a command on the open project. The command and the answer are JSON: see
    /// `kino_commands::Envelope`, `kino_session::Drag` and `answer.rs`.
    pub fn run(&mut self, command: &str) -> String {
        if let Some(why) = &self.read_only {
            let why = newer(&self.project).unwrap_or_else(|| why.clone());
            return line(&refused(why));
        }
        let before = (self.history.last(), self.history.at());
        let answer = answer(
            Arc::make_mut(&mut self.project),
            &mut self.history,
            &mut self.drag,
            command,
        );
        if let Some(store) = &mut self.store {
            // Memory takes everything. Whether the real folder does is seen where it is written.
            _ = store.keep(&mut self.history);
        }
        self.changed |= (self.history.last(), self.history.at()) != before;
        self.is_new();
        answer
    }

    /// Whatever is saved from now on has the format there is now. Files that are older stay so
    /// until the first change is written.
    fn is_new(&mut self) {
        let waits = self.store.as_ref().is_some_and(Store::waits);
        if self.changed && !waits && !self.project.formats.raised.is_empty() {
            let project = Arc::make_mut(&mut self.project);
            project.formats.raised.clear();
        }
    }

    /// Tells the time in milliseconds, after every command and two seconds after the last one.
    /// Then the files are written, and without a time right away.
    pub fn tick(&mut self, now: Option<u64>) {
        if let Some(store) = &mut self.store {
            _ = match now {
                Some(now) => store.tick(&self.project, now),
                None => store.close(&self.project),
            };
        }
        self.is_new();
    }

    /// What has to be done to the real folder, in this order. Each has to be on the disk before
    /// the next one begins.
    pub fn take_writes(&mut self) -> Vec<Write> {
        let store = self.store.as_mut();
        store.map_or_else(Vec::new, |store| store.disk().take_writes())
    }

    /// How much of the graphics card is taken.
    #[must_use]
    pub fn ledger(&self) -> Ledger {
        ledger(
            &self.views,
            self.away.as_ref(),
            &self.meshes,
            &self.album.borrow(),
        )
    }

    /// What it took to draw the last picture that is not on screen, as JSON, or `null`.
    pub fn cost(&self) -> String {
        let is = self.away.as_ref().map(|away| away.scene.report());
        is.map_or_else(|| "null".into(), |is| line(&views::costs(is)))
    }

    /// Answers a question about the open project as it looks now, which stays as it is. Both
    /// are JSON: see `ask.rs`.
    pub fn ask(&mut self, question: &str) -> String {
        let around = Around {
            history: &self.history,
            remarks: &self.remarks,
            lines: &self.lines,
            wrong: &|project| {
                let mut all = self.album.borrow().wrong(project);
                all.extend(self.looked.wrong(project, &all));
                all
            },
            card: &|| {
                let gpu = &self.gpu;
                (gpu.card_name(), gpu.largest_side(), gpu.is_software())
            },
            play: &self.play,
            views: &|project| {
                let pictures = self.album.borrow().answer(project);
                let ledger = ledger(
                    &self.views,
                    self.away.as_ref(),
                    &self.meshes,
                    &self.album.borrow(),
                );
                self.views
                    .answer(OnScreen::is, self.meshes.size(), ledger, pictures)
            },
            passes: &|| {
                self.passes.set(true);
                self.gpu.passes()
            },
            picture: &|file| self.album.borrow_mut().look(&self.gpu, file).clone(),
            kept: &self.kept,
        };
        self.drag
            .look(Arc::make_mut(&mut self.project), |project, _| {
                ask(project, &around, question)
            })
    }

    /// The files of the open project, see [`files_as_text`]. What is being dragged is where it
    /// was.
    #[must_use]
    pub fn files(&self) -> String {
        files_as_text(&self.project.to_files())
    }

    /// The name of the graphics card, for problem reports.
    #[must_use]
    pub fn card_name(&self) -> String {
        self.gpu.card_name()
    }

    /// Whether there is no real graphics card, and the processor does what one would do.
    #[must_use]
    pub fn is_software(&self) -> bool {
        self.gpu.is_software()
    }

    /// How many points a picture can have on its longer side.
    #[must_use]
    pub fn largest_side(&self) -> u32 {
        self.gpu.largest_side()
    }

    /// Waits until the graphics card is gone and gives the reason. [`Engine::take_card`] gives it
    /// another one then. Only one can wait.
    pub fn card_lost(&self) -> impl Future<Output = String> + use<> {
        self.gpu.lost()
    }

    /// Goes on with this card, because the other one is gone. Nothing happens to the project, to
    /// what was done, or to films that are being exported. All views are gone: no browser shows
    /// anything more on a canvas whose card was lost. All else goes there again when it is needed.
    pub fn take_card(&mut self, gpu: Gpu) {
        (self.away, self.begun) = (None, None);
        self.views.leave();
        self.meshes = Meshes::default();
        self.album.get_mut().move_on();
        self.still = None;
        self.gpu = Rc::new(gpu);
    }

    /// Why the graphics card is gone, if it is.
    #[must_use]
    pub fn lost_card(&self) -> Option<String> {
        self.gpu.why_lost()
    }

    /// The picture at `time`, in ordinary memory.
    ///
    /// # Errors
    /// When the card fails on the way.
    pub async fn picture(&self, time: Time, width: u32, height: u32) -> Result<Picture, GpuError> {
        let card = TestCard::new(&self.gpu, Picture::FORMAT);
        self.gpu
            .picture(width, height, |view| {
                card.draw(&self.gpu, view, line_at(time))
            })
            .await
    }

    /// From here on a scene has the colors of this film on screen. Without one, or when it is
    /// gone, it has those of the first film.
    pub fn choose_film(&mut self, film: Option<FilmId>) {
        self.film = film;
    }

    /// Shows a scene of the open project at `time`, filmed through a placement or a view, and
    /// says what that is, as JSON: see `film.rs`.
    pub fn show_scene(
        &mut self,
        scene: SceneId,
        through: impl Into<Through>,
        time: Time,
    ) -> String {
        let mut all = self.moment(scene, through.into(), time);
        let (film, project) = (self.film, Arc::make_mut(&mut self.project));
        all.moment.finish = self
            .drag
            .look(project, |project, _| chosen_finish(project, film));
        self.show_moment(&mut all, Some((scene, time)), None);
        seen(&all, self.views.aspect())
    }

    /// The same picture in ordinary memory.
    ///
    /// # Errors
    /// When the card fails on the way.
    pub async fn picture_of_scene(
        &mut self,
        scene: SceneId,
        through: impl Into<Through>,
        time: Time,
        width: u32,
        height: u32,
    ) -> Result<(Picture, LeftOut), GpuError> {
        let all = self.moment(scene, through.into(), time);
        let (picture, _) = self.picture_of(&all.moment, width, height).await?;
        Ok((picture, all.left_out))
    }

    /// Shows the frame `n` of a film and says what that is, as JSON: see `film.rs`. Outside of
    /// the film it shows nothing and says `null`.
    ///
    /// With a `camera` of the scene it is seen by that one instead of the one of the shot.
    pub fn show_film(&mut self, film: FilmId, n: i64, camera: Option<PlacementId>) -> String {
        let mut is = self.film_moment(film, n, camera);
        self.show_film_moment(is.as_mut());
        let stays = is.as_ref().filter(|_| self.views.stays());
        self.still = stays.map(|is| is.at.moment.clone());
        line(&shown(is.as_ref(), self.views.aspect()))
    }

    fn show_film_moment(&mut self, is: Option<&mut FilmMoment>) {
        if let Some(is) = is {
            let scene = is.scene.map(|scene| (scene, is.t));
            self.show_moment(&mut is.at, scene, Some(is.shot));
        }
    }

    /// The frame `n` of a film, with everything it needs on the card.
    fn film_moment(
        &mut self,
        film: FilmId,
        n: i64,
        camera: Option<PlacementId>,
    ) -> Option<FilmMoment> {
        let mut is = self
            .drag
            .look(Arc::make_mut(&mut self.project), |project, _| {
                let frames = FilmFrames::of(project, film).ok()?;
                let mut kept = self.kept.borrow_mut();
                kept.evaluate_film_by(project, &frames, n, 0.0, camera)
            })?;
        // What is only a colour has no lights either, and has to stay that colour.
        self.ready(&mut is.at, is.scene.is_some());
        Some(is)
    }

    /// The same picture in ordinary memory, and what it shows. With a `camera`, which should
    /// come from [`crate::camera_of_shot`], the scene is seen by that one instead of the one of
    /// the shot. `None` outside of the film, and an error when the card fails on the way.
    pub fn picture_of_film(
        &mut self,
        frames: &FilmFrames,
        n: i64,
        camera: Option<PlacementId>,
        width: u32,
        height: u32,
    ) -> impl Future<Output = Result<Option<(Picture, FilmMoment)>, GpuError>> + use<> {
        let is = self
            .drag
            .look(Arc::make_mut(&mut self.project), |project, _| {
                let mut kept = self.kept.borrow_mut();
                kept.evaluate_frame(project, frames, n, camera)
            });
        let part = |engine: &mut Self, frame: &WholeFrame, part| {
            let project = Arc::make_mut(&mut engine.project);
            engine.drag.look(project, |project, _| {
                engine.kept.borrow_mut().evaluate_part(project, frame, part)
            })
        };
        self.picture_of_frame((&Who::Away, self.off.files), is, [width, height], &part)
    }

    /// The scene of that frame as a plan: all of it from above, or from `view`. Every kind of
    /// thing has one color then.
    pub fn plan_of_film(
        &mut self,
        frames: &FilmFrames,
        n: i64,
        view: Option<View>,
        (width, height): (u32, u32),
    ) -> impl Future<Output = Result<Option<(Picture, FilmMoment)>, GpuError>> + use<> {
        let project = &self.project;
        let is = self
            .kept
            .borrow_mut()
            .evaluate_film(project, frames, n, 0.0);
        let coming = is.map(|mut is| {
            self.ready(&mut is.at, is.scene.is_some());
            let mut moment = is.at.moment.clone();
            if let Some(scene) = is.scene {
                let kept = &mut *self.kept.borrow_mut();
                let (kept, project) = kept.in_shot(&self.project, Some(is.shot));
                let aspect = f64::from(width) / f64::from(height);
                let view = view.unwrap_or_else(|| above(kept, project, scene, DOWN, aspect));
                if is.at.see_from(project, view) {
                    moment = is.at.plain(project, is.at.moment.camera);
                }
            }
            (self.picture_of(&moment, width, height), is)
        });
        async move {
            let Some((coming, is)) = coming else {
                return Ok(None);
            };
            Ok(Some((coming.await?.0, is)))
        }
    }

    /// The mean of so many pictures as that says, of which each shows another part of the frame.
    fn picture_of_frame(
        &mut self,
        (who, stack): (&Who, Stack),
        frame: Option<WholeFrame>,
        size: [u32; 2],
        part: &PartOf<'_>,
    ) -> impl Future<Output = Result<Option<(Picture, FilmMoment)>, GpuError>> + use<> {
        let begun = frame.map(|frame| {
            let mut one = self.begin_frame(who, stack, (frame, 0), size);
            self.draw_on(&mut one, part, u32::MAX);
            one
        });
        self.bring(begun)
    }

    /// Gives one that is whole. The card has all of the work when this returns.
    fn bring(
        &self,
        begun: Option<Begun>,
    ) -> impl Future<Output = Result<Option<(Picture, FilmMoment)>, GpuError>> + use<> {
        let coming = begun.map(|one| (self.gpu.bring(one.picture), one.frame.is));
        async move {
            let Some((coming, is)) = coming else {
                return Ok(None);
            };
            Ok(Some((coming.await?, is)))
        }
    }

    fn begin_frame(
        &mut self,
        who: &Who,
        stack: Stack,
        frame: (WholeFrame, i64),
        size: [u32; 2],
    ) -> Begun {
        self.begin_part(who, stack, frame, (size, size), Picture::FORMAT)
    }

    /// The same for a part of a picture that is so large as `whole` says.
    fn begin_part(
        &mut self,
        who: &Who,
        stack: Stack,
        (mut frame, n): (WholeFrame, i64),
        (size, whole): ([u32; 2], [u32; 2]),
        format: wgpu::TextureFormat,
    ) -> Begun {
        let is_scene = frame.is.scene.is_some();
        self.ready(&mut frame.is.at, is_scene);
        Begun {
            who: who.clone(),
            seen: self.levels_for(who, &frame.is.at.moment, whole),
            places: Places::new(stack.pictures),
            picture: self.gpu.begin(format, size),
            done: 0,
            cut: Cut::default(),
            is_photo: false,
            frame,
            stack,
            n,
            size,
        }
    }

    /// Draws at most so `many` more pictures of a frame.
    fn draw_on(&mut self, one: &mut Begun, part: &PartOf<'_>, many: u32) {
        let gpu = Rc::clone(&self.gpu);
        let Begun {
            who,
            frame,
            stack,
            seen,
            places,
            picture,
            done,
            cut,
            ..
        } = one;
        let (all, is_scene) = (stack.pictures, frame.is.scene.is_some());
        let first = *done;
        *done = first.saturating_add(many).min(all);
        // Others can have been drawn since.
        for (key, shape) in frame.is.at.all_shapes() {
            self.meshes.need(&self.gpu, *key, || shape.mesh());
        }
        gpu.go_on(picture, &mut |view| {
            for n in first..*done {
                let nth = (all > 1).then_some(Nth {
                    n,
                    shown: n + 1 == all,
                });
                let mut at = nth.and_then(|_| part(self, frame, [n, all]));
                if let Some(at) = &mut at {
                    self.ready_too(at, is_scene);
                }
                self.album.get_mut().on_card.see(seen.clone());
                let mut moment = at.map_or_else(|| frame.is.at.moment.clone(), |at| at.moment);
                places.light(&mut moment, n);
                if stack.how.blur > 0 {
                    places.look_through(&mut moment, n);
                }
                let is = (&moment, Marked::default(), nth);
                self.draw_away((stack.how, *cut), view, is);
            }
        });
        if *done == all {
            self.has_drawn(who);
        }
    }

    /// A small picture and its fingerprint. `None` when that is `known`, because then nothing
    /// about the picture is new, or when there is nothing to draw. It does not matter where in
    /// the film a shot stands or whether it is on. An error when the card fails on the way.
    pub fn small_picture(
        &mut self,
        of: Small,
        known: Option<u64>,
    ) -> impl Future<Output = Result<Option<(u64, Picture)>, GpuError>> + use<> {
        let coming = self.begin_small(of, known);
        async move {
            let Some((print, coming)) = coming else {
                return Ok(None);
            };
            Ok(Some((print, coming.await?.0)))
        }
    }

    fn begin_small(
        &mut self,
        of: Small,
        known: Option<u64>,
    ) -> Option<(u64, impl Future<Output = Drawn> + use<>)> {
        let look = |project: &Project, _: &[_]| match &of {
            Small::Shot(shot) => {
                let middle = |frames: i64| frames / 2;
                compare::frame_of(project, &mut self.kept.borrow_mut(), *shot, middle)
            }
            Small::Frame(shot, n, calc) => {
                let mut kept = self.kept.borrow_mut();
                let (size, mut at, is) = compare::frame_of(project, &mut kept, *shot, |_| *n)?;
                let ways = &mut at.moment.finish.ways;
                *ways = compare::with(*ways, *calc);
                Some((size, at, is))
            }
            Small::Camera(id, t, shot) => {
                let (t, shot) = (*t, *shot);
                let (scene, _) = project.placements.get(id)?;
                let film = shot.and_then(|shot| project.shots.get(&shot));
                let film = film.map(|(film, _)| *film).or(self.film);
                let films = &project.films;
                let size = film
                    .and_then(|film| films.get(&film))
                    .or(films.values().next());
                let size = size.map_or([16, 9], |film| film.size);
                let mut kept = self.kept.borrow_mut();
                let mut at = kept.evaluate_in_shot(project, shot, (*scene, t), Some(*id));
                at.moment.finish = finish_in(project, film, shot);
                Some((size, at, true))
            }
            Small::Entity(id) => {
                let there = project.entities.contains_key(id);
                there.then(|| ([1, 1], evaluate_entity(project, *id, 1.0), true))
            }
        };
        let is = self.drag.look(Arc::make_mut(&mut self.project), look);
        let (size, mut at, is_scene) = is?;
        let work = self.project.usual.work();
        let wide = match of {
            Small::Frame(..) => work.compare.wide,
            _ => work.small.wide,
        };
        let size = compare::so_wide(size, wide, self.gpu.largest_side());
        // It is asked for again when they are there.
        self.ready(&mut at, is_scene);
        self.pictures_for(&Who::Away, &at.moment, size)?;
        if !self.has_pictures(at.all_pictures()) {
            return None;
        }
        // What is compared looks as in a file.
        let quality = match of {
            Small::Frame(..) => self.off.files.how,
            _ => self.off.small,
        };
        // The moment is the same whether its pictures can be drawn or not.
        let Quality {
            samples,
            ways,
            within,
            shadows,
            soft,
            lamps,
            faint,
            blur,
            widest,
            streaks,
            longest,
        } = quality;
        let how = u64::from(samples - 1) << 48 | u64::from(blur) << 32 | u64::from(ways);
        let how = how | u64::from(streaks) << 16;
        let how = [within, shadows, soft, lamps, faint, widest, longest]
            .iter()
            .fold(how, |all, x| {
                (all ^ x.to_bits()).wrapping_mul(0x9e37_79b9_7f4a_7c15)
            });
        let print = at.moment.fingerprint(size) ^ self.not_drawn(at.all_pictures()) ^ how;
        (known != Some(print)).then(|| {
            (print, {
                let who = (&Who::Away, quality);
                self.picture_with(who, &at.moment, Marked::default(), size)
            })
        })
    }

    fn moment(&mut self, scene: SceneId, through: Through, time: Time) -> SceneMoment {
        let mut all = self
            .drag
            .look(Arc::make_mut(&mut self.project), |project, _| {
                let mut kept = self.kept.borrow_mut();
                kept.evaluate_in_shot(project, None, (scene, time), through.clone())
            });
        self.ready(&mut all, true);
        all
    }

    /// Gets what a moment needs onto the card, and puts the daylight into a scene. Takes away
    /// shapes that nothing needs any more. Asks for its pictures.
    fn ready(&mut self, all: &mut SceneMoment, is_scene: bool) {
        self.meshes.turn();
        self.ready_too(all, is_scene);
        if self.meshes.is_time_to_clear() {
            let there = shapes_in(&self.project);
            self.meshes.clear(|key| there.contains(&key));
        }
    }

    /// The same for one that is drawn together with the one before.
    fn ready_too(&mut self, all: &mut SceneMoment, is_scene: bool) {
        for (key, shape) in all.all_shapes() {
            self.meshes.need(&self.gpu, *key, || shape.mesh());
        }
        if is_scene {
            let shines = all.hour.as_ref().map(Hour::shines);
            let (is, plain) = (all.daylight.unwrap_or_default(), PlainDay::default());
            let sky = match (shines, &all.photo) {
                (Some(shines), _) => SkyIs::Hour(shines),
                (None, Some(photo)) => {
                    let album = self.album.get_mut();
                    let found = album.look(&self.gpu, &photo.light).found;
                    SkyIs::Photo(photo, found.and_then(|found| found.sun))
                }
                (None, None) => SkyIs::Day(all.plain.as_ref().unwrap_or(&plain)),
            };
            daylight(&mut all.moment, is, all.moon, sky);
            // The light stays, so that what is put in front of a color is not black.
            if let Some(sky) = all.sky {
                all.moment.background = Behind::Screen(sky);
            }
        }
        // Whoever knows better says so right before drawing.
        self.album.get_mut().on_card.see(Levels::new());
        self.has_pictures(all.all_pictures());
    }

    /// Gets a shape onto the card, for all moments that name its key. Does nothing and gives
    /// `false` when the key is taken: a shape that changed needs a new one.
    pub fn put_mesh(&mut self, key: MeshKey, mesh: &Mesh) -> bool {
        self.meshes.put(&self.gpu, key, mesh)
    }

    /// Draws other pictures of moments. What takes long to get ready is there only once.
    fn drawing(&self) -> Drawing {
        let one = self.views.any().or(self.away.as_ref());
        one.map_or_else(|| Drawing::new(&self.gpu), |one| one.another(&self.gpu))
    }

    /// Waits until the card can draw every surface as it should be. A picture that is kept is
    /// asked for after that: until then what is not ready is drawn in a simple way. Outside of a
    /// browser that never takes any time.
    pub fn settled(&mut self) -> impl Future<Output = ()> + use<> {
        let away = self.away.take().unwrap_or_else(|| self.drawing());
        self.away.insert(away).scene.settled()
    }

    /// The picture of `moment` in ordinary memory, and what was left out of it, or an error when
    /// the card fails on the way. The card has all of the work when this returns: whoever waits
    /// for the picture does not keep the engine from anybody. So it is with all of them here.
    pub fn picture_of(
        &mut self,
        moment: &Moment,
        width: u32,
        height: u32,
    ) -> impl Future<Output = Drawn> + use<> {
        let who = (&Who::Away, self.off.files.how);
        self.picture_with(who, moment, Marked::default(), [width, height])
    }

    /// The same for somebody, with a line around what has these numbers.
    fn picture_with(
        &mut self,
        (who, quality): (&Who, Quality),
        moment: &Moment,
        marked: Marked,
        [width, height]: [u32; 2],
    ) -> impl Future<Output = Drawn> + use<> {
        let levels = self.levels_seen(who, moment, [width, height]);
        self.album.get_mut().on_card.see(levels);
        let gpu = Rc::clone(&self.gpu);
        let mut skipped = Skipped::default();
        let picture = gpu.picture(width, height, |view| {
            skipped = self.draw_away((quality, Cut::default()), view, (moment, marked, None));
        });
        async move { Ok((picture.await?, skipped)) }
    }

    /// From which levels on somebody draws the pictures of a moment, who then needs them no more.
    fn levels_seen(&self, who: &Who, moment: &Moment, size: [u32; 2]) -> Levels {
        let levels = self.levels_for(who, moment, size);
        self.has_drawn(who);
        levels
    }

    /// The same, and they stay until [`Engine::has_drawn`].
    fn levels_for(&self, who: &Who, moment: &Moment, size: [u32; 2]) -> Levels {
        let is_there = self.pictures_for(who, moment, size);
        let album = self.album.borrow();
        let levels = is_there.or_else(|| album.room.gets(who).cloned());
        levels.unwrap_or_default()
    }

    /// Nothing of what it needed has to stay. The card has the work.
    fn has_drawn(&self, who: &Who) {
        let mut album = self.album.borrow_mut();
        album.room.ask(who, Needs::default(), 0);
    }

    /// Most of what the screen is drawn with is good for this too. To get it ready once more would
    /// hold up a film that begins to play.
    fn draw_away(
        &mut self,
        (quality, cut): (Quality, Cut),
        view: &wgpu::TextureView,
        is: (&Moment, Marked, Option<Nth>),
    ) -> Skipped {
        // It is not where the mean of that one is any more.
        self.begun = None;
        let away = self.away.take().unwrap_or_else(|| self.drawing());
        let drawing = self.away.insert(away);
        drawing.scene.set_quality(quality);
        drawing.scene.set_part(cut.part);
        drawing.scene.set_open(cut.is_open);
        drawing.finishing.set_open(cut.is_open);
        let pictures = &self.album.borrow().on_card;
        let skipped = drawing.draw(&self.gpu, view, is, &self.meshes, pictures);
        // Nobody else knows of that.
        drawing.scene.set_part(None);
        drawing.scene.set_open(false);
        drawing.finishing.set_open(false);
        skipped
    }
}

fn line_at(time: Time) -> f32 {
    time.phase(SWEEP) as f32
}

/// The size itself, or the biggest one of the same shape with no side longer than `most`.
fn fitting(size: [u32; 2], most: u32) -> Option<[u32; 2]> {
    let longer = u64::from(size[0].max(size[1]).max(most));
    let side = |side: u32| (u64::from(side) * u64::from(most) / longer).max(1) as u32;
    (!size.contains(&0)).then(|| size.map(side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_never_gets_a_size_the_card_cannot_take() {
        assert_eq!(fitting([0, 5], 8192), None);
        assert_eq!(fitting([5, 0], 8192), None);
        assert_eq!(fitting([1920, 1080], 8192), Some([1920, 1080]));
        assert_eq!(fitting([16384, 8192], 8192), Some([8192, 4096]));
        assert_eq!(fitting([1, u32::MAX], 8192), Some([1, 8192]));
    }
}
