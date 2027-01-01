//! Opening the graphics card and reading pictures back from it.
//!
//! This is the only crate that names `wgpu`. Others reach it through here, so a new
//! version is taken in one place.

mod later;
mod passes;
mod picture;
mod trouble;

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use later::Later;
use passes::Passes;
pub use passes::{Pass, Timed};
pub use picture::{Begun, Coming, Picture, Points};
use trouble::Trouble;
pub use wgpu;

/// An open graphics card.
pub struct Gpu {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    /// Makes things on the card.
    pub device: wgpu::Device,
    /// Sends work to the card.
    pub queue: wgpu::Queue,
    lost: Later<String>,
    trouble: Trouble,
    passes: Passes,
}

impl Gpu {
    /// Opens the best card there is. It can have any number of screens, see [`Gpu::screen`].
    ///
    /// # Errors
    /// When there is no card this system can use.
    pub async fn open() -> Result<Self, GpuError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        // Every time from the beginning, because what a card said before it refused counts no more.
        let open = async || {
            let adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    ..Default::default()
                })
                .await
                .map_err(|e| Refused::Never(e.to_string()))?;
            let opened = adapter
                .request_device(&wgpu::DeviceDescriptor {
                    label: Some("kopfkino"),
                    // To say how long something takes, and to add up many pictures without an
                    // error. Not every card can.
                    required_features: adapter.features()
                        & (wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::FLOAT32_BLENDABLE),
                    ..Default::default()
                })
                .await
                .map_err(|e| Refused::Now(e.to_string()))?;
            Ok((adapter, opened))
        };
        let (adapter, (device, queue)) = patiently(open, WAITS).await.map_err(GpuError::NoCard)?;
        let lost = Later::new();
        let (theirs, trouble) = (lost.clone(), Trouble::default());
        let gone = trouble.listen(&device);
        device.set_device_lost_callback(move |_, why| {
            gone(&why);
            theirs.tell(why);
        });
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            lost,
            trouble,
            passes: Passes::default(),
        })
    }

    /// Another place on screen to show pictures on.
    ///
    /// # Errors
    /// When the card cannot show pictures there.
    pub fn screen(
        &self,
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        [width, height]: [u32; 2],
    ) -> Result<Screen, GpuError> {
        let surface = self.instance.create_surface(target);
        let surface = surface.map_err(|e| GpuError::NoScreen(e.to_string()))?;
        let mut config = surface
            .get_default_config(&self.adapter, width.max(1), height.max(1))
            .ok_or_else(|| GpuError::NoScreen("the card cannot draw here".into()))?;
        config.format = config.format.remove_srgb_suffix();
        surface.configure(&self.device, &config);
        Ok(Screen {
            surface,
            config,
            unfinished: Arc::default(),
        })
    }

    /// Waits until the card is gone and gives the reason: a driver update, a crash, a laptop
    /// that switched cards. After that everything still seems to work, but nothing is drawn.
    /// Only one can wait.
    pub fn lost(&self) -> impl Future<Output = String> + use<> {
        let lost = self.lost.clone();
        async move { lost.told().await }
    }

    /// Waits until the card has finished everything that it was given so far. Outside of a
    /// browser that never takes any time: nobody needs it there.
    pub fn finished(&self) -> impl Future<Output = ()> + use<> {
        let finished = Later::new();
        if cfg!(target_family = "wasm") {
            let theirs = finished.clone();
            self.queue.on_submitted_work_done(move || theirs.tell(()));
        } else {
            finished.tell(());
        }
        async move { finished.told().await }
    }

    /// Why the card is gone, if it is. A browser says so a little later, to who waits.
    #[must_use]
    pub fn why_lost(&self) -> Option<String> {
        // When this fails the card is gone, and that is what is asked here.
        let _ = self.trouble.poll(&self.device, wgpu::PollType::Poll);
        self.trouble.why_lost()
    }

    /// The name of the card, for problem reports. Browsers often leave it empty.
    #[must_use]
    pub fn card_name(&self) -> String {
        self.adapter.get_info().name
    }

    /// Whether there is no real card, and the processor does all that one would do.
    #[must_use]
    pub fn is_software(&self) -> bool {
        self.adapter.get_info().device_type == wgpu::DeviceType::Cpu
    }

    /// How many points a picture can have on its longer side.
    #[must_use]
    pub fn largest_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }
}

/// Why no card was opened.
enum Refused {
    /// There is none.
    Never(String),
    /// There is one, and it can be another time.
    Now(String),
}

/// How long to wait before a card is asked again. When many programs open one at once it refuses
/// some of them for a moment. Nobody can wait in a browser.
const WAITS: [Duration; 2] = if cfg!(target_family = "wasm") {
    [Duration::ZERO; 2]
} else {
    [Duration::from_millis(100), Duration::from_millis(400)]
};

