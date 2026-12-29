use std::cell::RefCell;
use std::collections::BTreeMap;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Wake, Waker};

use kino_frame::PaintKey;
use kino_gpu::{Gpu, wgpu};
use kino_shade::{CHECKS, LIGHT, PLAIN, Paint, Programs, SPLIT_SIDE, Wrong, split};

use crate::pictures::{Blank, primaries};
use crate::scene_pass::{POINT, THING, THING_BYTES};
use crate::shadows;

/// What draws, for every paint.
pub(crate) static REST: LazyLock<String> =
    LazyLock::new(|| primaries() + kino_shade::wgsl!("scene_pass.wgsl"));

/// A paint that cannot be used. Things that have it are grey squares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrongPaint {
    /// What the paint is called.
    pub name: String,
    /// The line in its text. The first one is 1.
    pub line: u32,
    /// What is wrong there.
    pub why: String,
}

type Answer = Pin<Box<dyn Future<Output = Option<Wrong>>>>;

/// How far a paint is.
enum State {
    /// The card reads it, and will say whether it is good.
    Waiting(Answer, wgpu::RenderPipeline),
    Ready(Ready),
    Wrong(Wrong),
}

/// What draws surfaces with a paint: those without pictures, and those with. There is only one for
/// the others once somebody needs it.
#[derive(Clone)]
pub(crate) struct Ready {
    pub(crate) bare: wgpu::RenderPipeline,
    pub(crate) pictured: Option<wgpu::RenderPipeline>,
}

/// What is drawn of things instead of their colours.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Draws {
    /// How far away they are, and nothing else.
    Depth,
    /// The first of the two numbers that each has on its surface.
    Number,
}

/// Paints on the card. All copies are the same.
#[derive(Clone)]
pub(crate) struct Paints(Rc<Shared>);

/// What draws no colours for one of [`All::made`], or for all that push nothing.
type Place = ((Option<usize>, Draws), wgpu::RenderPipeline);

struct Shared {
    bindings: wgpu::BindGroupLayout,
    blank: Blank,
    split: wgpu::TextureView,
    /// What is looked up where there are no shadows, and how all of them are.
    unshaded: (wgpu::TextureView, wgpu::Sampler),
    /// For a program without pictures, where the card would find none, and for one with them.
    bare: wgpu::PipelineLayout,
    pictured: wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    plain: wgpu::RenderPipeline,
    checks: wgpu::RenderPipeline,
    places: RefCell<Vec<Place>>,
    all: RefCell<All>,
    bell: Arc<Bell>,
}

#[derive(Default)]
struct All {
    /// What each is called, and which one of `made` it is.
    names: BTreeMap<PaintKey, (String, usize)>,
    /// One for every text, however many have the same, and whether it pushes what has it.
    made: Vec<(String, State, bool)>,
}

/// Everybody who waits for an answer of the card.
#[derive(Default)]
struct Bell(Mutex<Vec<Waker>>);

impl Bell {
    fn all(&self) -> MutexGuard<'_, Vec<Waker>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Wake for Bell {
    fn wake(self: Arc<Self>) {
        let all = std::mem::take(&mut *self.all());
        all.into_iter().for_each(Waker::wake);
    }
}

/// What a paint is drawn with now.
pub(crate) enum Now {
    Ready(Ready),
    Waiting(wgpu::RenderPipeline),
    Wrong(wgpu::RenderPipeline, WrongPaint),
}

