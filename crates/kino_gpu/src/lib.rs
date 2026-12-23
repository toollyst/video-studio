//! Opening the graphics card and reading pictures back from it.
//!
//! This is the only crate that names `wgpu`. Others reach it through here, so a new
//! version is taken in one place.

mod picture;

use std::fmt;

pub use picture::Picture;
pub use wgpu;

/// An open graphics card.
pub struct Gpu {
    adapter: wgpu::Adapter,
    /// Makes things on the card.
    pub device: wgpu::Device,
    /// Sends work to the card.
    pub queue: wgpu::Queue,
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
        Ok(Self {
            adapter,
            device,
            queue,
        })
    }

    /// The name of the card, for problem reports. Browsers often leave it empty.
    #[must_use]
    pub fn card_name(&self) -> String {
        self.adapter.get_info().name
    }
}

fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle())
}

/// A place on screen that pictures are shown on.
pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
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
        Ok(Self { surface, config })
    }

    /// How a point of the picture is stored.
    #[must_use]
    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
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
