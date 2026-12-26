//! What is marked in a picture on screen, and which thing is seen where. Neither changes anything
//! in the picture itself.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use kino_frame::{Camera, MeshKey, Moment, PaintKey};
use kino_gpu::{Coming, Gpu, wgpu};
use kino_math::{dot, subtract};

use crate::paints::{Draws, shader};
use crate::scene_pass::{Ready, depth};
use crate::{Meshes, ScenePass, Skipped};

/// Things that stand beside each other in the row and have the same paint and shape.
type Run = (PaintKey, MeshKey, Range<u32>);

/// What is marked in a picture.
#[derive(Clone, Debug, Default)]
pub struct Marked {
    /// Things by their numbers: each has a line around it.
    pub numbers: Vec<u32>,
    /// Lines through the scene, each from place to place in the world.
    pub ways: Vec<Vec<[f64; 3]>>,
}

/// What draws the lines around things, and those through the scene, for every format of a picture.
type Lines = Vec<((wgpu::TextureFormat, bool), wgpu::RenderPipeline)>;

#[derive(Default)]
pub(crate) struct Marks {
    marked: Marked,
    /// How far away the things are, as if there were nothing else. It is of the last picture when
    /// `is_there`.
    pub(crate) depth: Option<wgpu::Texture>,
    is_there: bool,
    /// The places of all ways of the last picture as its camera sees them, and which are of one.
    ways: Option<(wgpu::Buffer, Vec<Range<u32>>)>,
    lines: Rc<RefCell<Lines>>,
}

/// How many bytes the place of a way takes.
const PLACE: u64 = 12;

impl Marks {
    pub(crate) fn another(&self) -> Self {
        Self {
            lines: Rc::clone(&self.lines),
            ..Self::default()
        }
    }

    /// What of these is marked.
    pub(crate) fn runs(&self, ready: &[Ready]) -> Vec<Run> {
        let numbers = &self.marked.numbers;
        let is_marked = |one: &Ready| numbers.binary_search(&one.number).is_ok();
        match numbers.is_empty() {
            true => Vec::new(),
            false => runs(ready, &is_marked),
        }
    }

    /// Gets the ways onto the card. Says whether there are any.
    pub(crate) fn put_ways(&mut self, gpu: &Gpu, camera: &Camera) -> bool {
        self.ways = None;
        let Some(axes) = camera.axes().filter(|_| !self.marked.ways.is_empty()) else {
            return false;
        };
        let (mut all, mut which) = (Vec::new(), Vec::new());
        for way in &self.marked.ways {
            let first = (all.len() as u64 / PLACE) as u32;
            for place in way {
                let far = subtract(*place, camera.place.at);
                let here = axes.map(|axis| dot(axis, far) as f32);
                all.extend(here.map(f32::to_le_bytes).as_flattened());
            }
            // From each place to the next one.
            which.push(first..first + (way.len() as u32).saturating_sub(1));
        }
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ways"),
            size: (all.len() as u64).max(PLACE),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&buffer, 0, &all);
        self.ways = Some((buffer, which));
        true
    }
}

