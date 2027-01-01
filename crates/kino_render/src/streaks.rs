//! Spreads what moves over the way that it goes while the shutter is open.

use std::cell::RefCell;
use std::rc::Rc;

use kino_frame::{Camera, Moment, Part};
use kino_gpu::{Gpu, wgpu};
use kino_math::{dot, subtract};

use crate::Meshes;
use crate::blur::{group_of, layout_of, number, pipeline, seen};
use crate::paints::shader;
use crate::rows::List;
use crate::scene_pass::{Axes, bytes, forget, kept, lens, seen_from};

const INPUT: u64 = 13 * 16;
/// Where something begins and where it ends.
const WAY: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const FAR: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
/// See `kino_STAYS` in the shader.
const STAYS: f64 = 60_000.0;
/// How many parts of the picture the longest way goes through.
const PARTS: f64 = 8.0;
/// How many numbers there are for a thing: three times a place and three axes.
const NUMBERS: usize = 36;

const TEXT: &str = kino_shade::wgsl!("streaks.wgsl");

/// What works for pictures with so many samples.
struct Sampled {
    samples: u32,
    move_layout: wgpu::BindGroupLayout,
    moves: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    points: wgpu::RenderPipeline,
}

struct Tools {
    sampled: Vec<Sampled>,
    layout: wgpu::BindGroupLayout,
    shader: wgpu::ShaderModule,
    parts: wgpu::RenderPipeline,
    near: wgpu::RenderPipeline,
    streaks: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    none: wgpu::TextureView,
}

/// What it takes to spread what moves in one picture.
#[derive(Default)]
pub(crate) struct Drawn {
    tools: Rc<RefCell<Option<Tools>>>,
    input: Option<wgpu::Buffer>,
    things: Option<wgpu::Buffer>,
    /// The picture in which everything stands still.
    still: Option<wgpu::Texture>,
    moves: Option<wgpu::Texture>,
    ways: Option<wgpu::Texture>,
    far: Option<wgpu::Texture>,
    parts: Option<wgpu::Texture>,
    near: Option<wgpu::Texture>,
}

/// How something is spread.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct How {
    /// The longest way, in points.
    longest: f64,
    places: u32,
    numbers: Vec<f32>,
    /// How much of a part of the whole picture lies before this one.
    before: [u32; 2],
    /// The cameras now, then and later.
    cameras: [(Camera, Axes); 3],
}

impl How {
    /// `None` when nothing moves, or nobody would see it. `part` is which one of a picture it is,
    /// `moved` by how much that is, and `n` the number of it among those of the same moment.
    pub fn of(
        moment: &Moment,
        part: &Part,
        (places, longest): (u32, f64),
        (moved, n): ([f32; 2], u32),
    ) -> Option<Self> {
        let opened = moment.opened.as_ref().filter(|_| places > 0)?;
        let camera = moment.camera;
        let size = part.size.map(f64::from);
        let aspect = size[0] / size[1];
        if camera.flat.is_some() {
            return None;
        }
        let ([x, y, near], _, axes) = lens(&camera, aspect)?;
        let longest = longest * f64::from(part.whole[1]);
        let wide = (longest / PARTS).ceil().max(8.0);
        // Parts of the way between two places that never come back.
        let turned = f64::from(n) * 0.618_033_988_749_894_8 % 1.0;
        let mut numbers = size.map(|x| x as f32).to_vec();
        numbers.extend([longest as f32, places as f32, x, y, near, wide as f32]);
        numbers.extend([moved[0], moved[1], turned as f32, 0.0]);
        let mut cameras = [(camera, camera.across(axes)); 3];
        let along = camera.along(axes);
        let mut views = Vec::new();
        for (is, to) in opened.cameras.iter().zip(&mut cameras[1..]) {
            let ([x, y, _], _, its) = lens(is, aspect)?;
            let its = is.across(its);
            numbers.extend([x, y]);
            // How the axes of now look then, and where its place is.
            let columns = along.map(|axis| its.map(|own| dot(own, axis) as f32));
            let at = seen_from(&its, subtract(camera.place.at, is.place.at));
            for [x, y, z] in columns.into_iter().chain([at]) {
                views.extend([x, y, z, 0.0]);
            }
            *to = (*is, its);
        }
        numbers.extend(views);
        let before = part.at.map(|x| x % wide as u32);
        numbers.extend([part.at, before].as_flattened().iter().map(|x| *x as f32));
        let fine = longest >= 0.5 && numbers.iter().all(|x| x.is_finite());
        fine.then_some(Self {
            longest,
            places,
            numbers,
            before,
            cameras,
        })
    }
}

