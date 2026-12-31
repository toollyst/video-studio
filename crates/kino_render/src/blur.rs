//! Blurs what a lens does not see sharp.

use std::cell::RefCell;
use std::rc::Rc;

use kino_frame::Camera;
use kino_gpu::{Gpu, wgpu};

use crate::paints::shader;
use crate::scene_pass::{bytes, forget, kept};

const INPUT: u64 = 48;
const LIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const ONE: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;
/// What is behind, what is in front, how much there is of both, and how wide the circles are.
const APART: [wgpu::TextureFormat; 4] = [LIGHT; 4];
/// How often half as many points stand for the picture. A point of the last is 32 wide.
const LEVELS: u32 = 6;

struct Tools {
    /// For pictures with one sample at every point, or with more.
    circles: [Option<(wgpu::BindGroupLayout, wgpu::RenderPipeline)>; 2],
    layout: wgpu::BindGroupLayout,
    shader: wgpu::ShaderModule,
    apart: wgpu::RenderPipeline,
    half: wgpu::RenderPipeline,
    reach: wgpu::RenderPipeline,
    gather: wgpu::RenderPipeline,
    together: Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>,
    sampler: wgpu::Sampler,
    none: wgpu::TextureView,
}

/// What it takes to blur one picture.
#[derive(Default)]
pub(crate) struct Drawn {
    tools: Rc<RefCell<Option<Tools>>>,
    input: Option<wgpu::Buffer>,
    /// The picture as it is when all is sharp.
    sharp: Option<wgpu::Texture>,
    circles: Option<wgpu::Texture>,
    apart: [Option<wgpu::Texture>; 4],
    reach: Option<wgpu::Texture>,
    gathered: [Option<wgpu::Texture>; 3],
}

/// How a picture is blurred.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct How {
    /// Half of a circle in points of the picture, for what is endlessly far away, and what each
    /// 1 of depth adds to that.
    circle: [f64; 2],
    /// The widest.
    most: f64,
    /// At how many places every point looks.
    places: u32,
    /// By how much they are turned.
    turned: f64,
}

