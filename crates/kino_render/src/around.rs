//! The light of a sky, or of a photo of one, as surfaces see it that are rough in different ways.
//! It is calculated on the card once for each of them, and all pictures share it.

use std::f64::consts::PI;
use std::sync::Arc;

use kino_frame::{PictureKey, PictureShape, Sky};
use kino_gpu::{Gpu, wgpu};
use kino_math::{cos, log2, sin, sqrt};

use crate::scene_pass::{Axes, bytes};
use crate::{photo, sky};

/// How large a face of the cube is that shows a sky as it is, and one that shows a photo. A photo
/// has so many points where it lights something.
const OPEN: [u32; 2] = [128, 256];
/// The same for what is matte.
const EVEN: u32 = 16;
/// How many sizes the one for mirrors has. That goes from smooth to as rough as anything can be,
/// and each is half as fine as the one before.
const ROUGH: u32 = 5;
/// From how many ways the light comes for each of these but the last. That one and what is matte
/// look at all there is, in so many points along the side of a face.
const WAYS: [u32; ROUGH as usize - 1] = [1, 64, 256, 512];
const ALL: u32 = 16;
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

/// How many skies are kept, and how many photos: that of the scene, and of others that are shown
/// beside it.
const KEPT: usize = 3;

/// From where light comes.
pub(crate) enum Shines<'a> {
    Sky(&'a Arc<Sky>),
    /// From which of its levels on it is there.
    Photo(PictureKey, u32, &'a wgpu::TextureView),
}

/// The same for whoever only has to know it again.
enum Was {
    Sky(Arc<Sky>),
    Photo(PictureKey, u32),
}

impl Shines<'_> {
    fn is(&self, was: &Was) -> bool {
        match (self, was) {
            (Self::Sky(is), Was::Sky(was)) => Arc::ptr_eq(is, was),
            (Self::Photo(key, level, _), Was::Photo(was, from)) => (key, level) == (was, from),
            _ => false,
        }
    }

    fn keep(&self) -> Was {
        match self {
            Self::Sky(is) => Was::Sky(Arc::clone(is)),
            Self::Photo(key, level, _) => Was::Photo(*key, *level),
        }
    }
}

/// What stands on the card for one of them.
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
    /// Those of skies, and those of photos.
    rows: [Row; 2],
}

#[derive(Default)]
struct Row {
    fine: Option<Fine>,
    last: Vec<(Was, [wgpu::Texture; 2], Around)>,
}

/// What depends on how fine it is.
struct Fine {
    /// All around as it is, in all sizes down to one point.
    open: wgpu::Texture,
    /// All ways for every blur.
    ways: wgpu::Buffer,
}

struct Maker {
    sky: sky::Drawn,
    photo: photo::Drawn,
    layout: wgpu::BindGroupLayout,
    halved: wgpu::RenderPipeline,
    blurred: wgpu::RenderPipeline,
    evenly: wgpu::Sampler,
    /// How each face looks.
    input: wgpu::Buffer,
}

