use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Poll, Waker};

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

impl Gpu {
    /// Lets `draw` draw a picture away from the screen and brings it back.
    ///
    /// # Errors
    /// When the card fails on the way.
    pub async fn picture(
        &self,
        width: u32,
        height: u32,
        draw: impl FnOnce(&wgpu::TextureView),
    ) -> Result<Picture, GpuError> {
        let (width, height) = (width.max(1), height.max(1));
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Picture::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        draw(&texture.create_view(&Default::default()));

        // The card wants every row to start at a multiple of 256 bytes.
        let row = width * BYTES_PER_POINT;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture on its way back"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut work = self.device.create_command_encoder(&Default::default());
        work.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            size,
        );
        self.queue.submit([work.finish()]);

        self.wait_to_read(&buffer).await?;
        let bytes = buffer
            .get_mapped_range(..)
            .map_err(|e| GpuError::NotReadBack(e.to_string()))?;
        let mut rgba = Vec::with_capacity(row as usize * height as usize);
        for line in bytes.chunks_exact(padded as usize) {
            rgba.extend_from_slice(&line[..row as usize]);
        }
        Ok(Picture {
            width,
            height,
            rgba,
        })
    }

    async fn wait_to_read(&self, buffer: &wgpu::Buffer) -> Result<(), GpuError> {
        #[derive(Default)]
        struct Answer {
            result: Option<Result<(), wgpu::BufferAsyncError>>,
            waker: Option<Waker>,
        }
        let answer = Arc::new(Mutex::new(Answer::default()));
        let theirs = Arc::clone(&answer);
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            let mut answer = theirs.lock().unwrap_or_else(PoisonError::into_inner);
            answer.result = Some(result);
            if let Some(waker) = answer.waker.take() {
                waker.wake();
            }
        });
        // Browsers answer by themselves. Elsewhere the card has to be asked.
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| GpuError::NotReadBack(e.to_string()))?;
        std::future::poll_fn(|cx| {
            let mut answer = answer.lock().unwrap_or_else(PoisonError::into_inner);
            match answer.result.take() {
                Some(result) => Poll::Ready(result),
                None => {
                    answer.waker = Some(cx.waker().clone());
                    Poll::Pending
                }
            }
        })
        .await
        .map_err(|e| GpuError::NotReadBack(e.to_string()))
    }
}
