use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Wake, Waker};

use kino_frame::{PaintKey, PictureKey, Repeat};
use kino_gpu::{Gpu, wgpu};
use kino_shade::{CHECKS, LIGHT, PLAIN, Paint, Programs, SPLIT_SIDE, Wrong, split};

use crate::around::{self, Around};
use crate::pictures::{Blank, Pictures, primaries};
use crate::scene_pass::{INPUT, POINT, THING};
use crate::shadows;
use crate::{fog, open};

/// What draws, for every paint.
pub(crate) static REST: LazyLock<String> =
    LazyLock::new(|| primaries() + fog::WAYS + kino_shade::wgsl!("scene_pass.wgsl"));

/// What calculates the light on a surface in the way that has this number. One that was given out
/// stays as it is, and what makes it better is another one.
fn light_by(way: u32) -> &'static str {
    match way {
        // Nobody gets it. It is there to test how one way becomes another.
        2 if cfg!(feature = "trial") => PLAIN,
        _ => LIGHT,
    }
}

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
    Waiting(Answer, u32, wgpu::RenderPipeline),
    Ready(Ready),
    Wrong(Wrong),
}

/// Which faces of something are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sides {
    Both,
    Front,
    /// The front of what is mirrored, whose faces go around the other way.
    Mirrored,
}

/// How surfaces with one paint are drawn, one after another for each kind.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Way {
    /// Whether something throws a shadow. Without that it is a good deal less to calculate.
    pub(crate) shaded: bool,
    /// Whether the light from all around is that of a sky.
    pub(crate) under_sky: bool,
    /// Whether there is a fog in which light gets lost.
    pub(crate) foggy: bool,
    pub(crate) sides: Sides,
    pub(crate) pictured: bool,
    /// Whether there can be holes in it.
    pub(crate) holes: bool,
    /// How many samples each point of the picture has.
    pub(crate) samples: u32,
    /// In which way the light is calculated, see [`light_by`].
    pub(crate) by: u32,
}

impl Way {
    /// What there is of what light has to do with.
    fn light(self) -> [bool; 3] {
        [self.shaded, self.under_sky, self.foggy]
    }
}

/// What draws surfaces with a paint. Each is only made once somebody needs it, because a card can
/// take a second for it.
type Ready = Vec<(Way, wgpu::RenderPipeline)>;

/// What has to be known of a thing to draw where it is and nothing else.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Looks {
    pub(crate) paint: PaintKey,
    /// When it can have holes, the pictures on it.
    pub(crate) holes: Option<Vec<(PictureKey, Repeat)>>,
}

/// What is drawn of things instead of their colours.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Draws {
    /// How far away they are, and nothing else, at so many samples of each point.
    Depth(u32),
    /// The first of the two numbers that each has on its surface.
    Number,
}

/// Paints on the card. All copies are the same.
#[derive(Clone)]
pub(crate) struct Paints(Rc<Shared>);

/// What draws no colours for one of [`All::made`], or for all that push nothing. Then whether
/// there are pictures that can make holes, if anything can.
type Place = ((Option<usize>, Draws, Option<bool>), wgpu::RenderPipeline);

struct Shared {
    bindings: wgpu::BindGroupLayout,
    blank: Blank,
    split: wgpu::TextureView,
    /// What is looked up where there are no shadows, and how all of them are.
    unshaded: (wgpu::TextureView, wgpu::Sampler),
    /// What is looked up where there is no sky, and how all of them are.
    no_sky: (wgpu::TextureView, wgpu::Sampler),
    /// And where nobody looked how open the points are.
    all_open: wgpu::TextureView,
    /// For a program without pictures, where the card would find none, and for one with them.
    bare: wgpu::PipelineLayout,
    pictured: wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    /// What is drawn while the card still reads a paint, and what when that is wrong, without
    /// shadows and with them, without a sky and with one, without a fog and with one, for one sample at
    /// every point and for more. These are always good.
    fixed: RefCell<[[Option<wgpu::RenderPipeline>; 16]; 2]>,
    /// How many samples most pictures have.
    samples: Cell<u32>,
    places: RefCell<Vec<Place>>,
    all: RefCell<All>,
    bell: Arc<Bell>,
}

