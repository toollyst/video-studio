//! The last step of a picture: from how much light there is to the colours of a screen.
//!
//! Everything before works with light as it is, in a picture of its own. What is drawn into
//! that one goes through this step. What should keep its colours, such as titles and handles,
//! is drawn onto the finished picture afterwards.

use std::sync::{Arc, Mutex, PoisonError};

mod aces2;
mod agx;
mod grade;

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests;

use aces2::{ACES2, Aces2};
use kino_frame::{Behind, Finish, Moment, Transform};
use kino_gpu::{Gpu, wgpu};
use kino_math::color::{AP1, REC709, Rows, between, on_screen, through};

/// What light is drawn in.
pub const LIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

const CODE: &str = kino_shade::wgsl!("finish.wgsl");
const NUMBERS: u64 = 272;
const ACES_NUMBERS: u64 = 224 + 16 * (aces2::ROWS as u64 + 91);

/// The colour that a point of a picture gets, from 0 to 1 for red, green and blue. `light` is
/// ACEScg. The shader does the same with less exact numbers.
#[must_use]
pub fn finish(light: [f64; 3], how: &Finish) -> [f64; 3] {
    let light = through(&grade::balance(how), light);
    let light = if how.compress {
        grade::compress(light)
    } else {
        light
    };
    let light = grade::contrast(light.map(|x| x.max(0.0)), how.contrast);
    let light = match how.transform {
        Transform::Plain => through(&between(AP1, REC709), light),
        Transform::Aces2 => ACES2.linear(light),
        Transform::Agx => agx::linear(light),
    };
    light.map(|x| on_screen(x.clamp(0.0, 1.0)))
}

/// What a picture is drawn in that says how much light there is at each point, and less than
/// nothing where only the colour behind everything is. 1 is white.
pub const METER: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;

/// Puts one more picture into a mean of several, by as much as it counts.
const MIXED: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::Constant,
    dst_factor: wgpu::BlendFactor::OneMinusConstant,
    operation: wgpu::BlendOperation::Add,
};

/// The format of the picture, the transform, whether strong colours are pulled in, whether the
/// contrast changes, and whether there are stripes.
type Way = (wgpu::TextureFormat, Transform, bool, bool, bool);

type Pipelines = Vec<(Way, wgpu::RenderPipeline)>;

/// Finishes pictures on the card. It keeps a picture for the light, so pictures of another size
/// are better drawn with [`Finishing::another`].
pub struct Finishing {
    shader: wgpu::ShaderModule,
    bindings: wgpu::BindGroupLayout,
    /// One for every way to finish, made when it is needed first. Cards that work out every
    /// branch of a shader would be slow with one for all.
    pipelines: Arc<Mutex<Pipelines>>,
    input: wgpu::Buffer,
    aces: wgpu::Buffer,
    light: Option<(wgpu::Texture, wgpu::BindGroup)>,
    /// The mean of several pictures of the same moment.
    mean: Option<(wgpu::Texture, wgpu::BindGroup)>,
}

