//! Leaves out what is hidden behind other things. What covers much of the picture with few
//! triangles is drawn first, only how far away it is. The card then looks for each thing whether
//! all the points where it can be are covered by something nearer. All of that is of the same
//! picture, so nothing is ever missed after a cut, or when pictures are made in another order.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use kino_frame::Camera;
use kino_gpu::{Gpu, wgpu};
use kino_math::dot;

use crate::marks;
use crate::meshes::Meshes;
use crate::paints::shader;
use crate::rows::List;
use crate::scene_pass::Axes;

/// With fewer triangles than that all of them are drawn sooner than anybody has looked.
pub(crate) const MANY: u64 = 50_000;
/// What is drawn first has one of so many of all triangles at most.
const PART: u64 = 16;
/// So many points of the picture it has to cover at least. Those are four tiles.
const COVERS: f64 = 256.0;
/// Pictures of one moment lie half a point beside each other, and the card rounds.
const BESIDE: f64 = 2.0;
/// Nearer than anything can be.
const NEAREST: f32 = 2.0;

const INPUT: u64 = 32;
/// How many bytes the shader has of each thing, and of each run.
const THING: u64 = 20;
const RUN: u64 = 32;

type Numbers = [u32; 8];

/// What the card has to know to find out what of a picture is hidden.
pub(crate) struct Plan {
    things: Vec<[u32; 5]>,
    runs: Vec<Numbers>,
    /// What is drawn first, and in which rows of the card that is.
    pub(crate) first: Vec<marks::Run>,
    rows: Vec<u32>,
}

/// Where something can be in a picture.
struct Place {
    /// From which point to which, across and down.
    ends: [[f64; 2]; 2],
    near: f32,
}