fn runs(ready: &[Ready], which: &dyn Fn(&Ready) -> bool) -> Vec<Run> {
    let mut all: Vec<Run> = Vec::new();
    for (one, row) in ready.iter().zip(0..) {
        if !which(one) {
            continue;
        }
        match all.last_mut() {
            Some((paint, mesh, rows))
                if (*paint, *mesh, rows.end) == (one.paint, one.mesh, row) =>
            {
                rows.end += 1;
            }
            _ => all.push((one.paint, one.mesh, row..row + 1)),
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
        marked: &[Run],
        meshes: &Meshes,
    ) {
        self.marks.is_there = !marked.is_empty();
        if marked.is_empty() {
            return;
        }
        let depth = depth(gpu, &mut self.marks.depth, size).create_view(&Default::default());
        self.draw_places(gpu, work, (None, &depth), marked, meshes);
    }

    /// Draws the lines of what is marked in the last picture, over all else that is on `view`.
    /// Where something is in front of them, they are faint.
    pub fn draw_marks(&self, gpu: &Gpu, view: &wgpu::TextureView) {
        let Marks { ways, is_there, .. } = &self.marks;
        let Some(scene) = self.depth.as_ref().filter(|_| *is_there || ways.is_some()) else {
            return;
        };
        let look = |depth: &wgpu::Texture| depth.create_view(&Default::default());
        let (scene, format) = (look(scene), view.texture().format());
        let begun = |is_way, other: wgpu::BindingResource<'_>| {
            let pipeline = self.line(gpu, (format, is_way));
            let resource = wgpu::BindingResource::TextureView(&scene);
            let bindings = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("marks"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource,
                    },
                    wgpu::BindGroupEntry {
                        binding: if is_way { 2 } else { 1 },
                        resource: other,
                    },
                ],
            });
            (pipeline, bindings)
        };
        let around = self.marks.depth.as_ref().filter(|_| *is_there).map(look);
        let around = around.map(|depth| begun(false, wgpu::BindingResource::TextureView(&depth)));
        let ways = ways.as_ref();
        let ways = ways.map(|ways| (ways, begun(true, self.input.as_entire_binding())));
        let mut work = gpu.device.create_command_encoder(&Default::default());
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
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
        if let Some((pipeline, bindings)) = &around {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some(((places, which), (pipeline, bindings))) = &ways {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.set_vertex_buffer(0, places.slice(..));
            pass.set_vertex_buffer(1, places.slice(PLACE.min(places.size() - PLACE)..));
            for pieces in which {
                pass.draw(0..6, pieces.clone());
            }
        }
        drop(pass);
        gpu.queue.submit([work.finish()]);
    }

    fn line(&self, gpu: &Gpu, of: (wgpu::TextureFormat, bool)) -> wgpu::RenderPipeline {
        let mut lines = self.marks.lines.borrow_mut();
        if let Some((_, pipeline)) = lines.iter().find(|(is, _)| *is == of) {
            return pipeline.clone();
        }
        let (format, is_way) = of;
        let place = |at: usize| wgpu::VertexBufferLayout {
            array_stride: PLACE,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: [
                &wgpu::vertex_attr_array![0 => Float32x3],
                &wgpu::vertex_attr_array![1 => Float32x3],
            ][at],
        };
        let places = [Some(place(0)), Some(place(1))];
        let shader = shader(gpu, "marks", include_str!("marks.wgsl").into());
        let pipeline = wgpu::RenderPipelineDescriptor {
            label: Some("marks"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some(if is_way { "end" } else { "corner" }),
                compilation_options: Default::default(),
                buffers: if is_way { &places } else { &[] },
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(if is_way { "way" } else { "point" }),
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
    ) -> Coming {
        gpu.picture_of(wgpu::TextureFormat::R32Uint, [width, height], &mut |view| {
            let size = view.texture().size();
            let ready = self.ready(gpu, size, moment, meshes, &mut Skipped::default());
            self.write_things(gpu, &ready, &|thing, _| [thing.number + 1, 0]);
            self.paints.look();
            let depth = depth(gpu, &mut self.depth, size).create_view(&Default::default());
            let mut work = gpu.device.create_command_encoder(&Default::default());
            let all = runs(&ready, &|_| true);
            self.draw_places(gpu, &mut work, (Some(view), &depth), &all, meshes);
            gpu.queue.submit([work.finish()]);
        })
    }

    /// Draws the numbers of things, or only how far away they are.
    fn draw_places(
        &self,
        gpu: &Gpu,
        work: &mut wgpu::CommandEncoder,
        (numbers, depth): (Option<&wgpu::TextureView>, &wgpu::TextureView),
        runs: &[Run],
        meshes: &Meshes,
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
            None => Draws::Depth,
        };
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("places"),
            color_attachments: numbers.as_slice(),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        if !self.begins(&mut pass) {
            return;
        }
        let mut now = None;
        for (paint, mesh, rows) in runs {
            if now != Some(*paint) {
                pass.set_pipeline(&self.paints.places(gpu, *paint, draws));
                now = Some(*paint);
            }
            meshes.draw(&mut pass, *mesh, rows.clone());
        }
    }
}
