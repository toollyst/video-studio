//! Finds how open each point of a picture is to the light from all around.

use std::cell::RefCell;
use std::rc::Rc;

use kino_frame::Corners;
use kino_gpu::{Gpu, wgpu};

use crate::paints::shader;
use crate::scene_pass::{bytes, kept};

/// However far something can take light away, nobody looks further than this part of the height of
/// a picture: the few steps on the way there would miss what is small.
const MOST: f32 = 0.5;
const INPUT: u64 = 48;

/// Few numbers for every fourth point: how open, and how deep. Then how open each one is.
const FEW: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const OPEN: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

/// What looks, and what makes it even.
type Tools = (wgpu::BindGroupLayout, [wgpu::RenderPipeline; 2]);

/// How open the points of one picture are.
#[derive(Default)]
pub(crate) struct Drawn {
    tools: Rc<RefCell<Option<Tools>>>,
    input: Option<wgpu::Buffer>,
    few: Option<wgpu::Texture>,
    pub(crate) open: Option<wgpu::Texture>,
}

impl Drawn {
    /// One for other pictures.
    pub fn another(&self) -> Self {
        Self {
            tools: Rc::clone(&self.tools),
            ..Self::default()
        }
    }

    /// What says for every point of a picture of this size how open it is. Says whether that is
    /// another one than before.
    pub fn is_new(&mut self, gpu: &Gpu, size: Option<wgpu::Extent3d>) -> bool {
        let there = self.open.clone();
        match size {
            Some(size) => {
                kept(gpu, &mut self.open, (size, 1), OPEN);
            }
            None => self.forget(),
        }
        there != self.open
    }

    pub fn forget(&mut self) {
        for one in [&mut self.few, &mut self.open] {
            crate::scene_pass::forget(one);
        }
    }

    pub fn bytes(&self) -> u64 {
        let of = |one: &Option<wgpu::Texture>, each: u64| {
            let one = one.as_ref();
            one.map_or(0, |is| {
                u64::from(is.width()) * u64::from(is.height()) * each
            })
        };
        of(&self.few, 4) + of(&self.open, 2)
    }

    /// Finds it from `depth`. Every point looks along so many ways, and the `n`th picture of the
    /// same moment along others.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        work: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        lens: [f32; 3],
        corners: Corners,
        (ways, n): (u32, u32),
    ) {
        let mut tools = self.tools.borrow_mut();
        let (layout, pipelines) = tools.get_or_insert_with(|| tools_of(gpu));
        let Some(open) = &self.open else { return };
        let size = open.size();
        let half = wgpu::Extent3d {
            width: size.width.div_ceil(2),
            height: size.height.div_ceil(2),
            ..size
        };
        let few = kept(gpu, &mut self.few, (half, 1), FEW).create_view(&Default::default());
        let input = self.input.get_or_insert_with(|| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("open"),
                size: INPUT,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let [x, y, near] = lens;
        // Parts that never come back and are evenly spread (Roberts, "R2", 2018).
        let [turned, moved] = [0.754_877_7, 0.569_840_3].map(|part| (n as f32 * part) % 1.0);
        // It is a length in the world, so the dark in a corner stays when the camera comes closer.
        let [reach, amount] = [corners.reach, corners.amount].map(|x| x as f32);
        let most = MOST * size.height as f32;
        let mut numbers = bytes(&[x, y, near, ways as f32, reach, most, turned, moved]);
        numbers.extend(
            [n & 1, n >> 1 & 1, amount.to_bits(), 0]
                .map(u32::to_le_bytes)
                .as_flattened(),
        );
        gpu.queue.write_buffer(input, 0, &numbers);
        let open = open.create_view(&Default::default());
        // The first does not need what it draws itself.
        let nothing = &gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("open"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FEW,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let nothing = nothing.create_view(&Default::default());
        for (pipeline, (from, to)) in pipelines.iter().zip([(&nothing, &few), (&few, &open)]) {
            let resources = [
                input.as_entire_binding(),
                wgpu::BindingResource::TextureView(depth),
                wgpu::BindingResource::TextureView(from),
            ];
            let entry = |(binding, resource)| wgpu::BindGroupEntry { binding, resource };
            let entries: Vec<_> = (0..).zip(resources).map(entry).collect();
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("open"),
                layout,
                entries: &entries,
            });
            let time = gpu.timed("corners");
            let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
                timestamp_writes: time.writes(),
                label: Some("open"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: to,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Default::default(),
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
            gpu.drew(1);
        }
    }
}

fn tools_of(gpu: &Gpu) -> Tools {
    let texture = |sample_type| wgpu::BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let all = [
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        texture(wgpu::TextureSampleType::Depth),
        texture(wgpu::TextureSampleType::Float { filterable: false }),
    ];
    let entry = |(binding, ty)| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let entries: Vec<_> = (0..).zip(all).map(entry).collect();
    let layout = gpu
        .device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("open"),
            entries: &entries,
        });
    let shader = shader(gpu, "open", kino_shade::wgsl!("open.wgsl").into());
    let pipelines = [("kino_look", FEW), ("kino_spread", OPEN)];
    let pipelines = pipelines.map(|(point, format)| {
        let target = (format.into(), true, 1);
        crate::sky::pipeline(gpu, &shader, &layout, (point, target, &[]))
    });
    (layout, pipelines)
}

/// What stands for it where nobody looked: everything is open.
pub(crate) fn all_open(gpu: &Gpu) -> wgpu::TextureView {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("open"),
        size: wgpu::Extent3d::default(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: OPEN,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    // One, as a number of 16 bits.
    let one = 0x3c00_u16.to_le_bytes();
    let (to, layout) = (texture.as_image_copy(), Default::default());
    gpu.queue
        .write_texture(to, &one, layout, wgpu::Extent3d::default());
    texture.create_view(&Default::default())
}
