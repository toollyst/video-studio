use std::pin::Pin;

use crate::later::Later;
use crate::{Gpu, GpuError};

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

/// The points of a picture, row by row from the top, once the card is done with them.
pub type Points = Pin<Box<dyn Future<Output = Result<Vec<u8>, GpuError>>>>;

/// A picture that the card still works at. It needs nothing of whoever asked for it.
pub type Coming = Pin<Box<dyn Future<Output = Result<Picture, GpuError>>>>;

/// Where a picture is drawn. A browser gives the memory of what nobody has any more back when it
/// likes to, and does not know how much that is. After some thousand pictures it was gigabytes.
#[derive(Debug)]
struct Room(wgpu::Texture);

impl Drop for Room {
    fn drop(&mut self) {
        self.0.destroy();
    }
}

/// What a picture comes into, and goes away like that too.
#[derive(Debug)]
struct Way(wgpu::Buffer);

impl Drop for Way {
    fn drop(&mut self) {
        self.0.destroy();
    }
}

/// What went wrong while something was drawn, once the card says so.
type Wrong = Pin<Box<dyn Future<Output = Option<wgpu::Error>>>>;

/// A picture that is not whole yet. What it needs on the card goes away with it.
pub struct Begun {
    room: Room,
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

    /// The same for something else that has four bytes a point. `draw` is called once, before this
    /// returns.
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
        let room = self.watched(&mut wrong, || {
            self.room(format, width.max(1), height.max(1))
        });
        Begun { room, wrong }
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
        let (width, height) = (begun.room.0.width(), begun.room.0.height());
        let coming = self.bring_part(begun, [0; 2], [width, height]);
        Box::pin(async move {
            Ok(Picture {
                width,
                height,
                rgba: coming.await?,
            })
        })
    }

    /// Brings only the part of one back that begins there and is so large.
    pub fn bring_part(&self, begun: Begun, from: [u32; 2], [width, height]: [u32; 2]) -> Points {
        let Begun { room, mut wrong } = begun;
        let each = room.0.format().block_copy_size(None).unwrap_or(0);
        // The card wants every row to start at a multiple of 256 bytes.
        let padded = (width * each).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let ready = Later::new();
        let theirs = ready.clone();
        let way = self.watched(&mut wrong, || {
            let way = self.copy(&room.0, padded, from, [width, height]);
            (way.0).map_async(wgpu::MapMode::Read, .., move |result| theirs.tell(result));
            way
        });
        drop(room);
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
            let bytes = way.0.get_mapped_range(..);
            let bytes = bytes.map_err(|e| failed(e.to_string()))?;
            let row = (width * each) as usize;
            let mut all = Vec::with_capacity(row * height as usize);
            for line in bytes.chunks_exact(padded as usize) {
                all.extend_from_slice(&line[..row]);
            }
            Ok(all)
        })
    }

    fn room(&self, format: wgpu::TextureFormat, width: u32, height: u32) -> Room {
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
        Room(texture)
    }

    /// Gives the card the rest of the work. Every row has so many bytes in the buffer.
    fn copy(
        &self,
        texture: &wgpu::Texture,
        padded: u32,
        [x, y]: [u32; 2],
        [width, height]: [u32; 2],
    ) -> Way {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture on its way back"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut work = self.device.create_command_encoder(&Default::default());
        work.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d { x, y, z: 0 },
                ..texture.as_image_copy()
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([work.finish()]);
        Way(buffer)
    }
}