impl Plan {
    /// `None` when it is not worth it, as with fewer than so many triangles. `lens` and `deep` are as the shader has them, and `alone`
    /// says of each run whether only the front of its faces is drawn. With `twice` they are drawn
    /// once more after that, but only how far away they are.
    pub(crate) fn of(
        (list, least): (&List, u64),
        meshes: &Meshes,
        camera: &Camera,
        (lens, deep, axes): &([f32; 3], [f32; 4], Axes),
        size: wgpu::Extent3d,
        (alone, twice): (&[bool], bool),
    ) -> Option<Self> {
        let each = |at: usize| {
            let mesh = meshes.get(list.get(at).mesh).flatten();
            mesh.map_or(0, |mesh| mesh.count / 3)
        };
        let count = |run: &crate::rows::Run| u64::from(each(run.like)) * run.all.len() as u64;
        let whole: u64 = list.runs.iter().map(count).sum();
        // Seen from the side, a face that nobody sees can be nearer to that plane than the others.
        let aside = |toward: [f64; 3]| dot(toward, axes[2]) < 0.999_999;
        if whole < least || camera.flat.is_some_and(|flat| aside(flat.toward)) {
            return None;
        }
        let size = [size.width, size.height].map(f64::from);
        let across = camera.across(*axes);
        let mut things = Vec::with_capacity(list.len());
        let mut runs = Vec::with_capacity(list.runs.len());
        // How many points each one covers for each of its triangles.
        let mut covers = Vec::new();
        for (run, alone) in list.runs.iter().zip(alone) {
            let triangles = each(run.like);
            let can = !list.get(run.like).holes;
            for at in run.all.clone() {
                let one = list.get(at as usize);
                let corners = list.cast(list.shown()[at as usize]);
                let corners = corners.seen(camera.place.at, &across);
                let corners = corners.filter(|_| !one.is_pushed());
                let place = corners.map(|all| place(&all, camera, (lens, deep), size));
                if let Some(Place { ends, .. }) = place.as_ref().filter(|_| can) {
                    let [across, down] = ends.map(|[from, to]| to - from);
                    if across * down >= COVERS {
                        covers.push((across * down / f64::from(triangles.max(1)), at, triangles));
                    }
                }
                let place = place.unwrap_or(Place {
                    ends: size.map(|x| [0.0, x]),
                    near: NEAREST,
                });
                let [across, down] = place.ends.map(|[from, to]| {
                    let from = from as u32;
                    from | (to as u32).saturating_sub(1).max(from) << 16
                });
                things.push([across, down, place.near.to_bits(), one.row, run.all.start]);
            }
            let mesh = meshes.get(list.get(run.like).mesh).flatten();
            let corners = mesh.map_or(0, |mesh| mesh.corners(*alone));
            runs.push([corners, 0, 0, 0, 0, run.all.start, run.all.end, triangles]);
        }
        // What says only how far away things are always draws both sides of a face at once.
        for at in 0..if twice { runs.len() } else { 0 } {
            let mut run: Numbers = runs[at];
            run[0] = 3 * run[7];
            runs.push(run);
        }
        kino_math::sort_by(&mut covers, |a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut left = whole / PART;
        covers.retain(|(.., triangles)| {
            let fits = u64::from(*triangles) <= left;
            left -= if fits { u64::from(*triangles) } else { 0 };
            fits
        });
        kino_math::sort_by(&mut covers, |a, b| a.1.cmp(&b.1));
        let first = covers.iter().map(|(_, at, _)| list.get(*at as usize));
        let rows: Vec<u32> = first.clone().map(|one| one.row).collect();
        (!rows.is_empty()).then(|| Self {
            things,
            runs,
            first: marks::runs(first.zip(0..), &|_| true),
            rows,
        })
    }
}

/// Where something with these corners can be, as the camera sees them.
fn place(
    corners: &[[f64; 3]; 8],
    camera: &Camera,
    (lens, deep): (&[f32; 3], &[f32; 4]),
    size: [f64; 2],
) -> Place {
    let [sx, sy, near] = lens.map(f64::from);
    let [x, y, z, w] = deep.map(f64::from);
    let mut ends = [[f64::MAX, f64::MIN]; 2];
    let mut nearest = f64::MIN;
    for at in corners {
        let depth = match camera.flat.is_some() {
            true => dot([x, y, z], *at) + w,
            false => near / -at[2],
        };
        if camera.flat.is_none() && -at[2] <= near * 1.01 {
            // It goes past the camera.
            return Place {
                ends: size.map(|x| [0.0, x]),
                near: NEAREST,
            };
        }
        let more = if camera.flat.is_some() { 1.0 } else { -at[2] };
        let point = [sx * at[0] / more, -sy * at[1] / more];
        for ((end, x), size) in ends.iter_mut().zip(point).zip(size) {
            let x = (x + 1.0) / 2.0 * size;
            *end = [end[0].min(x), end[1].max(x)];
        }
        nearest = nearest.max(depth);
    }
    let mut size = size.into_iter();
    let ends = ends.map(|[from, to]| {
        let size = size.next().unwrap_or(1.0);
        let from = (from - BESIDE).floor().clamp(0.0, size - 1.0);
        [from, (to + BESIDE).ceil().clamp(from + 1.0, size)]
    });
    Place {
        ends,
        near: nearest as f32,
    }
}

/// How many things of a picture were hidden, and how many triangles they have.
type Said = Arc<Mutex<[u64; 2]>>;

struct Tools {
    /// For pictures whose points have one sample, and for others.
    shrink: Vec<(u32, wgpu::ComputePipeline)>,
    /// What looks, counts, gathers and says.
    rest: [(wgpu::ComputePipeline, &'static [u32]); 4],
}

/// What the card has of all that, for one picture after the other.
#[derive(Default)]
pub(crate) struct OnCard {
    tools: Rc<RefCell<Option<Tools>>>,
    buffers: Option<[wgpu::Buffer; BUFFERS.len()]>,
    first: Option<wgpu::Buffer>,
    said: Said,
}

const STORAGE: wgpu::BufferUsages = wgpu::BufferUsages::STORAGE;
/// What each buffer is for, as the shader counts them: that at place 1 is no buffer, so its
/// neighbour before it is the first one here.
const BUFFERS: [(u32, wgpu::BufferUsages); 7] = [
    (0, wgpu::BufferUsages::UNIFORM),
    (2, STORAGE),
    (3, STORAGE),
    (4, STORAGE),
    (5, STORAGE.union(wgpu::BufferUsages::VERTEX)),
    (6, STORAGE.union(wgpu::BufferUsages::INDIRECT)),
    (7, STORAGE.union(wgpu::BufferUsages::COPY_SRC)),
];

impl OnCard {
    /// One for other pictures.
    pub(crate) fn another(&self) -> Self {
        Self {
            tools: Rc::clone(&self.tools),
            ..Self::default()
        }
    }

    pub(crate) fn bytes(&self) -> u64 {
        let all = self.buffers.iter().flatten().chain(&self.first);
        all.map(wgpu::Buffer::size).sum()
    }

    /// How many things were hidden in the last picture of which the card has told that, and how
    /// many triangles those have.
    pub(crate) fn said(&self) -> [u64; 2] {
        *self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gets it onto the card. Gives where the rows are that are drawn first, and how many bytes
    /// went there.
    pub(crate) fn put(
        &mut self,
        gpu: &Gpu,
        plan: &Plan,
        size: wgpu::Extent3d,
    ) -> (wgpu::Buffer, u64) {
        let tiles = [size.width, size.height].map(|x| x.div_ceil(8));
        let many = [0, 2, 4].map(|by| {
            let [x, y] = tiles.map(|x| u64::from(x.div_ceil(1 << by)));
            x * y
        });
        let things = plan.things.len() as u32;
        let words = things.div_ceil(32);
        let needed = [
            INPUT,
            many.iter().sum::<u64>() * 4,
            u64::from(things) * THING,
            u64::from(2 * words + 1) * 4,
            u64::from(things) * 4,
            plan.runs.len() as u64 * RUN,
            8,
        ];
        let fits = |all: &[wgpu::Buffer; BUFFERS.len()]| {
            let mut all = all.iter().zip(needed);
            all.all(|(there, needed)| there.size() >= needed)
        };
        if !self.buffers.as_ref().is_some_and(fits) {
            let mut of = needed.into_iter().zip(BUFFERS);
            self.buffers = Some(std::array::from_fn(|_| {
                let (needed, (_, usage)) = of.next().unwrap_or((INPUT, BUFFERS[0]));
                buffer(gpu, needed, usage)
            }));
        }
        let rows = plan.rows.len() as u64 * 4;
        if !(self.first.as_ref()).is_some_and(|first| first.size() >= rows) {
            self.first = Some(buffer(gpu, rows, wgpu::BufferUsages::VERTEX));
        }
        let first = (self.first.as_ref()).unwrap_or_else(|| unreachable!("it is made just before"));
        let mut sent = 0;
        let mut send = |to: &wgpu::Buffer, numbers: &[u32]| {
            sent += numbers.len() as u64 * 4;
            gpu.queue.write_buffer(to, 0, &crate::rows::words(numbers));
        };
        send(first, &plan.rows);
        if let Some([input, _, all, _, _, runs, _]) = &self.buffers {
            let count = plan.runs.len() as u32;
            let [wide, high] = tiles;
            let numbers = [size.width, size.height, wide, high, things, words, count, 0];
            send(input, &numbers);
            send(all, plan.things.as_flattened());
            send(runs, plan.runs.as_flattened());
        }
        (first.clone(), sent)
    }

    /// Looks at what was drawn first: how far away it is, at every sample of these pictures.
    /// After that [`OnCard::draw`] draws the rest.
    pub(crate) fn find(
        &self,
        gpu: &Gpu,
        work: &mut wgpu::CommandEncoder,
        plan: &Plan,
        depths: &[(u32, wgpu::TextureView)],
        size: wgpu::Extent3d,
    ) {
        let Some(buffers) = &self.buffers else { return };
        let [_, tiles, _, seen, _, _, said] = buffers;
        for one in [tiles, seen, said] {
            work.clear_buffer(one, 0, None);
        }
        let mut tools = self.tools.borrow_mut();
        let tools = tools.get_or_insert_with(|| Tools::new(gpu));
        let bind = |pipeline: &wgpu::ComputePipeline, which: &[u32], depth| {
            let one = |binding: &u32| {
                let at = BUFFERS.iter().position(|(at, _)| at == binding);
                let resource = match (at, depth) {
                    (Some(at), _) => buffers[at].as_entire_binding(),
                    (None, Some(depth)) => wgpu::BindingResource::TextureView(depth),
                    (None, None) => unreachable!("only what shrinks has a picture"),
                };
                wgpu::BindGroupEntry {
                    binding: *binding,
                    resource,
                }
            };
            gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("hidden"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &which.iter().map(one).collect::<Vec<_>>(),
            })
        };
        let time = gpu.timed("hidden");
        let mut pass = work.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("hidden"),
            timestamp_writes: time.computes(),
        });
        for (samples, depth) in depths {
            let shrink = tools.shrink(gpu, *samples);
            pass.set_pipeline(&shrink);
            pass.set_bind_group(0, &bind(&shrink, &[0, 1, 2], Some(depth)), &[]);
            let [x, y] = [size.width, size.height].map(|x| x.div_ceil(64));
            pass.dispatch_workgroups(x, y, 1);
        }
        let things = plan.things.len().div_ceil(64) as u32;
        let runs = plan.runs.len().div_ceil(64) as u32;
        for ((pipeline, which), count) in tools.rest.iter().zip([things, 1, things, runs]) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &bind(pipeline, which, None), &[]);
            pass.dispatch_workgroups(count, 1, 1);
        }
        drop(pass);
        let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hidden"),
            size: 8,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        work.copy_buffer_to_buffer(said, 0, &read, 0, 8);
        let (last, theirs) = (Arc::clone(&self.said), read.clone());
        work.map_buffer_on_submit(&read, wgpu::MapMode::Read, .., move |is| {
            let bytes = is.ok().and_then(|()| theirs.get_mapped_range(..).ok());
            if let Some(bytes) = bytes {
                let word = |at: usize| {
                    let bytes = bytes[at..at + 4].iter().rev();
                    bytes.fold(0, |all, byte| all << 8 | u64::from(*byte))
                };
                *last.lock().unwrap_or_else(PoisonError::into_inner) = [word(0), word(4)];
            }
        });
    }

    /// Draws what is seen of a run.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass<'_>, run: usize, first: u32) {
        if let Some([.., rows, runs, _]) = &self.buffers {
            pass.set_vertex_buffer(1, rows.slice(u64::from(first) * 4..));
            pass.draw_indexed_indirect(runs, run as u64 * RUN);
        }
    }
}