impl Paints {
    pub(crate) fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let buffer = |ty| wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let table = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let entries = [
            buffer(wgpu::BufferBindingType::Uniform),
            buffer(wgpu::BufferBindingType::Storage { read_only: true }),
            table,
            buffer(wgpu::BufferBindingType::Storage { read_only: true }),
            buffer(wgpu::BufferBindingType::Storage { read_only: true }),
            buffer(wgpu::BufferBindingType::Storage { read_only: true }),
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
        ];
        let entries: Vec<_> = (0..)
            .zip(entries)
            .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: match binding {
                    0 => wgpu::ShaderStages::VERTEX_FRAGMENT,
                    1 => wgpu::ShaderStages::VERTEX,
                    _ => wgpu::ShaderStages::FRAGMENT,
                },
                ty,
                count: None,
            })
            .collect();
        let bindings = wgpu::BindGroupLayoutDescriptor {
            label: Some("scene"),
            entries: &entries,
        };
        let bindings = gpu.device.create_bind_group_layout(&bindings);
        let blank = Blank::new(gpu);
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            let layout = wgpu::PipelineLayoutDescriptor {
                label: Some("scene"),
                bind_group_layouts: groups,
                ..Default::default()
            };
            gpu.device.create_pipeline_layout(&layout)
        };
        let bare = layout(&[Some(&bindings)]);
        let pictured = layout(&[Some(&bindings), Some(&blank.layout)]);
        // These two are always there, and are good.
        let fixed = |light| {
            let programs = Paint::default().programs(light, &REST, false);
            let whole = programs.map(|programs| programs.whole).unwrap_or_default();
            pipeline(
                gpu,
                &bare,
                Some(("kino_point", format)),
                &shader(gpu, "fixed", whole),
            )
        };
        let paints = Self(Rc::new(Shared {
            split: split_table(gpu),
            unshaded: (
                shadows::whole(&shadows::map(gpu, 1, 1)),
                gpu.device.create_sampler(&Default::default()),
            ),
            plain: fixed(PLAIN),
            checks: fixed(CHECKS),
            places: RefCell::default(),
            bindings,
            blank,
            bare,
            pictured,
            format,
            all: RefCell::default(),
            bell: Arc::default(),
        }));
        paints.put(gpu, PaintKey::default(), &Paint::default());
        paints
    }

    /// Gives the card a paint to read. Does nothing and gives `false` when the key is taken.
    pub(crate) fn put(&self, gpu: &Gpu, key: PaintKey, paint: &Paint) -> bool {
        let mut all = self.0.all.borrow_mut();
        if all.names.contains_key(&key) {
            return false;
        }
        let there = all.made.iter().position(|(text, ..)| *text == paint.text);
        let at = there.unwrap_or(all.made.len());
        if there.is_none() {
            let is = (paint.text.clone(), self.make(gpu, paint), paint.pushes());
            all.made.push(is);
        }
        all.names.insert(key, (paint.name.clone(), at));
        true
    }

    fn make(&self, gpu: &Gpu, paint: &Paint) -> State {
        let programs = match paint.programs(LIGHT, &REST, false) {
            Ok(programs) => programs,
            Err(wrong) => return State::Wrong(wrong),
        };
        // Outside of this a mistake ends the program. It closes before anybody waits, because
        // others open their own.
        let scope = gpu.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let name = &paint.name;
        let alone = shader(gpu, name, programs.alone.clone());
        let whole = shader(gpu, name, programs.whole.clone());
        let point = Some(("kino_point", self.0.format));
        let pipeline = pipeline(gpu, &self.0.bare, point, &whole);
        let failed = scope.pop();
        State::Waiting(Box::pin(answer(programs, [alone, whole], failed)), pipeline)
    }

    /// Hears what the card said since the last time. Gives how many it still reads. When that is
    /// none, nobody has to wait any more.
    pub(crate) fn look(&self) -> usize {
        let (mut waiting, waker) = (0, Waker::from(self.0.bell.clone()));
        for (_, state, _) in &mut self.0.all.borrow_mut().made {
            if let State::Waiting(answer, pipeline) = state {
                *state = match answer.as_mut().poll(&mut Context::from_waker(&waker)) {
                    Poll::Pending => {
                        waiting += 1;
                        continue;
                    }
                    Poll::Ready(None) => State::Ready(Ready {
                        bare: pipeline.clone(),
                        pictured: None,
                    }),
                    Poll::Ready(Some(wrong)) => State::Wrong(wrong),
                };
            }
        }
        if waiting == 0 {
            waker.wake();
        }
        waiting
    }

    /// Waits until the card has read them all.
    pub(crate) fn settled(&self) -> impl Future<Output = ()> + use<> {
        let paints = self.clone();
        std::future::poll_fn(move |context| {
            if paints.look() == 0 {
                return Poll::Ready(());
            }
            // Noted before looking again, so that no answer is missed.
            paints.0.bell.all().push(context.waker().clone());
            match paints.look() {
                0 => Poll::Ready(()),
                _ => Poll::Pending,
            }
        })
    }

    /// One that was never put here is wrong too. `pictured` is whether pictures are on some of the
    /// surfaces that have it.
    pub(crate) fn now(&self, gpu: &Gpu, key: PaintKey, pictured: bool) -> Now {
        let All { names, made } = &mut *self.0.all.borrow_mut();
        let wrong = |name: &str, Wrong { line, why }| {
            let name = name.into();
            Now::Wrong(self.0.checks.clone(), WrongPaint { name, line, why })
        };
        let Some((name, at)) = names.get(&key) else {
            let why = "there is no such paint".into();
            return wrong(&key.0.to_string(), Wrong { line: 1, why });
        };
        let (text, state, _) = &mut made[*at];
        match state {
            State::Ready(ready) => {
                if pictured && ready.pictured.is_none() {
                    ready.pictured = Some(self.pictured(gpu, name, text));
                }
                Now::Ready(ready.clone())
            }
            State::Waiting(..) => Now::Waiting(self.0.plain.clone()),
            State::Wrong(why) => wrong(name, why.clone()),
        }
    }

    /// For a paint that the card found good. Then this is good as well, so nobody waits for it.
    fn pictured(&self, gpu: &Gpu, name: &str, text: &str) -> wgpu::RenderPipeline {
        let (name, text) = (name.into(), text.into());
        let paint = Paint { name, text };
        let programs = paint.programs(LIGHT, &REST, true);
        let whole = programs.map(|programs| programs.whole).unwrap_or_default();
        let shader = shader(gpu, &paint.name, whole);
        let point = Some(("kino_point", self.0.format));
        pipeline(gpu, &self.0.pictured, point, &shader)
    }

    /// What draws exactly the points that [`Paints::now`] draws of something with this paint, but
    /// not their colours.
    pub(crate) fn places(&self, gpu: &Gpu, key: PaintKey, draws: Draws) -> wgpu::RenderPipeline {
        let All { names, made } = &*self.0.all.borrow();
        let paint = names.get(&key).and_then(|(name, at)| {
            let (text, state, pushes) = &made[*at];
            let (name, text) = (name.clone(), text.clone());
            let paint = Paint { name, text };
            let own = matches!(state, State::Ready(_)) && *pushes;
            own.then_some((*at, paint))
        });
        let which = (paint.as_ref().map(|(at, _)| *at), draws);
        let mut places = self.0.places.borrow_mut();
        if let Some((_, pipeline)) = places.iter().find(|(is, _)| *is == which) {
            return pipeline.clone();
        }
        let paint = paint.map_or_else(Paint::default, |(_, paint)| paint);
        let programs = paint.programs(PLAIN, &REST, false);
        let whole = programs.map(|programs| programs.whole).unwrap_or_default();
        let point = match draws {
            Draws::Depth => None,
            Draws::Number => Some(("kino_number", wgpu::TextureFormat::R32Uint)),
        };
        let pipeline = pipeline(gpu, &self.0.bare, point, &shader(gpu, "places", whole));
        places.push((which, pipeline.clone()));
        pipeline
    }

    /// Whether something with this paint is not where its shape says.
    pub(crate) fn pushes(&self, key: PaintKey) -> bool {
        let All { names, made } = &*self.0.all.borrow();
        names.get(&key).is_some_and(|(_, at)| made[*at].2)
    }

    /// What the shaders see of a picture. Its input begins at the place that is given.
    pub(crate) fn bind(
        &self,
        gpu: &Gpu,
        (input, offset): (&wgpu::Buffer, u64),
        [rows, takes, lamps, cells]: [&wgpu::Buffer; 4],
        shadows: Option<&wgpu::TextureView>,
    ) -> wgpu::BindGroup {
        let (none, sampler) = &self.0.unshaded;
        let input = wgpu::BufferBinding {
            buffer: input,
            offset,
            size: wgpu::BufferSize::new(64),
        };
        let resources = [
            wgpu::BindingResource::Buffer(input),
            rows.as_entire_binding(),
            wgpu::BindingResource::TextureView(&self.0.split),
            takes.as_entire_binding(),
            lamps.as_entire_binding(),
            cells.as_entire_binding(),
            wgpu::BindingResource::TextureView(shadows.unwrap_or(none)),
            wgpu::BindingResource::Sampler(sampler),
        ];
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: &self.0.bindings,
            entries: &entries,
        })
    }

    pub(crate) fn blank(&self) -> &Blank {
        &self.0.blank
    }

    /// How many pipelines there are for all paints that were put here.
    #[cfg(test)]
    pub(crate) fn made(&self) -> usize {
        let both = |state: &State| match state {
            State::Ready(ready) => 1 + usize::from(ready.pictured.is_some()),
            _ => 1,
        };
        let all = self.0.all.borrow();
        all.made.iter().map(|(_, state, _)| both(state)).sum()
    }

    /// How many are noted because they wait for the card.
    #[cfg(test)]
    pub(crate) fn noted(&self) -> usize {
        self.0.bell.all().len()
    }

    /// Puts off what the card says about the paint that was put here last, until `hold` is over.
    #[cfg(test)]
    pub(crate) fn hold(&self, hold: impl Future<Output = ()> + 'static) {
        if let Some((_, State::Waiting(answer, _), _)) = self.0.all.borrow_mut().made.last_mut() {
            let theirs = std::mem::replace(answer, Box::pin(async { None }));
            *answer = Box::pin(async move {
                hold.await;
                theirs.await
            });
        }
    }
}

