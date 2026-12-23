use kino_document::{Files, Project, Remark};
use kino_gpu::{Gpu, GpuError, Picture, Screen, wgpu};
use kino_math::{FLICKS_PER_SECOND, Time};
use kino_render::TestCard;

use crate::outline::outline;

/// How long the line on the test card takes from left to right.
const SWEEP: Time = Time::from_flicks(10 * FLICKS_PER_SECOND);

/// One open project and the card it is drawn with.
pub struct Engine {
    project: Project,
    remarks: Vec<Remark>,
    gpu: Gpu,
    screen: Option<(Screen, TestCard)>,
}

impl Engine {
    /// An engine that makes pictures without showing them.
    ///
    /// # Errors
    /// When there is no card this system can use.
    pub async fn without_screen() -> Result<Self, GpuError> {
        Ok(Self {
            project: Project::default(),
            remarks: Vec::new(),
            gpu: Gpu::open().await?,
            screen: None,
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
        let card = TestCard::new(&gpu, screen.format());
        Ok(Self {
            project: Project::default(),
            remarks: Vec::new(),
            gpu,
            screen: Some((screen, card)),
        })
    }

    /// Replaces the open project with the one in `files`. Keeps the old one when that fails.
    ///
    /// # Errors
    /// When the files are not a project this version can read.
    pub fn open(&mut self, files: &Files) -> Result<(), Remark> {
        (self.project, self.remarks) = Project::open(files)?;
        Ok(())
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
        let Some((screen, card)) = &mut self.screen else {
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
}

fn line_at(time: Time) -> f32 {
    time.phase(SWEEP) as f32
}
