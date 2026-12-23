use std::sync::Arc;

use kino_commands::History;
use kino_document::{Files, FilmId, PlacementId, Project, Remark, SceneId, ShotId};
use kino_evaluate::{
    FilmFrames, FilmMoment, SceneMoment, Shape, Through, evaluate_film, evaluate_scene,
    evaluate_shot, scene_of,
};
use kino_frame::{MeshKey, Moment};
use kino_gpu::{Gpu, GpuError, Picture, Screen, wgpu};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};
use kino_mesh::{Mesh, ball, block, plane};
use kino_render::{Meshes, ScenePass, Skipped, TestCard};
use kino_session::{Drag, Play};
use kino_store::{Kind, Memory, Store, Trouble, Write};

use crate::answer::{answer, files_as_text, line};
use crate::ask::{Around, LeftOut, ask};
use crate::film::{seen, shown};
use crate::sample::daylight;

#[cfg(test)]
mod answer_tests;
pub mod export;
pub mod play;

/// How long the line on the test card takes from left to right.
const SWEEP: Time = Time::from_flicks(10 * FLICKS_PER_SECOND);

/// How wide the small picture of a shot is.
const SMALL: u32 = 160;

/// One open project and the card it is drawn with.
pub struct Engine {
    /// Copied when it changes while a film of it is being exported, and otherwise never.
    project: Arc<Project>,
    history: History,
    drag: Drag,
    play: Play,
    remarks: Vec<Remark>,
    /// Where it is kept, when it was opened for that.
    store: Option<Store<Memory>>,
    gpu: Gpu,
    screen: Option<OnScreen>,
    meshes: Meshes,
    /// Draws the pictures that never reach the screen.
    away: Option<ScenePass>,
}

struct OnScreen {
    screen: Screen,
    card: TestCard,
    scene: ScenePass,
}

impl Engine {
    /// An engine that makes pictures without showing them.
    ///
    /// # Errors
    /// When there is no card this system can use.
    pub async fn without_screen() -> Result<Self, GpuError> {
        Ok(Self {
            project: Arc::default(),
            history: History::default(),
            drag: Drag::default(),
            play: Play::default(),
            remarks: Vec::new(),
            store: None,
            gpu: Gpu::open().await?,
            screen: None,
            meshes: Meshes::default(),
            away: None,
        })
    }

