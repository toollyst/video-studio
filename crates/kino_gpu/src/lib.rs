//! Opening the graphics card and reading pictures back from it.
//!
//! This is the only crate that names `wgpu`. Others reach it through here, so a new
//! version is taken in one place.

mod later;
mod picture;

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use later::Later;
pub use picture::Picture;
pub use wgpu;

/// An open graphics card.
pub struct Gpu {
    adapter: wgpu::Adapter,
    /// Makes things on the card.
    pub device: wgpu::Device,
    /// Sends work to the card.
    pub queue: wgpu::Queue,
    lost: Later<String>,
}

impl Gpu {
    /// Opens the best card there is, for pictures that never reach a screen.
    ///
    /// # Errors
    /// When there is no card this system can use.
    pub async fn open() -> Result<Self, GpuError> {
        Self::open_for(&instance(), None).await
    }

    /// Opens the card that can show pictures on `target`, and the screen on it.
    ///
    /// # Errors
    /// When there is no card this system can use, or it cannot show pictures there.
    pub async fn open_with_screen(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<(Self, Screen), GpuError> {
        let instance = instance();
        let surface = instance
            .create_surface(target)
            .map_err(|e| GpuError::NoScreen(e.to_string()))?;
        let gpu = Self::open_for(&instance, Some(&surface)).await?;
        let screen = Screen::new(&gpu, surface, width, height)?;
        Ok((gpu, screen))
    }

    async fn open_for(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'static>>,
    ) -> Result<Self, GpuError> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: surface,
                ..Default::default()
            })
            .await
            .map_err(|e| GpuError::NoCard(e.to_string()))?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("kopfkino"),
                ..Default::default()
            })
            .await
            .map_err(|e| GpuError::NoCard(e.to_string()))?;
        let lost = Later::new();
        let theirs = lost.clone();
        device.set_device_lost_callback(move |_, why| theirs.tell(why));
        Ok(Self {
            adapter,
            device,
            queue,
            lost,
        })
    }

    /// Waits until the card is gone and gives the reason: a driver update, a crash, a laptop
    /// that switched cards. After that everything still seems to work, but nothing is drawn.
    /// Only one can wait.
    pub fn lost(&self) -> impl Future<Output = String> + use<> {
        let lost = self.lost.clone();
        async move { lost.told().await }
    }

    /// The name of the card, for problem reports. Browsers often leave it empty.
    #[must_use]
    pub fn card_name(&self) -> String {
        self.adapter.get_info().name
    }

    /// How many points a picture can have on its longer side.
    #[must_use]
    pub fn largest_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }
}

fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle())
}

/// A place on screen that pictures are shown on.
pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    unfinished: Arc<AtomicU32>,
}

impl Screen {
    fn new(
        gpu: &Gpu,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
    ) -> Result<Self, GpuError> {
        let mut config = surface
            .get_default_config(&gpu.adapter, width.max(1), height.max(1))
            .ok_or_else(|| GpuError::NoScreen("the card cannot draw here".into()))?;
        config.format = config.format.remove_srgb_suffix();
        surface.configure(&gpu.device, &config);
        Ok(Self {
            surface,
            config,
            unfinished: Arc::default(),
        })
    }

    /// How a point of the picture is stored.
    #[must_use]
    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    /// How many points it has now.
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    /// Gives it another size, from 1 to [`Gpu::largest_side`] on each side. It is empty until
    /// the next picture.
    pub fn resize(&mut self, gpu: &Gpu, [width, height]: [u32; 2]) {
        (self.config.width, self.config.height) = (width, height);
        self.surface.configure(&gpu.device, &self.config);
    }

    /// How many of the pictures that were shown the card has not finished yet. Whoever draws
    /// faster than the card can keep up with is seen later and later.
    #[must_use]
    pub fn unfinished(&self, gpu: &Gpu) -> u32 {
        // A browser tells by itself what is finished. Everywhere else somebody has to ask. When
        // that fails the card is lost, and that is told in another way.
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        self.unfinished.load(Ordering::Relaxed)
    }

    /// Shows what `draw` draws. Skips this once when the screen is not ready for a picture.
    ///
    /// # Errors
    /// When the screen is gone for good.
    pub fn show(
        &mut self,
        gpu: &Gpu,
        draw: impl FnOnce(&wgpu::TextureView),
    ) -> Result<(), GpuError> {
        use wgpu::CurrentSurfaceTexture as Next;
        let texture = match self.surface.get_current_texture() {
            Next::Success(texture) | Next::Suboptimal(texture) => texture,
            Next::Timeout | Next::Occluded => return Ok(()),
            Next::Outdated => {
                self.surface.configure(&gpu.device, &self.config);
                return Ok(());
            }
            other => return Err(GpuError::NoScreen(format!("{other:?}"))),
        };
        draw(&texture.texture.create_view(&Default::default()));
        self.unfinished.fetch_add(1, Ordering::Relaxed);
        let unfinished = Arc::clone(&self.unfinished);
        gpu.queue.on_submitted_work_done(move || {
            unfinished.fetch_sub(1, Ordering::Relaxed);
        });
        gpu.queue.present(texture);
        Ok(())
    }
}

/// What went wrong with the graphics card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GpuError {
    /// There is no card this system can use.
    NoCard(String),
    /// The card cannot show pictures there.
    NoScreen(String),
    /// The picture could not be brought back from the card.
    NotReadBack(String),
}

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCard(why) => write!(f, "no usable graphics card: {why}"),
            Self::NoScreen(why) => write!(f, "the graphics card cannot show pictures here: {why}"),
            Self::NotReadBack(why) => {
                write!(f, "the picture did not come back from the card: {why}")
            }
        }
    }
}

impl std::error::Error for GpuError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Option<Gpu> {
        match pollster::block_on(Gpu::open()) {
            Ok(gpu) => Some(gpu),
            Err(_) if std::env::var_os("KINO_GPU").is_none() => None,
            Err(e) => panic!("{e}"),
        }
    }

    #[test]
    fn what_the_card_cannot_do_is_an_error_and_the_next_picture_is_fine() {
        let Some(gpu) = open() else { return };
        let too_wide = gpu.largest_side() + 1;
        let picture = |width| pollster::block_on(gpu.picture(width, 1, |_| {}));
        assert!(matches!(picture(too_wide), Err(GpuError::NotReadBack(_))));
        assert_eq!(picture(1).unwrap().rgba.len(), 4);
    }

    #[test]
    fn whoever_waits_hears_that_the_card_is_gone() {
        let Some(gpu) = open() else { return };
        let lost = gpu.lost();
        gpu.device.destroy();
        let _ = gpu.device.poll(wgpu::PollType::Poll);
        pollster::block_on(lost);
    }
}
