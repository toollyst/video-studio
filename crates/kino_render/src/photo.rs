//! Draws a photo of all that is around behind everything, and into the light that comes from it.

use std::cell::RefCell;
use std::rc::Rc;

use kino_frame::Photo;
use kino_gpu::{Gpu, wgpu};

use crate::paints::shader;
use crate::scene_pass::{Axes, bytes};
use crate::sky::pipeline;

const INPUT: u64 = 3 * 16;

struct Tools {
    layout: wgpu::BindGroupLayout,
    /// For pictures with one sample at every point, and with more.
    pipelines: [Option<wgpu::RenderPipeline>; 2],
    sampler: wgpu::Sampler,
}

/// The photo behind one picture.
#[derive(Default)]
pub(crate) struct Drawn {
    /// What draws it. It is there as soon as there is a photo.
    tools: Rc<RefCell<Option<Tools>>>,
    /// Whether there is nothing else in the picture.
    alone: bool,
    input: Option<wgpu::Buffer>,
}

/// The axes of a camera as they lie in a photo that is turned.
pub(crate) fn within(photo: &Photo, axes: &Axes) -> Axes {
    axes.map(|axis| photo.from_world(axis))
}

impl Drawn {
    /// One for other pictures of the same format.
    pub fn another(&self) -> Self {
        Self {
            tools: Rc::clone(&self.tools),
            ..Self::default()
        }
    }

    /// One for pictures with nothing else in them.
    pub fn alone() -> Self {
        Self {
            alone: true,
            ..Self::default()
        }
    }

    /// Gets everything ready. `axes` are those of the camera in the photo, `lens` is what one
    /// metre takes up of half the picture one metre ahead, and `more` what to multiply the
    /// numbers in the photo with.
    pub fn ready(
        &mut self,
        gpu: &Gpu,
        (format, samples): (wgpu::TextureFormat, u32),
        photo: &wgpu::TextureView,
        (axes, lens, more): (&Axes, [f32; 2], f32),
    ) -> (wgpu::RenderPipeline, wgpu::BindGroup) {
        let mut tools = self.tools.borrow_mut();
        let tools = tools.get_or_insert_with(|| Tools::new(gpu));
        // Nobody else may still have to be drawn with what is in there.
        let input = self.input.get_or_insert_with(|| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("photo"),
                size: INPUT,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let mut numbers = Vec::new();
        for (axis, more) in axes.iter().zip([lens[0], lens[1], more]) {
            numbers.extend(axis.map(|x| x as f32));
            numbers.push(more);
        }
        gpu.queue.write_buffer(input, 0, &bytes(&numbers));
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("photo"),
            layout: &tools.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: input.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(photo),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&tools.sampler),
                },
            ],
        });
        let layout = &tools.layout;
        let there = &mut tools.pipelines[usize::from(samples > 1)];
        let pipeline = there.get_or_insert_with(|| {
            // The light of things comes from a few points, and a sun can lie between them.
            let often = if self.alone { 2.0 } else { 1.0 };
            let shader = shader(gpu, "photo", kino_shade::wgsl!("photo.wgsl").into());
            let target = (format.into(), self.alone, samples);
            let constants = [("kino_often", often)];
            pipeline(gpu, &shader, layout, ("kino_seen", target, &constants))
        });
        (pipeline.clone(), group)
    }
}

impl Tools {
    fn new(gpu: &Gpu) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let number = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("photo"),
                entries: &[entry(0, number), entry(1, picture), entry(2, sampler)],
            });
        Self {
            pipelines: [None, None],
            layout,
            sampler: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("photo"),
                address_mode_u: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
        }
    }
}
