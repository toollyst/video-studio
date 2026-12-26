//! What is marked in a picture on screen, and which thing is seen where. Neither changes anything
//! in the picture itself.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use kino_frame::{MeshKey, Moment, PaintKey};
use kino_gpu::{Coming, Gpu, wgpu};

use crate::paints::{Draws, shader};
use crate::scene_pass::{Ready, depth};
use crate::{Meshes, ScenePass, Skipped};

/// Things that stand beside each other in the row and have the same paint and shape.
type Run = (PaintKey, MeshKey, Range<u32>);

/// What draws the line, for every format of a picture.
type Lines = Vec<(wgpu::TextureFormat, wgpu::RenderPipeline)>;

#[derive(Default)]
pub(crate) struct Marks {
    /// The numbers of the things, in their order.
    numbers: Vec<u32>,
    /// How far away they are, as if there were nothing else. It is of the last picture when
    /// `is_there`.
    pub(crate) depth: Option<wgpu::Texture>,
    is_there: bool,
    lines: Rc<RefCell<Lines>>,
}

impl Marks {
    pub(crate) fn another(&self) -> Self {
        Self {
            lines: Rc::clone(&self.lines),
            ..Self::default()
        }
    }

    /// What of these is marked.
    pub(crate) fn runs(&self, ready: &[Ready]) -> Vec<Run> {
        let is_marked = |one: &Ready| self.numbers.binary_search(&one.number).is_ok();
        match self.numbers.is_empty() {
            true => Vec::new(),
            false => runs(ready, &is_marked),
        }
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
    /// Which things are marked from the next picture on, by their numbers.
    pub fn mark(&mut self, mut numbers: Vec<u32>) {
        kino_math::sort_by(&mut numbers, Ord::cmp);
        self.marks.numbers = numbers;
    }

    /// Draws only how far away these are, for [`ScenePass::draw_line`].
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

    /// Draws a line around what is marked in the last picture, over all else that is on `view`.
    /// Where something is in front of it, it is faint.
    pub fn draw_line(&self, gpu: &Gpu, view: &wgpu::TextureView) {
        let (true, Some(scene), Some(marked)) =
            (self.marks.is_there, &self.depth, &self.marks.depth)
        else {
            return;
        };
        let pipeline = self.line(gpu, view.texture().format());
        let views = [scene, marked].map(|depth| depth.create_view(&Default::default()));
        let entries = [0, 1].map(|binding| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(&views[binding as usize]),
        });
        let bindings = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("marks"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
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
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        gpu.queue.submit([work.finish()]);
    }

    fn line(&self, gpu: &Gpu, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let mut lines = self.marks.lines.borrow_mut();
        if let Some((_, pipeline)) = lines.iter().find(|(is, _)| *is == format) {
            return pipeline.clone();
        }
        let shader = shader(gpu, "marks", include_str!("marks.wgsl").into());
        let pipeline = wgpu::RenderPipelineDescriptor {
            label: Some("marks"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("point"),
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
        lines.push((format, pipeline.clone()));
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
