use kino_commands::History;
use kino_document::{Files, FilmId, PlacementId, Project, Remark, SceneId};
use kino_evaluate::{
    FilmFrames, FilmMoment, SceneMoment, Shape, evaluate_film, evaluate_scene, scene_of,
};
use kino_frame::{MeshKey, Moment};
use kino_gpu::{Gpu, GpuError, Picture, Screen, wgpu};
use kino_math::{FLICKS_PER_SECOND, Time};
use kino_mesh::{Mesh, ball, block, plane};
use kino_render::{Meshes, ScenePass, Skipped, TestCard};
use kino_session::Drag;

use crate::answer::answer;
use crate::ask::{LeftOut, ask};
use crate::film::shown;
use crate::outline::outline;
use crate::sample::daylight;

/// How long the line on the test card takes from left to right.
const SWEEP: Time = Time::from_flicks(10 * FLICKS_PER_SECOND);

/// One open project and the card it is drawn with.
pub struct Engine {
    project: Project,
    history: History,
    drag: Drag,
    remarks: Vec<Remark>,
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
            project: Project::default(),
            history: History::default(),
            drag: Drag::default(),
            remarks: Vec::new(),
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
            project: Project::default(),
            history: History::default(),
            drag: Drag::default(),
            remarks: Vec::new(),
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
        (self.project, self.remarks) = Project::open(files)?;
        self.history = History::default();
        self.drag = Drag::default();
        Ok(())
    }

    /// Runs a command on the open project. The command and the answer are JSON: see
    /// `kino_commands::Envelope`, `kino_session::Drag` and `answer.rs`.
    pub fn run(&mut self, command: &str) -> String {
        answer(
            &mut self.project,
            &mut self.history,
            &mut self.drag,
            command,
        )
    }

    /// Answers a question about the open project as it looks now, which stays as it is. Both
    /// are JSON: see `ask.rs`.
    pub fn ask(&mut self, question: &str) -> String {
        self.drag.look(&mut self.project, |project, _| {
            ask(project, &self.history, question)
        })
    }

    /// The names of what is in the open project, as JSON: see `outline.rs`.
    #[must_use]
    pub fn outline(&self) -> String {
        outline(&self.project, &self.remarks)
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

    /// Shows a scene of the open project at `time`, as the placement `camera` sees it, and says
    /// what could not be calculated. Does nothing without a screen.
    ///
    /// # Errors
    /// When the screen is gone for good.
    pub fn show_scene(
        &mut self,
        scene: SceneId,
        camera: Option<PlacementId>,
        time: Time,
    ) -> Result<LeftOut, GpuError> {
        let (moment, left_out) = self.moment(scene, camera, time);
        self.show_frame(&moment)?;
        Ok(left_out)
    }

    /// The same picture in ordinary memory.
    ///
    /// # Errors
    /// When the card fails on the way.
    pub async fn picture_of_scene(
        &mut self,
        scene: SceneId,
        camera: Option<PlacementId>,
        time: Time,
        width: u32,
        height: u32,
    ) -> Result<(Picture, LeftOut), GpuError> {
        let (moment, left_out) = self.moment(scene, camera, time);
        let (picture, _) = self.picture_of(&moment, width, height).await?;
        Ok((picture, left_out))
    }

    /// Shows the frame `n` of a film and says what that is, as JSON: see `film.rs`. Outside of
    /// the film it shows nothing and says `null`. Does nothing without a screen.
    ///
    /// # Errors
    /// When the screen is gone for good.
    pub fn show_film(&mut self, film: FilmId, n: i64) -> Result<String, GpuError> {
        let mut is = self.drag.look(&mut self.project, |project, _| {
            let frames = FilmFrames::of(project, film).ok()?;
            evaluate_film(project, &frames, n, 0.0)
        });
        if let Some(is) = &mut is {
            // What is only a colour has no lights either, and has to stay that colour.
            self.ready(&mut is.at, is.scene.is_some());
            self.show_frame(&is.at.moment)?;
        }
        Ok(shown(is.as_ref()))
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
        let is = self.drag.look(&mut self.project, |project, _| {
            let mut is = evaluate_film(project, frames, n, 0.0)?;
            let scene = scene_of(project, &project.shots.get(&is.shot)?.1);
            if let (Some(_), Some(scene)) = (camera, scene) {
                is.at = evaluate_scene(project, scene, camera, is.t);
                (is.scene, is.nothing) = (Some(scene), None);
            }
            Some(is)
        });
        let Some(mut is) = is else { return Ok(None) };
        self.ready(&mut is.at, is.scene.is_some());
        let (picture, _) = self.picture_of(&is.at.moment, width, height).await?;
        Ok(Some((picture, is)))
    }

    fn moment(
        &mut self,
        scene: SceneId,
        camera: Option<PlacementId>,
        time: Time,
    ) -> (Moment, LeftOut) {
        let mut all = self.drag.look(&mut self.project, |project, _| {
            evaluate_scene(project, scene, camera, time)
        });
        self.ready(&mut all, true);
        (all.moment, all.left_out)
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
