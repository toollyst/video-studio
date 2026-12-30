//! Draws the sky behind everything.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use kino_frame::Sky;
use kino_gpu::{Gpu, wgpu};

use crate::paints::{often, shader};
use crate::scene_pass::{Axes, bytes};

/// Eight times four numbers.
const INPUT: u64 = 8 * 16;
/// Above this, in cd/m², nobody sees the stars, which take the longest.
const DARK: f32 = 200.0;

/// What draws it, once with stars and once without, and each for pictures with one sample at
/// every point and with more. It is there as soon as there is a sky.
type Pipelines = Rc<RefCell<[Option<wgpu::RenderPipeline>; 4]>>;

/// The sky of one picture.
#[derive(Default)]
pub(crate) struct Drawn {
    pipelines: Pipelines,
    /// Which sky is on the card.
    is: Option<Arc<Sky>>,
    /// Whether there is nothing else in the picture.
    alone: bool,
    on_card: Option<(wgpu::Buffer, wgpu::Texture, wgpu::BindGroup)>,
}

impl Drawn {
    /// One for other pictures of the same format.
    pub fn another(&self) -> Self {
        Self {
            pipelines: Rc::clone(&self.pipelines),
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

    /// Gets everything ready. `lens` is what one metre takes up of half the picture one metre
    /// ahead, `point` how wide a point of it is there, and `more` what light is multiplied by.
    /// Without `point` neither the sun nor the stars are in it.
    pub fn ready(
        &mut self,
        gpu: &Gpu,
        (format, samples): (wgpu::TextureFormat, u32),
        sky: &Arc<Sky>,
        (axes, lens, point, more): (&Axes, [f32; 2], Option<f32>, f32),
    ) -> (wgpu::RenderPipeline, wgpu::BindGroup) {
        let has_stars = point.is_some() && sky.zenith() < DARK && sky.clear > 0.0;
        let disc = point.map_or([0.0; 3], |_| sky.disc);
        let alone = self.alone;
        let which = usize::from(has_stars) + 2 * usize::from(samples > 1);
        let pipeline = self.pipelines.borrow_mut()[which]
            .get_or_insert_with(|| {
                let shader = shader(gpu, "sky", kino_shade::wgsl!("sky.wgsl").into());
                let constants = [
                    ("kino_has_stars", f64::from(u8::from(has_stars))),
                    ("kino_above", Sky::ABOVE as f64),
                    ("kino_dip", Sky::DIP),
                ];
                let target = (format.into(), alone, samples);
                pipeline(
                    gpu,
                    &shader,
                    &layout(gpu),
                    ("kino_seen", target, &constants),
                )
            })
            .clone();
        let (input, texture, group) = self.on_card.get_or_insert_with(|| {
            let input = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("sky"),
                size: INPUT,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("sky"),
                size: SIZE,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sky"),
                layout: &layout(gpu),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: input.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(
                            &texture.create_view(&Default::default()),
                        ),
                    },
                ],
            });
            (input, texture, group)
        });
        if !self.is.as_ref().is_some_and(|is| Arc::ptr_eq(is, sky)) {
            let texels = sky.table.iter().flat_map(|[r, g, b]| [*r, *g, *b, 1.0]);
            let layout = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(SIZE.width * 16),
                rows_per_image: None,
            };
            let texels = bytes(&texels.collect::<Vec<_>>());
            let to = texture.as_image_copy();
            gpu.queue.write_texture(to, &texels, layout, SIZE);
            self.is = Some(Arc::clone(sky));
        }
        let with = |[x, y, z]: [f32; 3], w: f32| [x, y, z, w];
        let [right, up, back] = axes.map(|axis| axis.map(|x| x as f32));
        let [x, y, z] = sky.stars.0;
        let numbers = [
            with(right, lens[0]),
            with(up, lens[1]),
            with(back, more),
            with(sky.sun, point.unwrap_or(1e-3)),
            with(disc, sky.clear),
            with(x, 0.0),
            with(y, 0.0),
            with(z, 0.0),
        ];
        gpu.queue
            .write_buffer(input, 0, &bytes(numbers.as_flattened()));
        (pipeline, group.clone())
    }
}

const SIZE: wgpu::Extent3d = wgpu::Extent3d {
    width: Sky::WIDE as u32,
    height: (Sky::ABOVE + Sky::BELOW) as u32,
    depth_or_array_layers: 1,
};

fn layout(gpu: &Gpu) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    };
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        })
}

/// What it draws on, whether that is all there is in the picture, and how many samples each point
/// has.
type Target = (wgpu::ColorTargetState, bool, u32);

/// What draws all that is around over a whole picture, or only where nothing stands before it when
/// it is not `alone`. `point` says what is seen at a point.
pub(crate) fn pipeline(
    gpu: &Gpu,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    (point, (target, alone, samples), constants): (&str, Target, &[(&str, f64)]),
) -> wgpu::RenderPipeline {
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    let options = wgpu::PipelineCompilationOptions {
        constants,
        ..Default::default()
    };
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("kino_corner"),
                compilation_options: options.clone(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            // Only where nothing stands before it.
            depth_stencil: (!alone).then(|| wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Equal),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: often(samples),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(point),
                compilation_options: options,
                targets: &[Some(target)],
            }),
            multiview_mask: None,
            cache: None,
        })
}