impl Kept {
    /// What there is of this one, for the picture that is drawn next.
    pub(crate) fn of(&mut self, gpu: &Gpu, from: &Shines<'_>) -> Around {
        let kind = usize::from(matches!(from, Shines::Photo(..)));
        let (size, Row { fine, last: all }) = (OPEN[kind], &mut self.rows[kind]);
        let there = all.iter().position(|(was, ..)| from.is(was));
        let last = match there {
            Some(at) => all.remove(at),
            None => {
                let maker = self.maker.get_or_insert_with(|| Maker::new(gpu));
                let fine = fine.get_or_insert_with(|| Fine::new(gpu, size));
                // A browser would keep what is only dropped, and a day has thousands of skies.
                let (cubes, mut around) = if all.len() < KEPT {
                    let cubes = [cube(gpu, size, ROUGH), cube(gpu, EVEN, 1)];
                    let [mirrored, even] = [whole(&cubes[0]), whole(&cubes[1])];
                    let around = Around {
                        place: kind * KEPT + all.len(),
                        mirrored,
                        even,
                        scale: 1.0,
                    };
                    (cubes, around)
                } else {
                    let (_, cubes, around) = all.remove(0);
                    (cubes, around)
                };
                around.scale = maker.make(gpu, fine, from, &cubes);
                (from.keep(), cubes, around)
            }
        };
        all.push(last);
        all[all.len() - 1].2.clone()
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

/// So many ways that light comes from, for a mirror that is so rough (Karis, 2013): two numbers
/// across, the size of the cube to look into, and how much each counts.
fn spread(all: &mut Vec<f32>, open: u32, rough: f64, count: u32) {
    let (first, a) = (all.len(), rough * rough);
    let mut sum = 0.0;
    for n in 0..count {
        // Spread evenly over a square (Hammersley).
        let part = (f64::from(n) + 0.5) / f64::from(count);
        let turn = 2.0 * PI * f64::from(n.reverse_bits()) / 4_294_967_296.0;
        // The cosine to the middle, of how many ways it is one, and how much of its light is seen.
        let two = (1.0 - part) / (1.0 + (a * a - 1.0) * part);
        let along = 2.0 * two - 1.0;
        let k = a / (1.0 + (a * a - 1.0) * two);
        let dense = k * k / (4.0 * PI);
        let seen = along / (along + sqrt(a * a + (1.0 - a * a) * along * along));
        if along <= 0.0 {
            continue;
        }
        // One stands for as much of the sky as there is between it and the next, so it is taken
        // from a picture that is as coarse, and a little finer than that.
        let size = f64::from(open);
        let level = 0.5 * log2(6.0 * size * size / (4.0 * PI * f64::from(count) * dense)) - 0.5;
        let across = sqrt(1.0 - along * along);
        let way = [cos(turn) * across, sin(turn) * across, level.max(0.0), seen];
        all.extend(way.map(|x| x as f32));
        sum += seen;
    }
    let ways = all[first..].iter_mut().skip(3).step_by(4);
    ways.for_each(|seen| *seen = (f64::from(*seen) / sum) as f32);
}

/// Numbers for shaders that stay.
fn written(gpu: &Gpu, numbers: &[f32]) -> wgpu::Buffer {
    let numbers = bytes(numbers);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("around"),
        size: numbers.len() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    gpu.queue.write_buffer(&buffer, 0, &numbers);
    buffer
}

impl Fine {
    fn new(gpu: &Gpu, size: u32) -> Self {
        let mut ways = Vec::new();
        for (rough, count) in WAYS.iter().enumerate() {
            spread(&mut ways, size, rough as f64 / f64::from(ROUGH - 1), *count);
            ways.resize(ways.len().next_multiple_of(TABLE as usize / 4), 0.0);
        }
        for matte in [0.0, 1.0] {
            ways.extend([matte, ALL as f32, (size / ALL).ilog2() as f32, -1.0]);
            ways.resize(ways.len().next_multiple_of(TABLE as usize / 4), 0.0);
        }
        Self {
            open: cube(gpu, size, size.ilog2() + 1),
            ways: written(gpu, &ways),
        }
    }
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
        Self {
            sky: sky::Drawn::alone(),
            photo: photo::Drawn::alone(),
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
            input: written(gpu, &numbers),
        }
    }

    /// Draws both cubes, and says what to multiply them with.
    fn make(
        &mut self,
        gpu: &Gpu,
        fine: &Fine,
        from: &Shines<'_>,
        [mirrored, even]: &[wgpu::Texture; 2],
    ) -> f32 {
        let Fine { open, ways } = fine;
        let scale = match from {
            Shines::Sky(sky) => {
                let most = sky.suns.iter().map(|sun| {
                    let all = sun.table.as_flattened().iter();
                    all.fold(0.0, |most: f32, x| most.max(*x))
                });
                most.sum::<f32>().max(1e-9) / MOST
            }
            // Its numbers are such that the brightest there can be is as much as fits in here.
            Shines::Photo(..) => PictureShape::SKY,
        };
        for (n, axes) in (0..).zip(&FACES) {
            let mut work = gpu.device.create_command_encoder(&Default::default());
            let (pipeline, group) = match from {
                // The sun is a light of its own, so it is not in here.
                Shines::Sky(sky) => {
                    let how = (axes, [1.0; 2], None, 1.0 / scale);
                    self.sky.ready(gpu, (FORMAT, 1), sky, how)
                }
                Shines::Photo(.., photo) => {
                    self.photo
                        .ready(gpu, (FORMAT, 1), photo, (axes, [1.0; 2], 1.0))
                }
            };
            draw(&mut work, &face(open, 0, n), &pipeline, &group, &[]);
            gpu.queue.submit([work.finish()]);
        }
        let mut work = gpu.device.create_command_encoder(&Default::default());
        for size in 1..open.mip_level_count() {
            let from = self.group(gpu, ways, &one_size(open, size - 1));
            for n in 0..6 {
                self.draw(&mut work, &face(open, size, n), &self.halved, &from, (0, n));
            }
        }
        work.copy_texture_to_texture(open.as_image_copy(), mirrored.as_image_copy(), open.size());
        let from = self.group(gpu, ways, &whole(open));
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

    fn group(&self, gpu: &Gpu, ways: &wgpu::Buffer, from: &wgpu::TextureView) -> wgpu::BindGroup {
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
                    resource: part(ways, TABLE),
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
