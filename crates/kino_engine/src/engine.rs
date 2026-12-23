use kino_commands::History;
use kino_document::{Files, Project, Remark};
use kino_frame::{MeshKey, Moment};
use kino_gpu::{Gpu, GpuError, Picture, Screen, wgpu};
use kino_math::{FLICKS_PER_SECOND, Time};
use kino_mesh::Mesh;
use kino_render::{Meshes, ScenePass, Skipped, TestCard};

use crate::answer::answer;
use crate::outline::outline;

/// How long the line on the test card takes from left to right.
const SWEEP: Time = Time::from_flicks(10 * FLICKS_PER_SECOND);

/// One open project and the card it is drawn with.
pub struct Engine {
    project: Project,
    history: History,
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
        Ok(())
    }

    /// Runs a command on the open project. The command and the answer are JSON: see
    /// `kino_commands::Envelope` and `answer.rs`.
    pub fn run(&mut self, command: &str) -> String {
        answer(&mut self.project, &mut self.history, command)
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

fn line_at(time: Time) -> f32 {
    time.phase(SWEEP) as f32
}
