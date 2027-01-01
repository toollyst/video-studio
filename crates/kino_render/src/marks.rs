//! What is marked in a picture on screen, and which thing is seen where. Neither changes anything
//! in the picture itself.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use kino_frame::{Camera, MeshKey, Moment, PaintKey, Thing};
use kino_gpu::{Coming, Gpu, wgpu};
use kino_math::{dot, subtract};

use crate::hidden::Plan;
use crate::paints::{Draws, Looks, shader};
use crate::rows::{List, Ready};
use crate::scene_pass::{depth, kept};
use crate::{Meshes, Pictures, ScenePass};

/// Things that stand beside each other in the row, look the same and have the same shape.
pub(crate) type Run = (Looks, MeshKey, Range<u32>);

/// What is marked in a picture.
#[derive(Clone, Debug, Default)]
pub struct Marked {
    /// Things by their numbers: each has a line around it.
    pub numbers: Vec<u32>,
    /// Lines through the scene, over each other in this order.
    pub strokes: Vec<Stroke>,
    /// Other things that are only seen faintly.
    pub ghosts: Vec<Ghost>,
    /// How they look.
    pub look: MarkLook,
}

/// How all of that looks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MarkLook {
    /// Of the lines around things: red, green and blue as the screen takes them.
    pub color: [f32; 3],
    /// So many points of the picture wide they are. Every point looks so far around, both ways.
    pub wide: f32,
    /// How much is seen of a line where something else is in front, from 0 to 1.
    pub behind: f32,
    /// How many times as much a ghost covers where it ends.
    pub edge: f32,
}

/// What stands somewhere at another moment, in one color. Of two at the same point the nearer one
/// is seen, and where one ends it is stronger, so none may have the color of another.
#[derive(Clone, Debug)]
pub struct Ghost {
    /// Their numbers do not matter.
    pub things: Vec<Thing>,
    /// As a screen shows it. The last one is how much it covers, and more than nothing.
    pub color: [u8; 4],
}

/// A straight piece of a line through a scene, or a dot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    /// From where to where in the world. For a dot both are the same.
    pub ends: [[f64; 3]; 2],
    /// As a screen shows it. The last one is how much it covers.
    pub color: [u8; 4],
    /// How many points wide it is.
    pub wide: f32,
}

/// What is drawn over a finished picture.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    Ghosts,
    Around,
    Strokes,
}

/// What draws those for every format of a picture.
type Lines = Vec<((wgpu::TextureFormat, Over), wgpu::RenderPipeline)>;

#[derive(Default)]
pub(crate) struct Marks {
    marked: Marked,
    /// How far away the things are, as if there were nothing else.
    pub(crate) depth: Option<wgpu::Texture>,
    /// The part of the last picture in which there are lines around things.
    part: Option<Part>,
    /// The strokes of the last picture as its camera sees them, and how many there are.
    strokes: Option<(wgpu::Buffer, u32)>,
    /// Which ghost is where, and how far away. The colors are the numbers.
    pub(crate) ghosts: [Option<wgpu::Texture>; 2],
    /// Whether the last picture has some.
    has_ghosts: bool,
    lines: Rc<RefCell<Lines>>,
}

/// From the left, from the top, and how wide and high, in points of the picture.
type Part = [u32; 4];

/// How many bytes a stroke takes.
const STROKE: u64 = 32;

impl Marks {
    pub(crate) fn another(&self) -> Self {
        Self {
            lines: Rc::clone(&self.lines),
            ..Self::default()
        }
    }

    /// What is only seen faintly.
    pub(crate) fn ghosts(&self) -> &[Ghost] {
        &self.marked.ghosts
    }

    /// What of these is marked.
    pub(crate) fn runs(&self, ready: &List) -> Vec<Run> {
        let numbers = &self.marked.numbers;
        let is_marked = |one: &Ready| numbers.binary_search(&one.number).is_ok();
        match numbers.is_empty() {
            true => Vec::new(),
            false => runs(ready.iter().zip(0..), &|one| is_marked(one)),
        }
    }

