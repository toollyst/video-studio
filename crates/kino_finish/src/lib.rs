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
const NUMBERS: u64 = 288;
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
    let light = grade::contrast(light.map(|x| x.max(0.0)), how.contrast, how.middle);
    let light = match how.transform {
        Transform::Plain => through(&between(AP1, REC709), light),
        Transform::Aces2 => ACES2.linear(light),
        Transform::Agx => agx::linear(light),
    };
    light.map(|x| on_screen(x.clamp(0.0, 1.0)))
}

/// What a picture is drawn in that says how much light there is at each point, where 1 is white,
/// and how much of the point that is. The rest of it is a colour behind everything, or that of a
/// fog in front.
pub const METER: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;

/// How much is left of what is behind everything, where a fog with a colour of its own lies over
/// it: 1 where all of it is seen, and 0 where something stands there.
const LEFT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

/// Which one of several pictures that become one comes next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Nth {
    /// The first is number 0.
    pub n: u32,
    /// Whether the mean of all so far is to be seen. Until then nothing happens to the view.
    pub shown: bool,
}

/// Puts one more picture into a mean of several, by as much as it counts.
const MIXED: wgpu::BlendComponent = wgpu::BlendComponent {
    src_factor: wgpu::BlendFactor::Constant,
    dst_factor: wgpu::BlendFactor::OneMinusConstant,
    operation: wgpu::BlendOperation::Add,
};

/// What the mean of many pictures of the light and of [`LEFT`] is kept in. Of half as many bits,
/// what one of hundreds of them adds is less than the smallest step.
fn means(gpu: &Gpu) -> [wgpu::TextureFormat; 2] {
    let features = gpu.device.features();
    match features.contains(wgpu::Features::FLOAT32_BLENDABLE) {
        true => [
            wgpu::TextureFormat::Rgba32Float,
            wgpu::TextureFormat::R32Float,
        ],
        // Not every card can add to those.
        false => [LIGHT, LEFT],
    }
}

/// The format of the picture, the transform, or none for a mean, whether strong colours are pulled in, whether the
/// contrast changes, whether there are stripes, whether something is seen through a fog with a
/// colour of its own, and whether the picture stays open where nothing is.
type Way = (wgpu::TextureFormat, Option<Transform>, [bool; 5]);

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
    light: Option<Lit>,
    /// The mean of several pictures of the same moment.
    mean: Option<Lit>,
    is_open: bool,
}

/// A picture for the light, one for what is left of what is behind everything when that is needed,
/// and what the shader sees of them.
#[derive(Clone)]
struct Lit(wgpu::Texture, Option<wgpu::Texture>, wgpu::BindGroup);

impl Lit {
    /// Whether it can be used for pictures of this size.
    fn fits(&self, size: wgpu::Extent3d, through: bool) -> bool {
        self.0.size() == size && self.1.is_some() == through
    }