impl Tools {
    fn new(gpu: &Gpu) -> Self {
        Self {
            shrink: Vec::new(),
            rest: [
                ("look", &[0, 2, 3, 4][..]),
                ("count", &[0, 4]),
                ("gather", &[0, 3, 4, 5]),
                ("say", &[0, 4, 6, 7]),
            ]
            .map(|(name, which)| (tool(gpu, name, 1), which)),
        }
    }

    fn shrink(&mut self, gpu: &Gpu, samples: u32) -> wgpu::ComputePipeline {
        if let Some((_, is)) = self.shrink.iter().find(|(is, _)| *is == samples) {
            return is.clone();
        }
        let shrink = tool(gpu, "shrink", samples);
        self.shrink.push((samples, shrink.clone()));
        shrink
    }
}

fn tool(gpu: &Gpu, name: &str, samples: u32) -> wgpu::ComputePipeline {
    let text = kino_shade::wgsl!("hidden.wgsl");
    let text = match samples {
        1 => text.into(),
        _ => text.replace("texture_depth_2d", "texture_depth_multisampled_2d"),
    };
    let constants = [("SAMPLES", f64::from(samples))];
    gpu.device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("hidden"),
            layout: None,
            module: &shader(gpu, "hidden", text),
            entry_point: Some(name),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: match name {
                    "shrink" => &constants,
                    _ => &[],
                },
                ..Default::default()
            },
            cache: None,
        })
}

fn buffer(gpu: &Gpu, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("hidden"),
        // Then a few more things need no other one.
        size: size.next_power_of_two(),
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