impl Drawn {
    /// One for other pictures.
    pub fn another(&self) -> Self {
        Self {
            tools: Rc::clone(&self.tools),
            ..Self::default()
        }
    }

    pub fn forget(&mut self) {
        let all = [&mut self.still, &mut self.moves, &mut self.ways];
        let more = [&mut self.far, &mut self.parts, &mut self.near];
        all.into_iter().chain(more).for_each(forget);
    }

    pub fn bytes(&self) -> u64 {
        let of = |is: &wgpu::Texture| {
            let each = is.format().block_copy_size(None).unwrap_or(0);
            u64::from(is.width()) * u64::from(is.height()) * u64::from(each)
        };
        let all = [&self.still, &self.moves, &self.ways];
        let more = [&self.far, &self.parts, &self.near];
        let all = all.into_iter().chain(more).flatten().map(of).sum::<u64>();
        all + self.things.as_ref().map_or(0, wgpu::Buffer::size)
    }

    /// Where to draw what is to be spread.
    pub fn still(&mut self, gpu: &Gpu, like: &wgpu::Texture) -> wgpu::TextureView {
        let (size, format) = (like.size(), like.format());
        kept(gpu, &mut self.still, (size, 1), format).create_view(&Default::default())
    }

    /// Spreads that onto `to`. `depth` says how far away everything is, with so many samples.
    /// Says how many bytes went to the card.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        work: &mut wgpu::CommandEncoder,
        (depth, samples): (&wgpu::TextureView, u32),
        how: &How,
        (list, meshes): (&List, &Meshes),
        to: &wgpu::TextureView,
    ) -> u64 {
        let Some(still) = &self.still else { return 0 };
        let size = still.size();
        let whole = |is: &wgpu::Texture| is.create_view(&Default::default());
        let still = whole(still);
        let mut tools = self.tools.borrow_mut();
        let tools = tools.get_or_insert_with(|| Tools::new(gpu));
        tools.ready(gpu, samples, to.texture().format());
        let Some(sampled) = tools.sampled.iter().find(|is| is.samples == samples) else {
            return 0;
        };

        let wide = how.numbers[7] as u32;
        let parts = wgpu::Extent3d {
            width: (size.width + how.before[0]).div_ceil(wide),
            height: (size.height + how.before[1]).div_ceil(wide),
            ..size
        };
        let moves = whole(kept(gpu, &mut self.moves, (size, 1), WAY));
        let ways = whole(kept(gpu, &mut self.ways, (size, 1), WAY));
        let far = whole(kept(gpu, &mut self.far, (size, 1), FAR));
        let part = whole(kept(gpu, &mut self.parts, (parts, 1), WAY));
        let near = whole(kept(gpu, &mut self.near, (parts, 1), WAY));
        let input = self.input.get_or_insert_with(|| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("streaks"),
                size: INPUT,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        gpu.queue.write_buffer(input, 0, &bytes(&how.numbers));

        // The things that move by themselves, in the order in which they are drawn.
        let (mut numbers, mut runs) = (Vec::new(), Vec::new());
        for run in &list.runs {
            let from = numbers.len();
            for at in run.all.clone() {
                let one = list.get(at as usize);
                let Some([first, last]) = one.way else {
                    continue;
                };
                for (place, (camera, axes)) in [one.place, first, last].iter().zip(&how.cameras) {
                    let at = subtract(place.at, camera.place.at);
                    numbers.extend(seen_from(axes, at));
                    for column in place.turn.columns() {
                        numbers.extend(seen_from(axes, column));
                    }
                }
            }
            if numbers.len() > from {
                let rows = [from, numbers.len()].map(|x| (x / NUMBERS) as u32);
                runs.push((list.get(run.like).mesh, rows[0]..rows[1]));
            }
        }
        let things = bytes(&numbers);
        let sent = things.len() as u64;
        if self.things.as_ref().is_none_or(|is| is.size() < sent) && sent > 0 {
            self.things = Some(gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("streaks"),
                size: sent.next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let view = wgpu::BindingResource::TextureView;
        let time = gpu.timed("streaks");
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            timestamp_writes: time.writes(),
            label: Some("moves"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &moves,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: STAYS,
                        ..wgpu::Color::TRANSPARENT
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if let Some(there) = self.things.as_ref().filter(|_| sent > 0) {
            gpu.queue.write_buffer(there, 0, &things);
            let group = group_of(
                gpu,
                &sampled.move_layout,
                &[(0, input.as_entire_binding()), (1, view(depth))],
            );
            let count = meshes.drawn()[0];
            pass.set_pipeline(&sampled.moves);
            pass.set_bind_group(0, &group, &[]);
            pass.set_vertex_buffer(1, there.slice(..));
            for (mesh, rows) in runs {
                meshes.draw(&mut pass, mesh, rows, false);
            }
            gpu.drew(meshes.drawn()[0] - count);
        }
        drop(pass);

        let mut pass = |pipeline: &wgpu::RenderPipeline,
                        group: &wgpu::BindGroup,
                        to: &[&wgpu::TextureView]| {
            let to = to.iter().map(|view| {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Default::default(),
                })
            });
            let time = gpu.timed("streaks");
            let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
                timestamp_writes: time.writes(),
                label: Some("streaks"),
                color_attachments: &to.collect::<Vec<_>>(),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
            gpu.drew(1);
        };
        let group = group_of(
            gpu,
            &sampled.layout,
            &[
                (0, input.as_entire_binding()),
                (1, view(depth)),
                (2, view(&moves)),
            ],
        );
        pass(&sampled.points, &group, &[&ways, &far]);
        let none = &tools.none;
        let group = |light, ways, far, longest| {
            let all = [(3, light), (4, ways), (5, far), (6, longest)];
            let all = all.map(|(n, is)| (n, view(is)));
            let [a, b, c, d] = all;
            group_of(
                gpu,
                &tools.layout,
                &[(0, input.as_entire_binding()), a, b, c, d],
            )
        };
        pass(&tools.parts, &group(none, &ways, none, none), &[&part]);
        pass(&tools.near, &group(none, none, none, &part), &[&near]);
        let format = to.texture().format();
        if let Some((_, pipeline)) = tools.streaks.iter().find(|(is, _)| *is == format) {
            pass(pipeline, &group(&still, &ways, &far, &near), &[to]);
        }
        sent + INPUT
    }
}

impl Tools {
    fn new(gpu: &Gpu) -> Self {
        let float = seen(wgpu::TextureSampleType::Float { filterable: false }, false);
        let mut all = vec![(0, number())];
        all.extend((3..7).map(|n| (n, float)));
        let layout = layout_of(gpu, &all);
        let shader = shader(gpu, "streaks", TEXT.into());
        let made = |point| pipeline(gpu, (&shader, &layout), (point, &[WAY]), &[]);
        let none = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("streaks"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FAR,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            sampled: Vec::new(),
            parts: made("kino_part"),
            near: made("kino_near"),
            streaks: Vec::new(),
            none: none.create_view(&Default::default()),
            layout,
            shader,
        }
    }

    /// Gets what is needed for these pictures, if it is not there.
    fn ready(&mut self, gpu: &Gpu, samples: u32, format: wgpu::TextureFormat) {
        if !self.sampled.iter().any(|is| is.samples == samples) {
            self.sampled.push(Sampled::new(gpu, samples));
        }
        if !self.streaks.iter().any(|(is, _)| *is == format) {
            let of = (&self.shader, &self.layout);
            let made = pipeline(gpu, of, ("kino_streak", &[format]), &[]);
            self.streaks.push((format, made));
        }
    }
}

impl Sampled {
    fn new(gpu: &Gpu, samples: u32) -> Self {
        let depth = (1, seen(wgpu::TextureSampleType::Depth, samples > 1));
        let float = seen(wgpu::TextureSampleType::Float { filterable: false }, false);
        let layout = layout_of(gpu, &[(0, number()), depth, (2, float)]);
        let text = match samples {
            1 => TEXT.to_owned(),
            _ => TEXT.replace("texture_depth_2d", "texture_depth_multisampled_2d"),
        };
        let shader = shader(gpu, "streaks", text);
        let count = [("kino_samples", f64::from(samples))];
        let of = (&shader, &layout);
        let points = pipeline(gpu, of, ("kino_point", &[WAY, FAR]), &count);
        let move_layout = layout_of(gpu, &[(0, number()), depth]);
        Self {
            samples,
            moves: moves(gpu, &shader, &move_layout, &count),
            move_layout,
            layout,
            points,
        }
    }
}

/// What draws the ways of things.
fn moves(
    gpu: &Gpu,
    shader: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    constants: &[(&str, f64)],
) -> wgpu::RenderPipeline {
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("streaks"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    let options = wgpu::PipelineCompilationOptions {
        constants,
        ..Default::default()
    };
    let point = wgpu::vertex_attr_array![0 => Float32x3];
    let thing: Vec<_> = (0..NUMBERS as u32 / 3)
        .map(|n| wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: u64::from(n) * 12,
            shader_location: n + 1,
        })
        .collect();
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("streaks"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("kino_place"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: 32,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &point,
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: NUMBERS as u64 * 4,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &thing,
                    }),
                ],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("kino_move"),
                compilation_options: options,
                targets: &[Some(WAY.into())],
            }),
            multiview_mask: None,
            cache: None,
        })
}