impl How {
    /// `None` when nobody would see it.
    pub fn of(
        camera: &Camera,
        size: wgpu::Extent3d,
        (places, widest, n): (u32, f64, u32),
    ) -> Option<Self> {
        let aspect = f64::from(size.width) / f64::from(size.height);
        let circle = camera.circles(aspect).filter(|_| places > 0)?;
        let points = f64::from(size.width) / 2.0;
        let points = points * camera.blurs;
        let circle = [circle[0] * points, circle[1] * points / camera.near];
        let most = widest * f64::from(size.height);
        let largest = circle[0].abs().max((circle[0] + circle[1]).abs());
        let fine = circle.iter().all(|x| x.is_finite()) && largest.min(most) >= 0.5;
        // Parts of a turn that never come back.
        let turned = f64::from(n) * 0.754_877_666_246_692_8 % 1.0;
        fine.then_some(Self {
            circle,
            most,
            places,
            turned: turned * std::f64::consts::TAU,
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

    fn all(&mut self) -> impl Iterator<Item = &mut Option<wgpu::Texture>> {
        let one = [&mut self.sharp, &mut self.circles, &mut self.reach];
        one.into_iter()
            .chain(&mut self.apart)
            .chain(&mut self.gathered)
    }

    pub fn forget(&mut self) {
        self.all().for_each(forget);
    }

    pub fn bytes(&self) -> u64 {
        let of = |is: &wgpu::Texture| {
            let each = is.format().block_copy_size(None).unwrap_or(0);
            let points = u64::from(is.width()) * u64::from(is.height()) * u64::from(each);
            if is.mip_level_count() > 1 {
                points * 4 / 3
            } else {
                points
            }
        };
        let one = [&self.sharp, &self.circles, &self.reach];
        let all = one.into_iter().chain(&self.apart).chain(&self.gathered);
        all.flatten().map(of).sum()
    }

    /// Where to draw what is to be blurred.
    pub fn sharp(&mut self, gpu: &Gpu, like: &wgpu::Texture) -> wgpu::TextureView {
        let (size, format) = (like.size(), like.format());
        kept(gpu, &mut self.sharp, (size, 1), format).create_view(&Default::default())
    }

    /// Blurs that onto `to`. `depth` says how far away everything is, with so many samples.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        work: &mut wgpu::CommandEncoder,
        (depth, samples): (&wgpu::TextureView, u32),
        how: How,
        to: &wgpu::TextureView,
    ) {
        let Some(sharp) = &self.sharp else { return };
        let size = sharp.size();
        let sharp = sharp.create_view(&Default::default());
        let mut tools = self.tools.borrow_mut();
        let tools = tools.get_or_insert_with(|| Tools::new(gpu));
        tools.ready(gpu, samples, to.texture().format());

        // So that half of it is always exactly half.
        let half = [size.width, size.height].map(|side| side.div_ceil(2));
        let [width, height] = half.map(|side| side.next_multiple_of(1 << (LEVELS - 1)));
        let wide = wgpu::Extent3d {
            width,
            height,
            ..size
        };
        let parts = wgpu::Extent3d {
            width: width.div_ceil(8),
            height: height.div_ceil(8),
            ..size
        };
        let whole = |is: &wgpu::Texture| is.create_view(&Default::default());
        let circles = whole(kept(gpu, &mut self.circles, (size, 1), ONE));
        let reach = whole(kept(gpu, &mut self.reach, (parts, 1), ONE));
        let mut apart = Vec::new();
        for (there, format) in self.apart.iter_mut().zip(APART) {
            apart.push(levels(gpu, there, wide, format).clone());
        }
        let level = |n: u32| {
            let view = wgpu::TextureViewDescriptor {
                base_mip_level: n,
                mip_level_count: Some(1),
                ..Default::default()
            };
            let all = apart.iter().map(|is| is.create_view(&view));
            all.collect::<Vec<_>>()
        };
        let mut gathered = Vec::new();
        for there in &mut self.gathered {
            gathered.push(whole(kept(gpu, there, (wide, 1), LIGHT)));
        }

        let input = self.input.get_or_insert_with(|| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("blur"),
                size: INPUT,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let [far, deep] = how.circle.map(|x| x as f32);
        let points = [size.width, size.height, half[0], half[1]].map(|x| x as f32);
        let mut numbers = vec![far, deep, how.most as f32, how.places as f32];
        numbers.extend(points);
        numbers.extend([how.turned as f32, 0.0, 0.0, 0.0]);
        gpu.queue.write_buffer(input, 0, &bytes(&numbers));

        let mut pass =
            |pipeline: &wgpu::RenderPipeline, group: &wgpu::BindGroup, to: &[wgpu::TextureView]| {
                let to = to.iter().map(|view| {
                    Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: Default::default(),
                    })
                });
                let time = gpu.timed("blur");
                let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
                    timestamp_writes: time.writes(),
                    label: Some("blur"),
                    color_attachments: &to.collect::<Vec<_>>(),
                    ..Default::default()
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
                pass.draw(0..3, 0..1);
                gpu.drew(1);
            };
        if let Some((layout, pipeline)) = &tools.circles[usize::from(samples > 1)] {
            let group = group_of(
                gpu,
                layout,
                &[
                    (0, input.as_entire_binding()),
                    (1, wgpu::BindingResource::TextureView(depth)),
                ],
            );
            pass(pipeline, &group, std::slice::from_ref(&circles));
        }
        // What is in the last four is another one each time.
        let group = |light: &wgpu::TextureView, all: [&wgpu::TextureView; 4], reach| {
            let view = wgpu::BindingResource::TextureView;
            let [far, near, much, most] = all;
            group_of(
                gpu,
                &tools.layout,
                &[
                    (0, input.as_entire_binding()),
                    (2, view(light)),
                    (3, view(&circles)),
                    (4, view(far)),
                    (5, view(near)),
                    (6, view(much)),
                    (7, view(most)),
                    (8, view(reach)),
                    (9, wgpu::BindingResource::Sampler(&tools.sampler)),
                ],
            )
        };
        let none = &tools.none;
        pass(&tools.apart, &group(&sharp, [none; 4], none), &level(0));
        for n in 1..LEVELS {
            let from = level(n - 1);
            let from = [&from[0], &from[1], &from[2], &from[3]];
            pass(&tools.half, &group(none, from, none), &level(n));
        }
        let all: Vec<_> = apart.iter().map(whole).collect();
        let from = [&all[0], &all[1], &all[2], &all[3]];
        pass(
            &tools.reach,
            &group(none, from, none),
            std::slice::from_ref(&reach),
        );
        pass(&tools.gather, &group(none, from, &reach), &gathered);
        let from = [&gathered[0], &gathered[1], &gathered[2], none];
        let format = to.texture().format();
        if let Some((_, pipeline)) = tools.together.iter().find(|(is, _)| *is == format) {
            pass(
                pipeline,
                &group(&sharp, from, &reach),
                std::slice::from_ref(to),
            );
        }
    }
}

pub(crate) fn group_of(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    all: &[(u32, wgpu::BindingResource<'_>)],
) -> wgpu::BindGroup {
    let entries = all.iter().map(|(binding, resource)| wgpu::BindGroupEntry {
        binding: *binding,
        resource: resource.clone(),
    });
    gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("blur"),
        layout,
        entries: &entries.collect::<Vec<_>>(),
    })
}

/// One with all its levels.
fn levels<'a>(
    gpu: &Gpu,
    there: &'a mut Option<wgpu::Texture>,
    size: wgpu::Extent3d,
    format: wgpu::TextureFormat,
) -> &'a wgpu::Texture {
    if there.as_ref().is_some_and(|is| is.size() != size) {
        forget(there);
    }
    there.get_or_insert_with(|| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("blur"),
            size,
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    })
}

