//! The light of a sky as surfaces see it that are rough in different ways. It is calculated on
//! the card once for each sky, and all pictures share it.

use std::f64::consts::PI;
use std::sync::Arc;

use kino_frame::Sky;
use kino_gpu::{Gpu, wgpu};
use kino_math::{cos, log2, sin, sqrt};

use crate::scene_pass::{Axes, bytes};
use crate::sky::Drawn;

/// How large a face of the cube is that shows the sky as it is, and of the one for what is matte.
const OPEN: u32 = 128;
const EVEN: u32 = 16;
/// How many sizes the first has, down to one point, and how many the one for mirrors. That goes
/// from smooth to as rough as anything can be, and each is half as fine as the one before.
const SIZES: u32 = OPEN.ilog2() + 1;
const ROUGH: u32 = 5;
/// From how many ways the light comes for each of these, and last for what is matte.
const WAYS: [u32; ROUGH as usize + 1] = [1, 64, 256, 512, 1024, 1024];
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// How far apart the numbers for two faces have to be, and those for two kinds of blur.
const APART: u64 = 256;
const TABLE: u64 = 1024 * 16;
/// The brightest that stands in there. Such numbers are fine down to less than a millionth of it.
const MOST: f32 = 100.0;

/// Where the light of each face comes from: what is to the right in its picture, up and back.
const FACES: [Axes; 6] = [
    [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]],
    [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
    [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, -1.0, 0.0]],
    [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]],
    [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]],
    [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
];

/// How many skies are kept: that of the scene, and of others that are shown beside it.
const KEPT: usize = 3;

/// What stands on the card for one sky.
#[derive(Clone)]
pub(crate) struct Around {
    /// Which one it is of those that are kept. What stands there can change before each picture.
    pub(crate) place: usize,
    /// What a mirror sees, and what something matte.
    pub(crate) mirrored: wgpu::TextureView,
    pub(crate) even: wgpu::TextureView,
    /// What to multiply that with to get cd/m².
    pub(crate) scale: f32,
}

/// All that is needed to calculate them, and those that were needed last, the newest at the end.
#[derive(Default)]
pub(crate) struct Kept {
    maker: Option<Maker>,
    last: Vec<(Arc<Sky>, [wgpu::Texture; 2], Around)>,
}

struct Maker {
    sky: Drawn,
    layout: wgpu::BindGroupLayout,
    halved: wgpu::RenderPipeline,
    blurred: wgpu::RenderPipeline,
    evenly: wgpu::Sampler,
    /// The sky as it is, in all sizes.
    open: wgpu::Texture,
    /// How each face looks, and all ways for every blur.
    input: wgpu::Buffer,
    ways: wgpu::Buffer,
}

impl Kept {
    /// What there is of this sky, for the picture that is drawn next.
    pub(crate) fn of(&mut self, gpu: &Gpu, sky: &Arc<Sky>) -> Around {
        let there = self.last.iter().position(|(is, ..)| Arc::ptr_eq(is, sky));
        let last = match there {
            Some(at) => self.last.remove(at),
            None => {
                let maker = self.maker.get_or_insert_with(|| Maker::new(gpu));
                // A browser would keep what is only dropped, and a day has thousands of skies.
                let (cubes, mut around) = if self.last.len() < KEPT {
                    let cubes = [cube(gpu, OPEN, ROUGH), cube(gpu, EVEN, 1)];
                    let [mirrored, even] = [whole(&cubes[0]), whole(&cubes[1])];
                    let around = Around {
                        place: self.last.len(),
                        mirrored,
                        even,
                        scale: 1.0,
                    };
                    (cubes, around)
                } else {
                    let (_, cubes, around) = self.last.remove(0);
                    (cubes, around)
                };
                around.scale = maker.make(gpu, sky, &cubes);
                (Arc::clone(sky), cubes, around)
            }
        };
        self.last.push(last);
        self.last[self.last.len() - 1].2.clone()
    }
}