    /// In which part of a picture lines around what is marked can be. Looking for them everywhere
    /// takes as long as drawing a small scene when no real card does it.
    pub(crate) fn part(
        &self,
        ready: &List,
        meshes: &Meshes,
        camera: &Camera,
        size: wgpu::Extent3d,
    ) -> Option<Part> {
        let [wide, high] = [size.width, size.height].map(f64::from);
        let [sx, sy] = camera.scale(wide / high);
        let (mut least, mut most) = ([f64::MAX; 2], [f64::MIN; 2]);
        let axes = camera.axes().filter(|_| !self.marked.numbers.is_empty())?;
        for one in ready.iter() {
            if self.marked.numbers.binary_search(&one.number).is_err() {
                continue;
            }
            let ends = meshes.get(one.mesh).flatten().map(|mesh| mesh.ends);
            // A paint can move the surface anywhere.
            let ends = ends.filter(|_| one.paint == PaintKey::default());
            let Some(ends) = ends else {
                return Some([0, 0, size.width, size.height]);
            };
            let [at, x, y, z] = one.seen(camera.place.at, &axes);
            for corner in 0..8_usize {
                let own = [0, 1, 2].map(|axis| ends[corner >> axis & 1][axis]);
                let [right, up, back] = [0, 1, 2].map(|i| {
                    let axes = [x, y, z].map(|axis| f64::from(axis[i]));
                    f64::from(at[i]) + dot(axes, own.map(f64::from))
                });
                let ahead = match camera.flat {
                    Some(_) => 1.0,
                    None if -back <= camera.near => {
                        return Some([0, 0, size.width, size.height]);
                    }
                    None => -back,
                };
                let spot = [
                    (1.0 + sx * right / ahead) / 2.0 * wide,
                    (1.0 - sy * up / ahead) / 2.0 * high,
                ];
                least = [0, 1].map(|i| least[i].min(spot[i]));
                most = [0, 1].map(|i| most[i].max(spot[i]));
            }
        }
        // One point is for what is cut off.
        let beside = f64::from(self.marked.look.wide.ceil()) + 1.0;
        let [left, top] = least.map(|x| (x - beside).max(0.0));
        let [right, low] = [(most[0], wide), (most[1], high)].map(|(x, end)| {
            let x = x + beside;
            x.min(end)
        });
        // Beside the picture there is nothing of it.
        (right > left && low > top).then(|| {
            let [left, top] = [left, top].map(|x| x as u32);
            let [right, low] = [right, low].map(|x| x.ceil() as u32);
            [left, top, right - left, low - top]
        })
    }

    /// Gets the strokes onto the card. Says whether there are any.
    pub(crate) fn put_strokes(&mut self, gpu: &Gpu, camera: &Camera) -> bool {
        self.strokes = None;
        let strokes = &self.marked.strokes;
        let Some(axes) = camera.axes().filter(|_| !strokes.is_empty()) else {
            return false;
        };
        let mut all = Vec::with_capacity(strokes.len() * STROKE as usize);
        for stroke in strokes {
            for place in stroke.ends {
                let far = subtract(place, camera.place.at);
                let here = axes.map(|axis| dot(axis, far) as f32);
                all.extend(here.map(f32::to_le_bytes).as_flattened());
            }
            all.extend(stroke.color);
            all.extend(stroke.wide.to_le_bytes());
        }
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("strokes"),
            size: all.len() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&buffer, 0, &all);
        self.strokes = Some((buffer, strokes.len() as u32));
        true
    }
}

pub(crate) fn runs<'a>(
    ready: impl Iterator<Item = (&'a Ready, u32)>,
    which: &dyn Fn(&Ready) -> bool,
) -> Vec<Run> {
    let mut all: Vec<Run> = Vec::new();
    for (one, row) in ready {
        if !which(one) {
            continue;
        }
        let looks = one.looks();
        match all.last_mut() {
            Some((is, mesh, rows)) if (&*is, *mesh, rows.end) == (&looks, one.mesh, row) => {
                rows.end += 1;
            }
            _ => all.push((looks, one.mesh, row..row + 1)),
        }
    }
    all
}

impl ScenePass {
    /// What is marked from the next picture on.
    pub fn mark(&mut self, mut marked: Marked) {
        kino_math::sort_by(&mut marked.numbers, Ord::cmp);
        self.marks.marked = marked;
    }

    /// Draws only how far away these are, for [`ScenePass::draw_marks`].
    pub(crate) fn draw_marked(
        &mut self,
        gpu: &Gpu,
        work: &mut wgpu::CommandEncoder,
        size: wgpu::Extent3d,
        (marked, part): (&[Run], Option<Part>),
        on_card: (&Meshes, &Pictures),
    ) {
        self.marks.part = part.filter(|_| !marked.is_empty());
        if self.marks.part.is_none() {
            return;
        }
        let depth = depth(gpu, &mut self.marks.depth, size).create_view(&Default::default());
        self.draw_places(gpu, work, (None, &depth), (marked, false), on_card);
    }