/// `None` when the paint is good. Whether something is wrong is said in one place, and what and
/// where in another.
async fn answer(
    programs: Programs,
    shaders: [wgpu::ShaderModule; 2],
    failed: impl Future<Output = Option<wgpu::Error>>,
) -> Option<Wrong> {
    let failed = failed.await?;
    for shader in shaders {
        let said = shader.get_compilation_info().await.messages;
        let mut said = said.into_iter();
        let error = said.find(|one| one.message_type == wgpu::CompilationMessageType::Error);
        if let Some(error) = error {
            let line = error.location.map(|at| at.line_number);
            return Some(programs.wrong(line, &error.message));
        }
    }
    Some(programs.wrong(None, &failed.to_string()))
}

pub(crate) fn shader(gpu: &Gpu, name: &str, program: String) -> wgpu::ShaderModule {
    let shader = wgpu::ShaderModuleDescriptor {
        label: Some(name),
        source: wgpu::ShaderSource::Wgsl(program.into()),
    };
    gpu.device.create_shader_module(shader)
}

/// `point` is what says the colour of a point, and how that is kept. Without it there is none.
fn pipeline(
    gpu: &Gpu,
    layout: &wgpu::PipelineLayout,
    point: Option<(&str, wgpu::TextureFormat)>,
    shader: &wgpu::ShaderModule,
) -> wgpu::RenderPipeline {
    let targets = point.map(|(_, format)| [Some(format.into())]);
    let buffers = [
        Some(wgpu::VertexBufferLayout {
            array_stride: 32,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &POINT,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: THING_BYTES,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &THING,
        }),
    ];
    let pipeline = wgpu::RenderPipelineDescriptor {
        label: Some("scene"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("kino_corner"),
            compilation_options: Default::default(),
            buffers: &buffers,
        },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: point
            .zip(targets.as_ref())
            .map(|((name, _), targets)| wgpu::FragmentState {
                module: shader,
                entry_point: Some(name),
                compilation_options: Default::default(),
                targets,
            }),
        multiview_mask: None,
        cache: None,
    };
    gpu.device.create_render_pipeline(&pipeline)
}

/// The table that the light is calculated with, on the card. Numbers of 16 bits are nothing that
/// every browser can read.
pub(crate) fn split_table(gpu: &Gpu) -> wgpu::TextureView {
    let size = wgpu::Extent3d {
        width: SPLIT_SIDE,
        height: SPLIT_SIDE,
        depth_or_array_layers: 1,
    };
    let table = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("split"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let numbers: Vec<u8> = split().flatten().flat_map(f32::to_le_bytes).collect();
    let rows = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(SPLIT_SIDE * 8),
        rows_per_image: None,
    };
    gpu.queue
        .write_texture(table.as_image_copy(), &numbers, rows, size);
    table.create_view(&Default::default())
}