const TEXT: &str = kino_shade::wgsl!("blur.wgsl");

pub(crate) fn number() -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

pub(crate) fn seen(sample_type: wgpu::TextureSampleType, multisampled: bool) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled,
    }
}

pub(crate) fn layout_of(gpu: &Gpu, all: &[(u32, wgpu::BindingType)]) -> wgpu::BindGroupLayout {
    let entries = all.iter().map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
        binding: *binding,
        visibility: match ty {
            wgpu::BindingType::Buffer { .. } => wgpu::ShaderStages::VERTEX_FRAGMENT,
            _ => wgpu::ShaderStages::FRAGMENT,
        },
        ty: *ty,
        count: None,
    });
    let entries: Vec<_> = entries.collect();
    gpu.device
        .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blur"),
            entries: &entries,
        })
}

impl Tools {
    fn new(gpu: &Gpu) -> Self {
        let float = seen(wgpu::TextureSampleType::Float { filterable: true }, false);
        let mut all = vec![(0, number())];
        all.extend((2..9).map(|n| (n, float)));
        let evenly = wgpu::SamplerBindingType::Filtering;
        all.push((9, wgpu::BindingType::Sampler(evenly)));
        let layout = layout_of(gpu, &all);
        let shader = shader(gpu, "blur", TEXT.into());
        let made = |point, targets: &[wgpu::TextureFormat]| {
            pipeline(gpu, (&shader, &layout), (point, targets), &[])
        };
        let none = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("blur"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: ONE,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            circles: [None, None],
            apart: made("kino_apart", &APART),
            half: made("kino_half", &APART),
            reach: made("kino_reaches", &[ONE]),
            gather: made("kino_gather", &[LIGHT; 3]),
            together: Vec::new(),
            sampler: crate::around::evenly(gpu),
            none: none.create_view(&Default::default()),
            layout,
            shader,
        }
    }

    /// Gets what is needed for these pictures, if it is not there.
    fn ready(&mut self, gpu: &Gpu, samples: u32, format: wgpu::TextureFormat) {
        self.circles[usize::from(samples > 1)].get_or_insert_with(|| {
            let depth = seen(wgpu::TextureSampleType::Depth, samples > 1);
            let layout = layout_of(gpu, &[(0, number()), (1, depth)]);
            let text = match samples {
                1 => TEXT.to_owned(),
                _ => TEXT.replace("texture_depth_2d", "texture_depth_multisampled_2d"),
            };
            let shader = shader(gpu, "blur", text);
            let count = [("kino_samples", f64::from(samples))];
            let made = pipeline(gpu, (&shader, &layout), ("kino_circle", &[ONE]), &count);
            (layout, made)
        });
        if !self.together.iter().any(|(is, _)| *is == format) {
            let of = (&self.shader, &self.layout);
            let made = pipeline(gpu, of, ("kino_together", &[format]), &[]);
            self.together.push((format, made));
        }
    }
}

pub(crate) fn pipeline(
    gpu: &Gpu,
    (shader, layout): (&wgpu::ShaderModule, &wgpu::BindGroupLayout),
    (point, targets): (&str, &[wgpu::TextureFormat]),
    constants: &[(&str, f64)],
) -> wgpu::RenderPipeline {
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("blur"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
    let options = wgpu::PipelineCompilationOptions {
        constants,
        ..Default::default()
    };
    let targets = targets.iter().map(|format| Some((*format).into()));
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blur"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("kino_corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(point),
                compilation_options: options,
                targets: &targets.collect::<Vec<_>>(),
            }),
            multiview_mask: None,
            cache: None,
        })
}