#[derive(Default)]
struct All {
    /// What each is called, and which one of `made` it is.
    names: BTreeMap<PaintKey, (String, usize)>,
    /// One for every text, however many have the same, and whether it pushes what has it and makes
    /// holes in it.
    made: Vec<(String, State, [bool; 2])>,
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
    Ready(wgpu::RenderPipeline),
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
            buffer(wgpu::BufferBindingType::Storage { read_only: true }),
            around::CUBE,
            around::CUBE,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            table,
        ];
        let entries: Vec<_> = (0..)
            .zip(entries)
            .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: match binding {
                    0 => wgpu::ShaderStages::VERTEX_FRAGMENT,
                    1 | 8 => wgpu::ShaderStages::VERTEX,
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
        let paints = Self(Rc::new(Shared {
            split: split_table(gpu),
            unshaded: (
                shadows::whole(&shadows::map(gpu, 1, 1)),
                gpu.device.create_sampler(&Default::default()),
            ),
            no_sky: (around::none(gpu), around::evenly(gpu)),
            all_open: open::all_open(gpu),
            fixed: RefCell::default(),
            samples: Cell::new(1),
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
            let does = [paint.pushes(), paint.cuts()];
            all.made
                .push((paint.text.clone(), self.make(gpu, paint), does));
        }
        all.names.insert(key, (paint.name.clone(), at));
        true
    }

    /// From now on most pictures have so many samples at every point.
    pub(crate) fn usually(&self, samples: u32) {
        self.0.samples.set(samples);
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
        let point = Some((point(paint.cuts()), Some(self.0.format)));
        let sides = first([paint.pushes(), paint.cuts()]);
        let samples = self.0.samples.get();
        let how = (&whole, [false; 3], sides, samples);
        let pipeline = pipeline(gpu, &self.0.bare, point, how);
        let answer = answer(programs, [alone, whole], scope.pop());
        State::Waiting(Box::pin(answer), samples, pipeline)
    }

    /// Hears what the card said since the last time. Gives how many it still reads. When that is
    /// none, nobody has to wait any more.
    pub(crate) fn look(&self) -> usize {
        let (mut waiting, waker) = (0, Waker::from(self.0.bell.clone()));
        for (_, state, does) in &mut self.0.all.borrow_mut().made {
            if let State::Waiting(answer, samples, pipeline) = state {
                *state = match answer.as_mut().poll(&mut Context::from_waker(&waker)) {
                    Poll::Pending => {
                        waiting += 1;
                        continue;
                    }
                    Poll::Ready(None) => {
                        let way = Way {
                            shaded: false,
                            under_sky: false,
                            foggy: false,
                            sides: first(*does),
                            pictured: false,
                            holes: does[1],
                            samples: *samples,
                            by: 1,
                        };
                        State::Ready(vec![(way, pipeline.clone())])
                    }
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

    /// One that was never put here is wrong too.
    pub(crate) fn now(&self, gpu: &Gpu, key: PaintKey, way: Way) -> Now {
        let All { names, made } = &mut *self.0.all.borrow_mut();
        let light = (way.light(), way.samples);
        let wrong = |name: &str, Wrong { line, why }| {
            let name = name.into();
            Now::Wrong(self.fixed(gpu, true, light), WrongPaint { name, line, why })
        };
        let Some((name, at)) = names.get(&key) else {
            let why = "there is no such paint".into();
            return wrong(&key.0.to_string(), Wrong { line: 1, why });
        };
        let (text, state, _) = &mut made[*at];
        match state {
            State::Ready(ready) => {
                if let Some((_, there)) = ready.iter().find(|(is, _)| *is == way) {
                    return Now::Ready(there.clone());
                }
                let new = self.more(gpu, (name, text), way);
                ready.push((way, new.clone()));
                Now::Ready(new)
            }
            State::Waiting(..) => Now::Waiting(self.fixed(gpu, false, light)),
            State::Wrong(why) => wrong(name, why.clone()),
        }
    }

    /// Grey, or squares when something is wrong.
    fn fixed(
        &self,
        gpu: &Gpu,
        is_wrong: bool,
        (light, samples): ([bool; 3], u32),
    ) -> wgpu::RenderPipeline {
        let there = &mut self.0.fixed.borrow_mut()[usize::from(is_wrong)];
        let which = [light[0], light[1], light[2], samples > 1];
        let there = &mut there[which.iter().rfold(0, |at, is| 2 * at + usize::from(*is))];
        let make = || {
            let how = if is_wrong { CHECKS } else { PLAIN };
            let programs = Paint::default().programs(how, &REST, false);
            let whole = programs.map(|programs| programs.whole).unwrap_or_default();
            let point = Some((point(false), Some(self.0.format)));
            let shader = shader(gpu, "fixed", whole);
            pipeline(
                gpu,
                &self.0.bare,
                point,
                (&shader, light, Sides::Both, samples),
            )
        };
        there.get_or_insert_with(make).clone()
    }

    /// For a paint that the card found good. Then this is good as well, so nobody waits for it.
    fn more(&self, gpu: &Gpu, (name, text): (&str, &str), way: Way) -> wgpu::RenderPipeline {
        let (name, text) = (name.into(), text.into());
        let paint = Paint { name, text };
        let programs = paint.programs(light_by(way.by), &REST, way.pictured);
        let whole = programs.map(|programs| programs.whole).unwrap_or_default();
        let shader = shader(gpu, &paint.name, whole);
        let point = Some((point(way.holes), Some(self.0.format)));
        let layout = match way.pictured {
            true => &self.0.pictured,
            false => &self.0.bare,
        };
        pipeline(
            gpu,
            layout,
            point,
            (&shader, way.light(), way.sides, way.samples),
        )
    }

    /// What draws exactly the points that [`Paints::now`] draws of something with this paint, but
    /// not their colours.
    fn places(&self, gpu: &Gpu, looks: &Looks, draws: Draws) -> (wgpu::RenderPipeline, bool) {
        let All { names, made } = &*self.0.all.borrow();
        let there = names.get(&looks.paint).map(|(name, at)| (name, *at));
        // What is grey for now has no holes.
        let there = there.filter(|(_, at)| matches!(made[*at].1, State::Ready(_)));
        let holes = looks.holes.as_ref().filter(|_| there.is_some());
        let holes = holes.map(|pictures| !pictures.is_empty());
        let paint = there.and_then(|(name, at)| {
            let (text, _, [pushes, cuts]) = &made[at];
            let (name, text) = (name.clone(), text.clone());
            (*pushes || *cuts && holes.is_some()).then_some((at, Paint { name, text }))
        });
        let is_pictured = holes == Some(true);
        let which = (paint.as_ref().map(|(at, _)| *at), draws, holes);
        let mut places = self.0.places.borrow_mut();
        if let Some((_, pipeline)) = places.iter().find(|(is, _)| *is == which) {
            return (pipeline.clone(), is_pictured);
        }
        let paint = paint.map_or_else(Paint::default, |(_, paint)| paint);
        let programs = paint.programs(PLAIN, &REST, is_pictured);
        let whole = programs.map(|programs| programs.whole).unwrap_or_default();
        let number = Some(wgpu::TextureFormat::R32Uint);
        let point = match (draws, holes) {
            (Draws::Depth(_), None) => None,
            (Draws::Depth(_), Some(_)) => Some(("kino_nothing_or_hole", None)),
            (Draws::Number, None) => Some(("kino_number", number)),
            (Draws::Number, Some(_)) => Some(("kino_number_or_hole", number)),
        };
        let layout = match is_pictured {
            true => &self.0.pictured,
            false => &self.0.bare,
        };
        let shader = shader(gpu, "places", whole);
        let samples = match draws {
            Draws::Depth(samples) => samples,
            Draws::Number => 1,
        };
        let pipeline = pipeline(
            gpu,
            layout,
            point,
            (&shader, [true, false, false], Sides::Both, samples),
        );
        places.push((which, pipeline.clone()));
        (pipeline, is_pictured)
    }

    /// What comes next in `pass` has these looks, and only its place is drawn.
    pub(crate) fn set_places(
        &self,
        gpu: &Gpu,
        pass: &mut wgpu::RenderPass<'_>,
        pictures: &Pictures,
        looks: &Looks,
        draws: Draws,
    ) {
        let (pipeline, is_pictured) = self.places(gpu, looks, draws);
        pass.set_pipeline(&pipeline);
        if let Some(list) = looks.holes.as_ref().filter(|_| is_pictured) {
            pass.set_bind_group(1, &pictures.group(gpu, self.blank(), list), &[]);
        }
    }

    /// Goes up with every new paint.
    pub(crate) fn version(&self) -> u64 {
        self.0.all.borrow().names.len() as u64
    }

    /// Whether something with this paint is not where its shape says, and whether it can have
    /// holes.
    pub(crate) fn does(&self, key: PaintKey) -> [bool; 2] {
        let All { names, made } = &*self.0.all.borrow();
        names.get(&key).map_or([false; 2], |(_, at)| made[*at].2)
    }

    /// What the shaders see of a picture. Its input begins at the place that is given.
    pub(crate) fn bind(
        &self,
        gpu: &Gpu,
        (input, offset): (&wgpu::Buffer, u64),
        ([things, takes, lamps, cells], zones): ([&wgpu::Buffer; 4], wgpu::BufferBinding<'_>),
        shadows: Option<&wgpu::TextureView>,
        (around, open): (Option<&Around>, Option<&wgpu::TextureView>),
    ) -> wgpu::BindGroup {
        let (none, sampler) = &self.0.unshaded;
        let (no_sky, evenly) = &self.0.no_sky;
        let input = wgpu::BufferBinding {
            buffer: input,
            offset,
            size: wgpu::BufferSize::new(INPUT),
        };
        let resources = [
            wgpu::BindingResource::Buffer(input),
            things.as_entire_binding(),
            wgpu::BindingResource::TextureView(&self.0.split),
            takes.as_entire_binding(),
            lamps.as_entire_binding(),
            cells.as_entire_binding(),
            wgpu::BindingResource::TextureView(shadows.unwrap_or(none)),
            wgpu::BindingResource::Sampler(sampler),
            wgpu::BindingResource::Buffer(zones),
            wgpu::BindingResource::TextureView(around.map_or(no_sky, |is| &is.mirrored)),
            wgpu::BindingResource::TextureView(around.map_or(no_sky, |is| &is.even)),
            wgpu::BindingResource::Sampler(evenly),
            wgpu::BindingResource::TextureView(open.unwrap_or(&self.0.all_open)),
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
            State::Ready(ready) => ready.len(),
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
        if let Some((_, State::Waiting(answer, ..), _)) = self.0.all.borrow_mut().made.last_mut() {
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

/// The sides that most things show whose paint pushes them, or makes holes in them, or not.
fn first([pushes, cuts]: [bool; 2]) -> Sides {
    match pushes || cuts {
        true => Sides::Both,
        false => Sides::Front,
    }
}

/// What draws the colours of what can have holes, or has none.
fn point(holes: bool) -> &'static str {
    match holes {
        true => "kino_point_or_hole",
        false => "kino_point",
    }
}

/// `point` is what says the colour of a point, and how that is kept. Without it there is none.
fn pipeline(
    gpu: &Gpu,
    layout: &wgpu::PipelineLayout,
    point: Option<(&str, Option<wgpu::TextureFormat>)>,
    (shader, [shaded, under_sky, foggy], sides, samples): (
        &wgpu::ShaderModule,
        [bool; 3],
        Sides,
        u32,
    ),
) -> wgpu::RenderPipeline {
    let constants = [
        ("kino_has_shadows", f64::from(u8::from(shaded))),
        ("kino_has_sky", f64::from(u8::from(under_sky))),
        ("kino_has_fog", f64::from(u8::from(foggy))),
    ];
    let target = point.and_then(|(_, format)| format);
    let target = target.map(wgpu::ColorTargetState::from);
    let buffers = [
        Some(wgpu::VertexBufferLayout {
            array_stride: 32,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &POINT,
        }),
        Some(wgpu::VertexBufferLayout {
            array_stride: 4,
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
        primitive: wgpu::PrimitiveState {
            cull_mode: match sides {
                Sides::Both => None,
                Sides::Front => Some(wgpu::Face::Back),
                Sides::Mirrored => Some(wgpu::Face::Front),
            },
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: often(samples),
        fragment: point.map(|(name, _)| wgpu::FragmentState {
            module: shader,
            entry_point: Some(name),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &constants,
                ..Default::default()
            },
            // Without a format there is none.
            targets: match target.is_some() {
                true => std::slice::from_ref(&target),
                false => &[],
            },
        }),
        multiview_mask: None,
        cache: None,
    };
    gpu.device.create_render_pipeline(&pipeline)
}

/// Pictures with so many samples at every point.
pub(crate) fn often(samples: u32) -> wgpu::MultisampleState {
    wgpu::MultisampleState {
        count: samples,
        ..Default::default()
    }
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