    /// A browser keeps what is only dropped until it clears away.
    fn forget(self) {
        self.0.destroy();
        if let Some(left) = self.1 {
            left.destroy();
        }
    }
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
        let entries = [(0, numbers), (1, light), (2, numbers), (3, light)];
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
            is_open: false,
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
            is_open: false,
        }
    }

    /// Whether the next pictures have an opacity instead of a colour behind everything. Each point
    /// has the colour of what is there, however little of the point that fills: whoever lays the
    /// picture over a colour gets the one that has it behind everything.
    pub fn set_open(&mut self, is_open: bool) {
        self.is_open = is_open;
    }

    /// The way to finish, which is made when nobody needed it before.
    fn ready(&self, gpu: &Gpu, way: Way) -> wgpu::RenderPipeline {
        let all = self.pipelines.lock();
        let mut all = all.unwrap_or_else(PoisonError::into_inner);
        if let Some((_, pipeline)) = all.iter().find(|(is, _)| *is == way) {
            return pipeline.clone();
        }
        if way.1 == Some(Transform::Aces2) {
            let numbers = bytes(&aces_numbers(&ACES2));
            gpu.queue.write_buffer(&self.aces, 0, &numbers);
        }
        let pipeline = self.pipeline(gpu, way);
        all.push((way, pipeline.clone()));
        pipeline
    }

    fn pipeline(&self, gpu: &Gpu, way: Way) -> wgpu::RenderPipeline {
        let (format, transform, [strong, contrasts, stripes, through, open]) = way;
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
            None => match format.components() {
                1 => (&self.shader, "same_left"),
                _ => (&self.shader, "same"),
            },
            Some(Transform::Plain) => (&self.shader, "plain"),
            Some(Transform::Aces2) => (&aces2(), "aces2"),
            Some(Transform::Agx) => (&self.shader, "agx"),
        };
        let constants = [
            ("strong", f64::from(u8::from(strong))),
            ("contrasts", f64::from(u8::from(contrasts))),
            ("stripes", f64::from(u8::from(stripes))),
            ("through", f64::from(u8::from(through))),
            ("open", f64::from(u8::from(open))),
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
                        blend: transform.is_none().then_some(wgpu::BlendState {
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
    /// `before` leaves an opacity of 0, the picture has the colour that is behind everything, or
    /// that of a fog which has one. When both have a colour, `before` gets a second picture, for
    /// how much is left there of the one behind everything.
    /// When this is the `n`th of several pictures, it is the mean of all since number 0.
    pub fn draw<T>(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        moment: &Moment,
        nth: Option<Nth>,
        before: impl FnOnce(&wgpu::TextureView, Option<&wgpu::TextureView>) -> T,
    ) -> T {
        let how = &moment.finish;
        let format = view.texture().format();
        let contrasts = how.contrast != 1.0;
        let fog = moment.seen_fog().is_some_and(|fog| fog.color.is_some());
        let through = colors(moment)[1].is_some() || self.is_open && fog;
        let is = [how.compress, contrasts, how.stripes, through, self.is_open];
        let way = (format, Some(how.transform), is);
        let pipeline = self.ready(gpu, way);
        let input = bytes(&numbers(moment));
        gpu.queue.write_buffer(&self.input, 0, &input);
        let size = view.texture().size();
        let fits = self.light.take().filter(|light| light.fits(size, through));
        let light = fits.unwrap_or_else(|| self.light_of(gpu, size, through, [LIGHT, LEFT]));
        // Clones are the same thing on the card.
        let Lit(light, left, bindings) = &self.light.insert(light).clone();
        let view_of = |of: &wgpu::Texture| of.create_view(&Default::default());
        let result = before(&view_of(light), left.as_ref().map(view_of).as_ref());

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
        let Some(Nth { n, shown }) = nth else {
            if let Some(mean) = self.mean.take() {
                mean.forget();
            }
            whole(view, &pipeline, bindings, clear, 1.0);
            gpu.queue.submit([work.finish()]);
            return result;
        };
        let mean = self.mean.take().filter(|mean| mean.fits(size, through));
        // One of another kind begins again.
        let begins = n == 0 || mean.is_none();
        let formats = means(gpu);
        let mean = mean.unwrap_or_else(|| self.light_of(gpu, size, through, formats));
        let load = if begins { clear } else { wgpu::LoadOp::Load };
        let mixes = |format| self.ready(gpu, (format, None, [false; 5]));
        let (light, left) = (
            mixes(formats[0]),
            mean.1.as_ref().map(|left| (left, mixes(formats[1]))),
        );
        let part = if begins { 1.0 } else { 1.0 / f64::from(n + 1) };
        whole(&view_of(&mean.0), &light, bindings, load, part);
        if let Some((to, mixes)) = &left {
            whole(&view_of(to), mixes, bindings, load, part);
        }
        if shown {
            whole(view, &pipeline, &mean.2, clear, 1.0);
        }
        self.mean = Some(mean);
        gpu.queue.submit([work.finish()]);
        result
    }

    /// How many bytes the picture for the light has on the card.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        let of = |is: &wgpu::Texture| {
            let bytes = is.format().block_copy_size(None).unwrap_or(0);
            u64::from(is.width()) * u64::from(is.height()) * u64::from(bytes)
        };
        let all = [&self.light, &self.mean].into_iter().flatten();
        all.map(|Lit(light, left, _)| of(light) + left.as_ref().map_or(0, of))
            .sum()
    }

    fn light_of(
        &self,
        gpu: &Gpu,
        size: wgpu::Extent3d,
        through: bool,
        formats: [wgpu::TextureFormat; 2],
    ) -> Lit {
        let texture = |format| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("light"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                // Copying into it is only for tests.
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let (light, left) = (texture(formats[0]), through.then(|| texture(formats[1])));
        let view = light.create_view(&Default::default());
        // Where nobody looks at it anything can stand.
        let seen = left.as_ref().unwrap_or(&light);
        let seen = seen.create_view(&Default::default());
        let resources = [
            self.input.as_entire_binding(),
            wgpu::BindingResource::TextureView(&view),
            self.aces.as_entire_binding(),
            wgpu::BindingResource::TextureView(&seen),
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
        Lit(light, left, bindings)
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

/// The colour that is on the screen where no light is, and what is seen through it when that is a
/// fog with a colour of its own and a colour is behind everything too.
fn colors(moment: &Moment) -> [Option<[f32; 3]>; 2] {
    let fog = moment.seen_fog().and_then(|fog| fog.color);
    let behind = match moment.background {
        Behind::Screen(color) => Some(color),
        _ => None,
    };
    if fog.is_some() {
        [fog, behind]
    } else {
        [behind, None]
    }
}

/// What the shader calls `Input`.
fn numbers(moment: &Moment) -> Vec<f32> {
    let how = &moment.finish;
    let [before, behind] = agx::mixing();
    let matrices = [grade::balance(how), between(AP1, REC709), before, behind];
    let mut all: Vec<f32> = matrices.iter().flat_map(rows).collect();
    all.extend(agx::curve().map(|x| x as f32));
    let [near, far] = colors(moment).map(|color| {
        let color = color.filter(|color| color.iter().all(|x| x.is_finite()));
        let color = color.unwrap_or_default();
        color.map(|x| on_screen(f64::from(x).clamp(0.0, 1.0)))
    });
    let [free, over] = grade::pull();
    all.extend(rows(&[free, over, near]));
    all.extend(rows(&[far, [0.0; 3], [0.0; 3]]).take(4));
    all.extend([how.contrast, how.middle].map(|x| x as f32));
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