impl Finishing {
    /// Gets ready.
    #[must_use]
    pub fn new(gpu: &Gpu) -> Self {
        let numbers = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let light = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let entries = [(0, numbers), (1, light), (2, numbers)];
        let entries = entries.map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        });
        let layout = wgpu::BindGroupLayoutDescriptor {
            label: Some("finish"),
            entries: &entries,
        };
        let [input, aces] = [NUMBERS, ACES_NUMBERS].map(|size| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("finish"),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        Self {
            shader: shader(gpu, CODE),
            bindings: gpu.device.create_bind_group_layout(&layout),
            pipelines: Arc::default(),
            input,
            aces,
            light: None,
            mean: None,
        }
    }

    /// One for pictures of another size. All the rest is there only once.
    #[must_use]
    pub fn another(&self) -> Self {
        Self {
            shader: self.shader.clone(),
            bindings: self.bindings.clone(),
            pipelines: self.pipelines.clone(),
            input: self.input.clone(),
            aces: self.aces.clone(),
            light: None,
            mean: None,
        }
    }

    /// The way to finish, which is made when nobody needed it before.
    fn ready(&self, gpu: &Gpu, way: Way) -> wgpu::RenderPipeline {
        let all = self.pipelines.lock();
        let mut all = all.unwrap_or_else(PoisonError::into_inner);
        if let Some((_, pipeline)) = all.iter().find(|(is, _)| *is == way) {
            return pipeline.clone();
        }
        if way.1 == Transform::Aces2 {
            let numbers = bytes(&aces_numbers(&ACES2));
            gpu.queue.write_buffer(&self.aces, 0, &numbers);
        }
        let pipeline = self.pipeline(gpu, way);
        all.push((way, pipeline.clone()));
        pipeline
    }

    fn pipeline(&self, gpu: &Gpu, way: Way) -> wgpu::RenderPipeline {
        let (format, transform, strong, contrasts, stripes) = way;
        let layout = gpu
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("finish"),
                bind_group_layouts: &[Some(&self.bindings)],
                ..Default::default()
            });
        // Whoever does not use ACES 2.0 does not wait until its shader is read.
        let aces2 = || shader(gpu, &[CODE, kino_shade::wgsl!("aces2.wgsl")].concat());
        let (shader, point) = match transform {
            _ if format == METER => (&self.shader, "meter"),
            _ if format == LIGHT => (&self.shader, "same"),
            Transform::Plain => (&self.shader, "plain"),
            Transform::Aces2 => (&aces2(), "aces2"),
            Transform::Agx => (&self.shader, "agx"),
        };
        let constants = [
            ("strong", f64::from(u8::from(strong))),
            ("contrasts", f64::from(u8::from(contrasts))),
            ("stripes", f64::from(u8::from(stripes))),
        ];
        gpu.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("finish"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: Some("corner"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: Some(point),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    },
                    targets: &[Some(wgpu::ColorTargetState {
                        blend: (format == LIGHT).then_some(wgpu::BlendState {
                            color: MIXED,
                            alpha: MIXED,
                        }),
                        ..format.into()
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
    }

    /// Lets `before` draw the light of `moment`, and makes the picture on `view` of it. Where
    /// `before` leaves an opacity of 0, the picture has the colour that is behind everything.
    /// When this is the `n`th picture of the same moment, it is the mean of all since number 0.
    pub fn draw<T>(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        moment: &Moment,
        n: Option<u32>,
        before: impl FnOnce(&wgpu::TextureView) -> T,
    ) -> T {
        let how = &moment.finish;
        let format = view.texture().format();
        let contrasts = how.contrast != 1.0;
        let way = (format, how.transform, how.compress, contrasts, how.stripes);
        let pipeline = self.ready(gpu, way);
        let input = bytes(&numbers(moment));
        gpu.queue.write_buffer(&self.input, 0, &input);
        let size = view.texture().size();
        let fits = self.light.take().filter(|(light, _)| light.size() == size);
        let light = fits.unwrap_or_else(|| self.light_of(gpu, size));
        // Clones are the same thing on the card.
        let (light, bindings) = &self.light.insert(light).clone();
        let result = before(&light.create_view(&Default::default()));

        let mut work = gpu.device.create_command_encoder(&Default::default());
        let mut whole = |view: &wgpu::TextureView, pipeline, bindings, load, counts: f64| {
            let time = gpu.timed("finish");
            gpu.drew(1);
            let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
                timestamp_writes: time.writes(),
                label: Some("finish"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let [r, g, b, a] = [counts; 4];
            pass.set_blend_constant(wgpu::Color { r, g, b, a });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        let Some(n) = n else {
            if let Some((mean, _)) = self.mean.take() {
                mean.destroy();
            }
            whole(view, &pipeline, bindings, clear, 1.0);
            gpu.queue.submit([work.finish()]);
            return result;
        };
        let mean = self.mean.take().filter(|(mean, _)| mean.size() == size);
        let mean = mean.unwrap_or_else(|| self.light_of(gpu, size));
        let mixes = self.ready(gpu, (LIGHT, Transform::Plain, false, false, false));
        let view_of = mean.0.create_view(&Default::default());
        let load = if n == 0 { clear } else { wgpu::LoadOp::Load };
        whole(&view_of, &mixes, bindings, load, 1.0 / f64::from(n + 1));
        whole(view, &pipeline, &mean.1, clear, 1.0);
        self.mean = Some(mean);
        gpu.queue.submit([work.finish()]);
        result
    }

    /// How many bytes the picture for the light has on the card.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        let of = |light: &wgpu::Texture| u64::from(light.width()) * u64::from(light.height()) * 8;
        let all = [&self.light, &self.mean].into_iter().flatten();
        all.map(|(light, _)| of(light)).sum()
    }

    /// A picture for the light, and what the shader sees of it.
    fn light_of(&self, gpu: &Gpu, size: wgpu::Extent3d) -> (wgpu::Texture, wgpu::BindGroup) {
        let light = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("light"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: LIGHT,
            // Copying into it is only for tests.
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = light.create_view(&Default::default());
        let resources = [
            self.input.as_entire_binding(),
            wgpu::BindingResource::TextureView(&view),
            self.aces.as_entire_binding(),
        ];
        let entries: Vec<_> = resources
            .into_iter()
            .zip(0..)
            .map(|(resource, binding)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let bindings = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("finish"),
            layout: &self.bindings,
            entries: &entries,
        });
        (light, bindings)
    }
}

fn shader(gpu: &Gpu, code: &str) -> wgpu::ShaderModule {
    gpu.device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("finish"),
            source: wgpu::ShaderSource::Wgsl(code.into()),
        })
}

fn rows(of: &Rows) -> impl Iterator<Item = f32> {
    let rows = of.iter();
    rows.flat_map(|[x, y, z]| [*x as f32, *y as f32, *z as f32, 0.0])
}

/// What the shader calls `Input`.
fn numbers(moment: &Moment) -> Vec<f32> {
    let how = &moment.finish;
    let [before, behind] = agx::mixing();
    let matrices = [grade::balance(how), between(AP1, REC709), before, behind];
    let mut all: Vec<f32> = matrices.iter().flat_map(rows).collect();
    all.extend(agx::curve().map(|x| x as f32));
    let color = match moment.background {
        Behind::Screen(color) if color.iter().all(|x| x.is_finite()) => {
            color.map(|x| on_screen(f64::from(x).clamp(0.0, 1.0)))
        }
        _ => [0.0; 3],
    };
    let [free, over] = grade::pull();
    all.extend(rows(&[free, over, color]));
    all.push(how.contrast as f32);
    all
}

/// What the shader calls `Aces`.
fn aces_numbers(aces: &Aces2) -> Vec<f32> {
    let (from, to, [slope, half]) = (&aces.from, &aces.to, aces.curve);
    let matrices = [&from.cones, &from.axes, &to.axes_back, &to.cones_back];
    let mut all: Vec<f32> = matrices.into_iter().flat_map(rows).collect();
    let (middle, chroma) = (aces.middle, aces.chroma);
    let numbers = [
        to.lightness,
        to.white,
        to.level,
        slope,
        half,
        middle,
        chroma,
        0.0,
    ];
    all.extend(numbers.map(|x| x as f32));
    all.extend(aces.cusps.as_flattened().iter().map(|x| *x as f32));
    all.extend(aces.reach.iter().map(|x| *x as f32));
    all
}

fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|x| x.to_le_bytes()).collect()
}
