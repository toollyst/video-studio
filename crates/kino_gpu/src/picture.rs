use std::pin::Pin;

use crate::later::Later;
use crate::{Gpu, GpuError};

const BYTES_PER_POINT: u32 = 4;

/// A finished picture in ordinary memory: red, green, blue and opacity, one byte each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// Points from left to right.
    pub width: u32,
    /// Points from top to bottom.
    pub height: u32,
    /// Four bytes a point, row by row from the top.
    pub rgba: Vec<u8>,
}

impl Picture {
    /// How a picture is stored on the card while it is drawn.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
}

/// A picture that the card still works at. It needs nothing of whoever asked for it.
pub type Coming = Pin<Box<dyn Future<Output = Result<Picture, GpuError>>>>;

/// Where a picture is drawn, and the buffer that it comes into. A browser gives the memory of
/// what nobody has any more back when it likes to, and does not know how much that is. After some
/// thousand pictures it was gigabytes.
#[derive(Debug)]
struct Room(wgpu::Texture, wgpu::Buffer);

impl Drop for Room {
    fn drop(&mut self) {
        self.0.destroy();
        self.1.destroy();
    }
}

/// What went wrong while something was drawn, once the card says so.
type Wrong = Pin<Box<dyn Future<Output = Option<wgpu::Error>>>>;

/// A picture that is not whole yet. What it needs on the card goes away with it.
pub struct Begun {
    room: Room,
    /// How many bytes every row has in the buffer.
    padded: u32,
    wrong: Vec<Wrong>,
}

impl Gpu {
    /// Lets `draw` draw a picture away from the screen and brings it back. The card has all of
    /// the work when this returns. Only what it gives waits, and until then anything else can be
    /// drawn, also with what `draw` used.
    ///
    /// It fails when the card fails on the way.
    pub fn picture(
        &self,
        width: u32,
        height: u32,
        draw: impl FnOnce(&wgpu::TextureView),
    ) -> Coming {
        let mut draw = Some(draw);
        self.picture_of(Picture::FORMAT, [width, height], &mut |view| {
            if let Some(draw) = draw.take() {
                draw(view);
            }
        })
    }

    /// The same for something else that has four bytes a point. `draw` is called once.
    pub fn picture_of(
        &self,
        format: wgpu::TextureFormat,
        [width, height]: [u32; 2],
        draw: &mut dyn FnMut(&wgpu::TextureView),
    ) -> Coming {
        let mut begun = self.begin(format, [width, height]);
        self.go_on(&mut begun, draw);
        self.bring(begun)
    }

    /// Begins a picture that is drawn bit by bit.
    #[must_use]
    pub fn begin(&self, format: wgpu::TextureFormat, [width, height]: [u32; 2]) -> Begun {
        let mut wrong = Vec::new();
        let (room, padded) = self.watched(&mut wrong, || {
            self.room(format, width.max(1), height.max(1))
        });
        Begun {
            room,
            padded,
            wrong,
        }
    }

    /// Lets `draw`, which is called once, draw more of it.
    pub fn go_on(&self, begun: &mut Begun, draw: &mut dyn FnMut(&wgpu::TextureView)) {
        let Begun { room, wrong, .. } = begun;
        self.watched(wrong, || draw(&room.0.create_view(&Default::default())));
    }

    /// Without this, too little memory on the card ends the whole program.
    fn watched<T>(&self, wrong: &mut Vec<Wrong>, does: impl FnOnce() -> T) -> T {
        let memory = self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let other = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let is = does();
        // They close here and not when they are waited for: the next picture opens its own.
        let (other, memory) = (other.pop(), memory.pop());
        wrong.push(Box::pin(async move {
            let (memory, other) = (memory.await, other.await);
            memory.or(other)
        }));
        is
    }

    /// Brings one that is whole back, as [`Gpu::picture`] does.
    pub fn bring(&self, begun: Begun) -> Coming {
        let Begun {
            room,
            padded,
            mut wrong,
        } = begun;
        let (width, height) = (room.0.width(), room.0.height());
        let ready = Later::new();
        let theirs = ready.clone();
        self.watched(&mut wrong, || {
            self.copy(&room, padded);
            let read = &room.1;
            read.map_async(wgpu::MapMode::Read, .., move |result| theirs.tell(result));
        });
        let (device, trouble) = (self.device.clone(), self.trouble.clone());
        Box::pin(async move {
            let failed = |why: String| GpuError::NotReadBack(why);
            // Browsers answer by themselves and refuse to wait. Elsewhere the card has to be asked.
            if cfg!(not(target_arch = "wasm32")) {
                let polled = trouble.poll(&device, wgpu::PollType::wait_indefinitely());
                polled.map_err(failed)?;
                trouble.nothing_but_lost().map_err(failed)?;
            }
            let is_there = ready.told().await;
            for wrong in wrong {
                if let Some(why) = wrong.await {
                    return Err(failed(why.to_string()));
                }
            }
            is_there.map_err(|e| failed(e.to_string()))?;
            let bytes = room.1.get_mapped_range(..);
            let bytes = bytes.map_err(|e| failed(e.to_string()))?;
            let row = width as usize * BYTES_PER_POINT as usize;
            let mut rgba = Vec::with_capacity(row * height as usize);
            for line in bytes.chunks_exact(padded as usize) {
                rgba.extend_from_slice(&line[..row]);
            }
            Ok(Picture {
                width,
                height,
                rgba,
            })
        })
    }

    /// The room for a picture, and how many bytes every row has in the buffer.
    fn room(&self, format: wgpu::TextureFormat, width: u32, height: u32) -> (Room, u32) {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        // The card wants every row to start at a multiple of 256 bytes.
        let padded = (width * BYTES_PER_POINT).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture on its way back"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        (Room(texture, buffer), padded)
    }

    /// Gives the card the rest of the work.
    fn copy(&self, Room(texture, buffer): &Room, padded: u32) {
        let mut work = self.device.create_command_encoder(&Default::default());
        work.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            texture.size(),
        );
        self.queue.submit([work.finish()]);
    }
}