/// A cube on the card. Nobody has to wait for its faces.
fn cube(gpu: &Gpu, size: u32, sizes: u32) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("around"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        mip_level_count: sizes,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// One that is black, for where there is no sky.
pub(crate) fn none(gpu: &Gpu) -> wgpu::TextureView {
    whole(&cube(gpu, 1, 1))
}

fn whole(cube: &wgpu::Texture) -> wgpu::TextureView {
    cube.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        ..Default::default()
    })
}

fn one_size(cube: &wgpu::Texture, size: u32) -> wgpu::TextureView {
    cube.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::Cube),
        base_mip_level: size,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

fn face(cube: &wgpu::Texture, size: u32, face: u32) -> wgpu::TextureView {
    cube.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: size,
        mip_level_count: Some(1),
        base_array_layer: face,
        array_layer_count: Some(1),
        ..Default::default()
    })
}

/// What looks at a cube between its points.
pub(crate) fn evenly(gpu: &Gpu) -> wgpu::Sampler {
    gpu.device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("around"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

/// So many ways that light comes from, for a mirror that is so rough (Karis, 2013), or for what
/// is matte: two numbers across, the size of the cube to look into, and how much each counts.
fn spread(all: &mut Vec<f32>, rough: Option<f64>, count: u32) {
    let (first, a) = (all.len(), rough.unwrap_or_default().powi(2));
    let mut sum = 0.0;
    for n in 0..count {
        // Spread evenly over a square (Hammersley).
        let part = (f64::from(n) + 0.5) / f64::from(count);
        let turn = 2.0 * PI * f64::from(n.reverse_bits()) / 4_294_967_296.0;
        // The cosine to the middle, of how many ways it is one, and how much of its light is seen.
        let (along, dense, seen) = if rough.is_some() {
            let two = (1.0 - part) / (1.0 + (a * a - 1.0) * part);
            let along = 2.0 * two - 1.0;
            let k = a / (1.0 + (a * a - 1.0) * two);
            let hidden = along + sqrt(a * a + (1.0 - a * a) * along * along);
            (along, k * k / (4.0 * PI), along / hidden)
        } else {
            let along = sqrt(1.0 - part);
            (along, along / PI, 1.0)
        };
        if along <= 0.0 {
            continue;
        }
        // One stands for as much of the sky as there is between it and the next, so it is taken
        // from a picture that is as coarse, and a little finer than that.
        let size = f64::from(OPEN);
        let level = 0.5 * log2(6.0 * size * size / (4.0 * PI * f64::from(count) * dense)) - 0.5;
        let across = sqrt(1.0 - along * along);
        let way = [cos(turn) * across, sin(turn) * across, level.max(0.0), seen];
        all.extend(way.map(|x| x as f32));
        sum += seen;
    }
    let ways = all[first..].iter_mut().skip(3).step_by(4);
    ways.for_each(|seen| *seen = (f64::from(*seen) / sum) as f32);
}

impl Maker {
    fn new(gpu: &Gpu) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let numbers = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: None,
        };
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("around"),
                entries: &[
                    entry(0, numbers),
                    entry(1, CUBE),
                    entry(
                        2,
                        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    ),
                    entry(3, numbers),
                ],
            });
        let shader = wgpu::include_wgsl!("around.wgsl");
        let shader = gpu.device.create_shader_module(shader);
        let all = wgpu::PipelineLayoutDescriptor {
            label: Some("around"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        };
        let all = gpu.device.create_pipeline_layout(&all);
        let pipeline = |point| {
            gpu.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("around"),
                    layout: Some(&all),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("kino_corner"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some(point),
                        compilation_options: Default::default(),
                        targets: &[Some(FORMAT.into())],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
        };
        let mut numbers = Vec::new();
        for [right, up, back] in FACES {
            for way in [right, up, back.map(|x| -x)] {
                numbers.extend(way.map(|x| x as f32));
                numbers.push(0.0);
            }
            numbers.resize(numbers.len().next_multiple_of(APART as usize / 4), 0.0);
        }
        let mut ways = Vec::new();
        for (rough, count) in (0..).zip(WAYS) {
            let rough = (rough < ROUGH).then(|| f64::from(rough) / f64::from(ROUGH - 1));
            spread(&mut ways, rough, count);
            ways.resize(ways.len().next_multiple_of(TABLE as usize / 4), 0.0);
        }
        let [input, ways] = [numbers, ways].map(|numbers| {
            let numbers = bytes(&numbers);
            let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("around"),
                size: numbers.len() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            gpu.queue.write_buffer(&buffer, 0, &numbers);
            buffer
        });
        Self {
            sky: Drawn::alone(),
            open: cube(gpu, OPEN, SIZES),
            halved: pipeline("kino_halved"),
            blurred: pipeline("kino_blurred"),
            layout,
            evenly: gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("around"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                // Half as much to look up, and no less exact.
                mipmap_filter: wgpu::MipmapFilterMode::Nearest,
                ..Default::default()
            }),
            input,
            ways,
        }
    }

    /// Draws both cubes, and says what to multiply them with.
    fn make(&mut self, gpu: &Gpu, sky: &Arc<Sky>, [mirrored, even]: &[wgpu::Texture; 2]) -> f32 {
        let most = sky.table.as_flattened().iter();
        let most = most.fold(0.0, |most: f32, x| most.max(*x)).max(1e-9);
        let scale = most / MOST;
        for (n, axes) in (0..).zip(&FACES) {
            let mut work = gpu.device.create_command_encoder(&Default::default());
            // The sun is a light of its own, so it is not in here.
            let (pipeline, group) =
                self.sky
                    .ready(gpu, FORMAT, sky, (axes, [1.0; 2], None, 1.0 / scale));
            draw(&mut work, &face(&self.open, 0, n), &pipeline, &group, &[]);
            gpu.queue.submit([work.finish()]);
        }
        let mut work = gpu.device.create_command_encoder(&Default::default());
        for size in 1..SIZES {
            let from = self.group(gpu, &one_size(&self.open, size - 1));
            for n in 0..6 {
                self.draw(
                    &mut work,
                    &face(&self.open, size, n),
                    &self.halved,
                    &from,
                    (0, n),
                );
            }
        }
        work.copy_texture_to_texture(
            self.open.as_image_copy(),
            mirrored.as_image_copy(),
            wgpu::Extent3d {
                width: OPEN,
                height: OPEN,
                depth_or_array_layers: 6,
            },
        );
        let from = self.group(gpu, &whole(&self.open));
        for rough in 1..ROUGH {
            for n in 0..6 {
                let to = face(mirrored, rough, n);
                self.draw(&mut work, &to, &self.blurred, &from, (rough, n));
            }
        }
        for n in 0..6 {
            self.draw(
                &mut work,
                &face(even, 0, n),
                &self.blurred,
                &from,
                (ROUGH, n),
            );
        }
        gpu.queue.submit([work.finish()]);
        scale
    }

    fn group(&self, gpu: &Gpu, from: &wgpu::TextureView) -> wgpu::BindGroup {
        let part = |buffer, size| {
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: 0,
                size: wgpu::BufferSize::new(size),
            })
        };
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("around"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: part(&self.input, 48),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(from),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.evenly),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: part(&self.ways, TABLE),
                },
            ],
        })
    }

    fn draw(
        &self,
        work: &mut wgpu::CommandEncoder,
        to: &wgpu::TextureView,
        pipeline: &wgpu::RenderPipeline,
        group: &wgpu::BindGroup,
        (rough, face): (u32, u32),
    ) {
        let offsets = [face * APART as u32, rough * TABLE as u32];
        draw(work, to, pipeline, group, &offsets);
    }
}

fn draw(
    work: &mut wgpu::CommandEncoder,
    to: &wgpu::TextureView,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    offsets: &[u32],
) {
    let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("around"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: to,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, offsets);
    pass.draw(0..3, 0..1);
}

/// How a shader sees such a cube.
pub(crate) const CUBE: wgpu::BindingType = wgpu::BindingType::Texture {
    sample_type: wgpu::TextureSampleType::Float { filterable: true },
    view_dimension: wgpu::TextureViewDimension::Cube,
    multisampled: false,
};