    /// Draws which ghost is where, for [`ScenePass::draw_marks`].
    pub(crate) fn draw_ghosts(
        &mut self,
        gpu: &Gpu,
        work: &mut wgpu::CommandEncoder,
        size: wgpu::Extent3d,
        on_card: (&Meshes, &Pictures),
    ) {
        let faint = self.list.faint();
        self.marks.has_ghosts = !faint.is_empty();
        if !self.marks.has_ghosts {
            return;
        }
        let faint = faint.map(|at| (self.list.get(at), at as u32));
        let runs = runs(faint, &|_| true);
        let format = wgpu::TextureFormat::R32Uint;
        let [colors, far] = &mut self.marks.ghosts;
        let colors = kept(gpu, colors, (size, 1), format).create_view(&Default::default());
        let far = depth(gpu, far, size).create_view(&Default::default());
        self.draw_places(gpu, work, (Some(&colors), &far), (&runs, false), on_card);
    }

    /// Draws the lines of what is marked in the last picture, and the ghosts, over all else that
    /// is on `view`. Where something is in front of them, lines are faint and ghosts are not there.
    pub fn draw_marks(&self, gpu: &Gpu, view: &wgpu::TextureView) {
        let Marks {
            strokes,
            part,
            marked,
            ..
        } = &self.marks;
        let there = part.is_some() || strokes.is_some() || self.marks.has_ghosts;
        let Some(scene) = self.depth.as_ref().filter(|_| there) else {
            return;
        };
        let marks = marked.look;
        let look_bytes: Vec<u8> = marks
            .color
            .into_iter()
            .chain([marks.wide, marks.behind, marks.edge, 0.0, 0.0])
            .flat_map(f32::to_le_bytes)
            .collect();
        let as_marks = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("look of marks"),
            size: look_bytes.len() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&as_marks, 0, &look_bytes);
        let look = |depth: &wgpu::Texture| depth.create_view(&Default::default());
        let (scene, format) = (look(scene), view.texture().format());
        let begun = |over, others: &[(u32, wgpu::BindingResource<'_>)]| {
            let pipeline = self.line(gpu, (format, over));
            let all = [
                (0, wgpu::BindingResource::TextureView(&scene)),
                (4, as_marks.as_entire_binding()),
            ];
            let all = all.iter().chain(others);
            let entries = all.map(|(binding, resource)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: resource.clone(),
            });
            let bindings = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("marks"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries.collect::<Vec<_>>(),
            });
            (pipeline, bindings)
        };
        let around = self.marks.depth.as_ref().map(look).zip(*part);
        let around = around.map(|(depth, part)| {
            let depth = wgpu::BindingResource::TextureView(&depth);
            (begun(Over::Around, &[(1, depth)]), part)
        });
        let [colors, far] = self
            .marks
            .ghosts
            .each_ref()
            .map(|one| one.as_ref().map(look));
        let ghosts = colors.zip(far).filter(|_| self.marks.has_ghosts);
        let ghosts = ghosts.map(|(colors, far)| {
            let both = [(3, &colors), (1, &far)];
            let both = both.map(|(at, view)| (at, wgpu::BindingResource::TextureView(view)));
            begun(Over::Ghosts, &both)
        });
        let strokes = strokes.as_ref();
        let input = [(2, self.input.as_entire_binding())];
        let strokes = strokes.map(|all| (all, begun(Over::Strokes, &input)));
        let mut work = gpu.device.create_command_encoder(&Default::default());
        let time = gpu.timed("marks");
        let count = [ghosts.is_some(), around.is_some(), strokes.is_some()];
        gpu.drew(count.map(u64::from).iter().sum());
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            timestamp_writes: time.writes(),
            label: Some("marks"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if let Some((pipeline, bindings)) = &ghosts {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some(((pipeline, bindings), [x, y, wide, high])) = &around {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.set_scissor_rect(*x, *y, *wide, *high);
            pass.draw(0..3, 0..1);
            let whole = view.texture().size();
            pass.set_scissor_rect(0, 0, whole.width, whole.height);
        }
        if let Some(((buffer, count), (pipeline, bindings))) = &strokes {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..*count);
        }
        drop(pass);
        gpu.queue.submit([work.finish()]);
    }

    fn line(&self, gpu: &Gpu, of: (wgpu::TextureFormat, Over)) -> wgpu::RenderPipeline {
        let mut lines = self.marks.lines.borrow_mut();
        if let Some((_, pipeline)) = lines.iter().find(|(is, _)| *is == of) {
            return pipeline.clone();
        }
        let (format, over) = of;
        let (vertex, point) = match over {
            Over::Ghosts => ("corner", "ghost"),
            Over::Around => ("corner", "point"),
            Over::Strokes => ("end", "stroke"),
        };
        let strokes = [Some(wgpu::VertexBufferLayout {
            array_stride: STROKE,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32
            ],
        })];
        let shader = shader(gpu, "marks", include_str!("marks.wgsl").into());
        let pipeline = wgpu::RenderPipelineDescriptor {
            label: Some("marks"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers: if over == Over::Strokes { &strokes } else { &[] },
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(point),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
            }),
            multiview_mask: None,
            cache: None,
        };
        let pipeline = gpu.device.create_render_pipeline(&pipeline);
        lines.push((of, pipeline.clone()));
        pipeline
    }

    /// Which thing of `moment` is seen at every point of a picture of this size: four bytes each,
    /// row by row from the top. They are its number and 1, the lowest byte first, and 0 where
    /// nothing is.
    pub fn numbers(
        &mut self,
        gpu: &Gpu,
        [width, height]: [u32; 2],
        moment: &Moment,
        meshes: &Meshes,
        pictures: &Pictures,
    ) -> Coming {
        gpu.picture_of(wgpu::TextureFormat::R32Uint, [width, height], &mut |view| {
            let size = view.texture().size();
            let whole = kino_frame::Part {
                whole: [width, height],
                at: [0; 2],
                size: [width, height],
            };
            let whole = (&moment.camera, whole);
            self.ready(gpu, whole, moment, (meshes, pictures), None);
            self.paints.look();
            let depth = depth(gpu, &mut self.depth, size).create_view(&Default::default());
            let mut work = gpu.device.create_command_encoder(&Default::default());
            let all = runs(self.list.iter().zip(0..), &|_| true);
            let on_card = (meshes, pictures);
            self.draw_places(gpu, &mut work, (Some(view), &depth), (&all, false), on_card);
            gpu.queue.submit([work.finish()]);
        })
    }

    /// Draws how far away that is which can hide other things.
    pub(crate) fn draw_first(
        &self,
        gpu: &Gpu,
        work: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        (plan, rows): (&Plan, &wgpu::Buffer),
        (meshes, pictures): (&Meshes, &Pictures),
    ) {
        let time = gpu.timed("hidden");
        let mut pass = work.begin_render_pass(&only_depth(depth, time.writes()));
        if !self.begins(&mut pass) {
            return;
        }
        pass.set_vertex_buffer(1, rows.slice(..));
        let mut now = None;
        for (looks, mesh, rows) in &plan.first {
            if now != Some(looks) {
                let draws = Draws::Depth(depth.texture().sample_count());
                (self.paints).set_places(gpu, &mut pass, pictures, looks, draws);
                now = Some(looks);
            }
            meshes.draw(&mut pass, *mesh, rows.clone(), false);
        }
        gpu.drew(plan.first.len() as u64);
    }

    /// Draws the numbers of things, or only how far away they are.
    pub(crate) fn draw_places(
        &self,
        gpu: &Gpu,
        work: &mut wgpu::CommandEncoder,
        (numbers, depth): (Option<&wgpu::TextureView>, &wgpu::TextureView),
        // With `true` they are those of the list, and what is hidden is not drawn.
        (runs, seen): (&[Run], bool),
        (meshes, pictures): (&Meshes, &Pictures),
    ) {
        let numbers = numbers.map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        });
        let draws = match numbers {
            Some(_) => Draws::Number,
            None => Draws::Depth(depth.texture().sample_count()),
        };
        let time = gpu.timed("depth");
        let before = meshes.drawn()[0];
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: numbers.as_slice(),
            ..only_depth(depth, time.writes())
        });
        if !self.begins(&mut pass) {
            return;
        }
        let mut now = None;
        for (at, (looks, mesh, rows)) in runs.iter().enumerate() {
            if now != Some(looks) {
                let paints = &self.paints;
                paints.set_places(gpu, &mut pass, pictures, looks, draws);
                now = Some(looks);
            }
            match seen {
                true => meshes.draw_seen(
                    &mut pass,
                    *mesh,
                    (runs.len() + at, rows.clone()),
                    &self.hidden,
                ),
                false => meshes.draw(&mut pass, *mesh, rows.clone(), false),
            }
        }
        gpu.drew(meshes.drawn()[0] - before);
    }
}

/// Of a pass that begins with nothing anywhere, and keeps how far away things are.
fn only_depth<'a>(
    depth: &'a wgpu::TextureView,
    timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'a>>,
) -> wgpu::RenderPassDescriptor<'a> {
    wgpu::RenderPassDescriptor {
        timestamp_writes,
        label: Some("places"),
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        ..Default::default()
    }
}