    /// An engine that shows its pictures on `target`.
    ///
    /// # Errors
    /// When there is no card this system can use, or it cannot show pictures there.
    pub async fn on_screen(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self, GpuError> {
        let (gpu, screen) = Gpu::open_with_screen(target, width, height).await?;
        let on_screen = OnScreen {
            card: TestCard::new(&gpu, screen.format()),
            scene: ScenePass::new(&gpu, screen.format()),
            screen,
        };
        Ok(Self {
            project: Arc::default(),
            history: History::default(),
            drag: Drag::default(),
            play: Play::default(),
            remarks: Vec::new(),
            store: None,
            gpu,
            screen: Some(on_screen),
            meshes: Meshes::default(),
            away: None,
        })
    }

    /// Replaces the open project with the one in `files`. Keeps the old one when that fails.
    ///
    /// # Errors
    /// When the files are not a project this version can read.
    pub fn open(&mut self, files: &Files) -> Result<(), Remark> {
        let (project, remarks) = Project::open(files)?;
        (self.project, self.remarks) = (Arc::new(project), remarks);
        self.history = History::default();
        self.drag = Drag::default();
        self.play = Play::default();
        self.store = None;
        Ok(())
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
        let mut new = Project::default();
        new.settings.name = "Untitled".into();
        let open = self.project.to_files();
        let empty = open == Project::default().to_files() || open == new.to_files();
        let moves = take && (self.history.last() > 0 || !empty);
        let new = if moves { &self.project } else { &new };
        let (mut store, found) = Store::open(Memory::new(files), new)?;
        if found.kind != Kind::Project && moves {
            store.begin(Arc::make_mut(&mut self.project), &mut self.history)?;
        } else if take && self.touched() && !lose {
            return Ok(false);
        } else {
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
        self.store = Some(store);
        Ok(true)
    }

    /// Runs a command on the open project. The command and the answer are JSON: see
    /// `kino_commands::Envelope`, `kino_session::Drag` and `answer.rs`.
    pub fn run(&mut self, command: &str) -> String {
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
        answer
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
    }

    /// What has to be done to the real folder, in this order. Each has to be on the disk before
    /// the next one begins.
    pub fn take_writes(&mut self) -> Vec<Write> {
        let store = self.store.as_mut();
        store.map_or_else(Vec::new, |store| store.disk().take_writes())
    }

    /// Answers a question about the open project as it looks now, which stays as it is. Both
    /// are JSON: see `ask.rs`.
    pub fn ask(&mut self, question: &str) -> String {
        let around = Around {
            history: &self.history,
            remarks: &self.remarks,
            card: &|| (self.gpu.card_name(), self.gpu.largest_side()),
            play: &self.play,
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

    /// How many points a picture can have on its longer side.
    #[must_use]
    pub fn largest_side(&self) -> u32 {
        self.gpu.largest_side()
    }

    /// Waits until the graphics card is gone and gives the reason. The engine has to be
    /// started again then. Only one can wait.
    pub fn card_lost(&self) -> impl Future<Output = String> + use<> {
        self.gpu.lost()
    }

    /// Gives the screen another size and says what it is then. A size that is too big for the
    /// card becomes smaller in the same shape, and one without any points changes nothing. The
    /// screen is empty until the next picture. Without a screen this is `[0, 0]`.
    pub fn resize(&mut self, width: u32, height: u32) -> [u32; 2] {
        let Some(OnScreen { screen, .. }) = &mut self.screen else {
            return [0, 0];
        };
        match fitting([width, height], self.gpu.largest_side()) {
            Some(size) if size != screen.size() => screen.resize(&self.gpu, size),
            _ => {}
        }
        screen.size()
    }

    /// The width of what is on screen divided by its height.
    fn aspect(&self) -> f64 {
        let size = self.screen.as_ref().map_or([16, 9], |it| it.screen.size());
        f64::from(size[0]) / f64::from(size[1])
    }

    /// Shows the picture at `time`. Does nothing without a screen.
    ///
    /// # Errors
    /// When the screen is gone for good.
    pub fn show(&mut self, time: Time) -> Result<(), GpuError> {
        let Some(OnScreen { screen, card, .. }) = &mut self.screen else {
            return Ok(());
        };
        screen.show(&self.gpu, |view| card.draw(&self.gpu, view, line_at(time)))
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

    /// Shows a scene of the open project at `time`, seen through a placement or a view, and says
    /// what that is, as JSON: see `film.rs`. Does nothing without a screen.
    ///
    /// # Errors
    /// When the screen is gone for good.
    pub fn show_scene(
        &mut self,
        scene: SceneId,
        through: impl Into<Through>,
        time: Time,
    ) -> Result<String, GpuError> {
        let all = self.moment(scene, through.into(), time);
        self.show_frame(&all.moment)?;
        Ok(seen(&all, self.aspect()))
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
    /// the film it shows nothing and says `null`. Does nothing without a screen.
    ///
    /// # Errors
    /// When the screen is gone for good.
    pub fn show_film(&mut self, film: FilmId, n: i64) -> Result<String, GpuError> {
        let is = self.film_moment(film, n);
        if let Some(is) = &is {
            self.show_frame(&is.at.moment)?;
        }
        Ok(line(&shown(is.as_ref(), self.aspect())))
    }

    /// The frame `n` of a film, with everything it needs on the card.
    fn film_moment(&mut self, film: FilmId, n: i64) -> Option<FilmMoment> {
        let mut is = self
            .drag
            .look(Arc::make_mut(&mut self.project), |project, _| {
                let frames = FilmFrames::of(project, film).ok()?;
                evaluate_film(project, &frames, n, 0.0)
            })?;
        // What is only a colour has no lights either, and has to stay that colour.
        self.ready(&mut is.at, is.scene.is_some());
        Some(is)
    }

    /// The same picture in ordinary memory, and what it shows. With a `camera`, which should
    /// come from [`crate::camera_of_shot`], the scene is seen by that one instead of the one of
    /// the shot. `None` outside of the film.
    ///
    /// # Errors
    /// When the card fails on the way.
    pub async fn picture_of_film(
        &mut self,
        frames: &FilmFrames,
        n: i64,
        camera: Option<PlacementId>,
        width: u32,
        height: u32,
    ) -> Result<Option<(Picture, FilmMoment)>, GpuError> {
        let is = self
            .drag
            .look(Arc::make_mut(&mut self.project), |project, _| {
                let mut is = evaluate_film(project, frames, n, 0.0)?;
                let scene = scene_of(project, &project.shots.get(&is.shot)?.1);
                if let (Some(_), Some(scene)) = (camera, scene) {
                    is.at = evaluate_scene(project, scene, camera, is.t);
                    (is.scene, is.nothing) = (Some(scene), None);
                }
                Some(is)
            });
        self.picture_of_moment(is, width, height).await
    }

    async fn picture_of_moment(
        &mut self,
        is: Option<FilmMoment>,
        width: u32,
        height: u32,
    ) -> Result<Option<(Picture, FilmMoment)>, GpuError> {
        let Some(mut is) = is else { return Ok(None) };
        self.ready(&mut is.at, is.scene.is_some());
        let (picture, _) = self.picture_of(&is.at.moment, width, height).await?;
        Ok(Some((picture, is)))
    }

    /// The frame in the middle of a shot as a small picture, and its fingerprint. `None` when
    /// that is `known`, because then nothing about the picture is new, or when there is nothing
    /// to draw. It does not matter where in the film the shot stands or whether it is on.
    ///
    /// # Errors
    /// When the card fails on the way.
    pub async fn shot_picture(
        &mut self,
        shot: ShotId,
        known: Option<u64>,
    ) -> Result<Option<(u64, Picture)>, GpuError> {
        let is = self
            .drag
            .look(Arc::make_mut(&mut self.project), |project, _| {
                let (film, of) = project.shots.get(&shot)?;
                let film = project.films.get(film)?;
                let rate = FrameRate::new(film.fps[0], film.fps[1])?;
                let middle = rate.frame_at(of.length) / 2;
                Some((film.size, evaluate_shot(project, shot, rate, middle, 0.0)?))
            });
        let Some(([width, height], mut is)) = is else {
            return Ok(None);
        };
        let (width, height) = (u64::from(width.max(1)), u64::from(height));
        let height = (u64::from(SMALL) * height + width / 2) / width;
        let height = u32::try_from(height.max(1)).unwrap_or(u32::MAX);
        let size = fitting([SMALL, height], self.gpu.largest_side()).unwrap_or([1, 1]);
        self.ready(&mut is.at, is.scene.is_some());
        let print = is.at.moment.fingerprint(size);
        if known == Some(print) {
            return Ok(None);
        }
        let (picture, _) = self.picture_of(&is.at.moment, size[0], size[1]).await?;
        Ok(Some((print, picture)))
    }

    fn moment(&mut self, scene: SceneId, through: Through, time: Time) -> SceneMoment {
        let mut all = self
            .drag
            .look(Arc::make_mut(&mut self.project), |project, _| {
                evaluate_scene(project, scene, through.clone(), time)
            });
        self.ready(&mut all, true);
        all
    }

    /// Gets what a moment needs onto the card, and puts the daylight into a scene.
    fn ready(&mut self, all: &mut SceneMoment, is_scene: bool) {
        for (key, shape) in &all.shapes {
            if !self.meshes.has(*key) {
                self.put_mesh(*key, &mesh(*shape));
            }
        }
        if is_scene {
            daylight(&mut all.moment);
            // The light stays, so that what is put in front of a color is not black.
            all.moment.background = all.sky.unwrap_or(all.moment.background);
        }
    }

    /// Gets a shape onto the card, for all moments that name its key. Does nothing and gives
    /// `false` when the key is taken: a shape that changed needs a new one.
    pub fn put_mesh(&mut self, key: MeshKey, mesh: &Mesh) -> bool {
        self.meshes.put(&self.gpu, key, mesh)
    }

    /// Shows `moment` and says what was left out of it. Does nothing without a screen.
    ///
    /// # Errors
    /// When the screen is gone for good.
    pub fn show_frame(&mut self, moment: &Moment) -> Result<Skipped, GpuError> {
        let mut skipped = Skipped::default();
        if let Some(OnScreen { screen, scene, .. }) = &mut self.screen {
            screen.show(&self.gpu, |view| {
                skipped = scene.draw(&self.gpu, view, moment, &self.meshes);
            })?;
        }
        Ok(skipped)
    }

    /// The picture of `moment` in ordinary memory, and what was left out of it.
    ///
    /// # Errors
    /// When the card fails on the way.
    pub async fn picture_of(
        &mut self,
        moment: &Moment,
        width: u32,
        height: u32,
    ) -> Result<(Picture, Skipped), GpuError> {
        let scene = self
            .away
            .get_or_insert_with(|| ScenePass::new(&self.gpu, Picture::FORMAT));
        let mut skipped = Skipped::default();
        let picture = self.gpu.picture(width, height, |view| {
            skipped = scene.draw(&self.gpu, view, moment, &self.meshes);
        });
        Ok((picture.await?, skipped))
    }
}

fn mesh(shape: Shape) -> Mesh {
    match shape {
        Shape::Block(size) => block(size.map(|x| x as f32)),
        Shape::Ball(radius) => ball(radius as f32, 64, 32),
        Shape::Plane(size) => plane(size.map(|x| x as f32)),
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