/// Opens a card. When it refuses, this waits and tries again, as often as there are `waits`.
async fn patiently<T>(
    open: impl AsyncFn() -> Result<T, Refused>,
    waits: [Duration; 2],
) -> Result<T, String> {
    let mut waits = waits.into_iter();
    loop {
        match (open().await, waits.next()) {
            (Ok(opened), _) => return Ok(opened),
            (Err(Refused::Now(_)), Some(wait)) if wait.is_zero() => {}
            (Err(Refused::Now(_)), Some(wait)) => std::thread::sleep(wait),
            (Err(Refused::Now(why) | Refused::Never(why)), _) => return Err(why),
        }
    }
}

/// A place on screen that pictures are shown on.
pub struct Screen {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    unfinished: Arc<AtomicU32>,
}

impl Screen {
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
    /// the next picture. In a browser [`Gpu::finished`] has to come first: Chrome throws away
    /// what the last picture was drawn on, and when the card has not begun with that one yet,
    /// the whole card is lost.
    pub fn resize(&mut self, gpu: &Gpu, [width, height]: [u32; 2]) {
        (self.config.width, self.config.height) = (width, height);
        self.surface.configure(&gpu.device, &self.config);
    }

    /// Gives it up. A browser keeps the last picture until it clears away the canvas, so that
    /// becomes as small as it can be.
    pub fn close(mut self, gpu: &Gpu) {
        self.resize(gpu, [1, 1]);
    }

    /// How many of the pictures that were shown the card has not finished yet. Whoever draws
    /// faster than the card can keep up with is seen later and later.
    #[must_use]
    pub fn unfinished(&self, gpu: &Gpu) -> u32 {
        // A browser tells by itself what is finished. Everywhere else somebody has to ask. When
        // that fails the card is lost, and that is told in another way.
        let _ = gpu.trouble.poll(&gpu.device, wgpu::PollType::Poll);
        self.unfinished.load(Ordering::Relaxed)
    }

    /// Shows what `draw` draws. Skips this once and says `false` when the screen is not ready
    /// for a picture, or when the card is gone.
    ///
    /// # Errors
    /// When the screen is gone for good.
    pub fn show(
        &mut self,
        gpu: &Gpu,
        draw: impl FnOnce(&wgpu::TextureView),
    ) -> Result<bool, GpuError> {
        use wgpu::CurrentSurfaceTexture as Next;
        if gpu.trouble.why_lost().is_some() {
            return Ok(false);
        }
        let texture = match self.surface.get_current_texture() {
            Next::Success(texture) | Next::Suboptimal(texture) => texture,
            Next::Timeout | Next::Occluded => return Ok(false),
            Next::Outdated => {
                self.surface.configure(&gpu.device, &self.config);
                return Ok(false);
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
        Ok(true)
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
    fn a_card_that_refuses_is_asked_again_but_not_for_ever() {
        let never = || Refused::Never("no card".into());
        let now = || Refused::Now("not now".into());
        for (refuses, how, asked, is) in [
            (1, &now as &dyn Fn() -> Refused, 2, Ok(())),
            (2, &now, 3, Ok(())),
            (3, &now, 3, Err("not now".into())),
            (1, &never, 1, Err("no card".into())),
        ] {
            let times = AtomicU32::new(0);
            let open = async || match times.fetch_add(1, Ordering::Relaxed) {
                n if n < refuses => Err(how()),
                _ => Ok(()),
            };
            let opened = pollster::block_on(patiently(open, [Duration::ZERO; 2]));
            assert_eq!((opened, times.into_inner()), (is, asked));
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

    #[test]
    fn a_card_that_goes_away_is_an_error_and_a_mistake_still_ends_the_program() {
        // Writes behind the end of a buffer where nobody listens for errors.
        let mistake = |gpu: &Gpu| {
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: 4,
                usage: wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.write_buffer(&buffer, 0, &[0; 8]);
        };
        let Some(gpu) = open() else { return };
        assert_eq!(gpu.why_lost(), None);
        gpu.device.destroy();
        mistake(&gpu);
        let picture = pollster::block_on(gpu.picture(1, 1, |_| {}));
        assert!(matches!(picture, Err(GpuError::NotReadBack(_))));
        assert_eq!(gpu.why_lost().as_deref(), Some("it gave no reason"));

        let gpu = open().unwrap();
        mistake(&gpu);
        let picture = || pollster::block_on(gpu.picture(1, 1, |_| {}));
        let ends = std::panic::catch_unwind(std::panic::AssertUnwindSafe(picture));
        let said = ends.unwrap_err();
        let said = said.downcast_ref::<String>().unwrap();
        assert!(said.contains("the Destination buffer of size 4"), "{said}");
    }
}
