use std::f64::consts::PI;

use kino_frame::{Behind, Camera, Light, MeshKey, Moment, Thing};
use kino_gpu::{Gpu, wgpu};
use kino_math::{dot, subtract, unit};

use crate::Meshes;

/// How bright white is: a camera set for a sunny day, exposure value 15 at ISO 100. The 1.2
/// is the usual allowance for what a lens keeps for itself.
const WHITE: f64 = 1.2 * 32768.0;

/// Enough to be far beyond white, and little enough that nothing overflows on the card.
const BRIGHTEST: f64 = 1e18;

const POINT: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
const THING: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    2 => Float32x3, 3 => Float32x3, 4 => Float32x3, 5 => Float32x3,
    6 => Float32x3, 7 => Float32x3, 8 => Float32x3, 9 => Float32x3
];

/// What was left out of a picture, and why. A thing is counted once, for the first reason
/// that fits, in this order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skipped {
    /// Things that are not to be seen.
    pub hidden: u32,
    /// Things with a value that is not a number, or too large for the card.
    pub not_a_number: u32,
    /// Things that are flat in at least one direction or have an empty shape.
    pub no_size: u32,
    /// Things whose shape was never put on the card.
    pub no_mesh: u32,
    /// Lights with an unusable value, and every sun and every light from around but the first.
    pub lights: u32,
    /// The camera cannot take a picture. There is only the background then, and nothing else
    /// is counted.
    pub camera: bool,
}

/// Draws the light of moments onto pictures of one format, which has to hold more than white.
/// Where nothing is but a colour of the screen, the opacity is 0. Pictures
/// of another size are better drawn with [`ScenePass::another`].
pub struct ScenePass {
    pipeline: wgpu::RenderPipeline,
    input: wgpu::Buffer,
    bindings: wgpu::BindGroup,
    things: Option<wgpu::Buffer>,
    depth: Option<wgpu::Texture>,
}

/// A thing as the card gets it: where it is, how it is turned, how its normals are, its colour.
struct Ready {
    order: (MeshKey, u32),
    values: [[f32; 3]; 8],
}

impl ScenePass {
    /// Gets ready to draw. `format` is that of the pictures.
    #[must_use]
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let shader = gpu
            .device
            .create_shader_module(wgpu::include_wgsl!("scene_pass.wgsl"));
        let buffers = [
            Some(wgpu::VertexBufferLayout {
                array_stride: 24,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &POINT,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<[[f32; 3]; 8]>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &THING,
            }),
        ];
        let pipeline = gpu
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("scene"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("corner"),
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
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("point"),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            });
        Self::with(gpu, pipeline)
    }

    /// One for other pictures of the same format. What does not depend on the picture is there
    /// only once.
    #[must_use]
    pub fn another(&self, gpu: &Gpu) -> Self {
        Self::with(gpu, self.pipeline.clone())
    }

    fn with(gpu: &Gpu, pipeline: wgpu::RenderPipeline) -> Self {
        let input = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene"),
            size: size_of::<[[f32; 4]; 4]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bindings = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: input.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            input,
            bindings,
            things: None,
            depth: None,
        }
    }

    /// Draws `moment` over all of `view` and says what was left out.
    pub fn draw(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        moment: &Moment,
        meshes: &Meshes,
    ) -> Skipped {
        let size = view.texture().size();
        let aspect = f64::from(size.width) / f64::from(size.height);
        let mut skipped = Skipped::default();
        let mut ready = Vec::new();
        if let Some((lens, axes)) = lens(&moment.camera, aspect) {
            let [toward_sun, sun, around] = lights(&moment.lights, &axes, &mut skipped);
            let input = [lens, toward_sun, sun, around].map(|[x, y, z]| [x, y, z, 0.0]);
            gpu.queue
                .write_buffer(&self.input, 0, &bytes(input.as_flattened()));
            for thing in &moment.things {
                match prepare(thing, &moment.camera, &axes, meshes) {
                    Ok(values) => ready.push(values),
                    Err(count) => *count(&mut skipped) += 1,
                }
            }
            // Of two surfaces at the same depth the first one stays. So the order must not
            // depend on the order in which the things came.
            kino_math::sort_by(&mut ready, |a, b| a.order.cmp(&b.order));
        } else {
            skipped.camera = true;
        }
        self.write_things(gpu, &ready);
        let depth = self.depth(gpu, size).create_view(&Default::default());

        let mut work = gpu.device.create_command_encoder(&Default::default());
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(behind(moment.background)),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: wgpu::StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        if let Some(things) = &self.things {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bindings, &[]);
            pass.set_vertex_buffer(1, things.slice(..));
            let mut first = 0;
            for same in ready.chunk_by(|a, b| a.order.0 == b.order.0) {
                let next = first + same.len() as u32;
                if let Some(Some(mesh)) = meshes.get(same[0].order.0) {
                    pass.set_vertex_buffer(0, mesh.points.slice(..));
                    pass.set_index_buffer(mesh.corners.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..mesh.count, 0, first..next);
                }
                first = next;
            }
        }
        drop(pass);
        gpu.queue.submit([work.finish()]);
        skipped
    }

    /// Gets the things onto the card. The buffer only ever grows.
    fn write_things(&mut self, gpu: &Gpu, ready: &[Ready]) {
        if ready.is_empty() {
            return;
        }
        let values: Vec<f32> = ready
            .iter()
            .flat_map(|thing| thing.values.as_flattened())
            .copied()
            .collect();
        let bytes = bytes(&values);
        let needed = bytes.len() as u64;
        let buffer = match self.things.take() {
            Some(buffer) if buffer.size() >= needed => buffer,
            _ => gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("things"),
                size: needed.next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        };
        gpu.queue.write_buffer(&buffer, 0, &bytes);
        self.things = Some(buffer);
    }

    /// How far away each point of the picture is, in a texture of the same size.
    fn depth(&mut self, gpu: &Gpu, size: wgpu::Extent3d) -> &wgpu::Texture {
        if self
            .depth
            .as_ref()
            .is_some_and(|depth| depth.size() != size)
        {
            self.forget_depth();
        }
        self.depth.get_or_insert_with(|| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("depth"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Depth32Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        })
    }

    /// A browser keeps what is only dropped until it clears away.
    fn forget_depth(&mut self) {
        if let Some(depth) = self.depth.take() {
            depth.destroy();
        }
    }
}

impl Drop for ScenePass {
    fn drop(&mut self) {
        self.forget_depth();
    }
}

type Axes = [[f64; 3]; 3];

/// The lens as the shader wants it, and the camera's axes. `None` when it takes no picture.
fn lens(camera: &Camera, aspect: f64) -> Option<([f32; 3], Axes)> {
    let axes = camera.axes()?;
    let [sx, sy] = camera.scale(aspect);
    let lens = [sx, sy, camera.near].map(|x| x as f32);
    let fine = lens.iter().all(|x| x.is_normal() && *x > 0.0);
    fine.then_some((lens, axes))
}

/// `v` as the camera sees it: how far to its right, up and back.
fn seen_from(axes: &Axes, v: [f64; 3]) -> [f32; 3] {
    axes.map(|axis| dot(v, axis) as f32)
}

/// Where the sun is, and what a white surface sends to the camera of its light and of that
/// from around.
fn lights(lights: &[Light], axes: &Axes, skipped: &mut Skipped) -> [[f32; 3]; 3] {
    let (mut sun, mut around) = (None, None);
    for light in lights {
        let used = match *light {
            Light::Sun { toward, lux, color } if sun.is_none() => {
                sun = unit(toward.map(f64::from))
                    .map(|toward| seen_from(axes, toward))
                    .zip(sent(lux, color));
                sun.is_some()
            }
            Light::Around { lux, color } if around.is_none() => {
                around = sent(lux, color);
                around.is_some()
            }
            _ => false,
        };
        skipped.lights += u32::from(!used);
    }
    let (toward_sun, sun) = sun.unwrap_or_default();
    [toward_sun, sun, around.unwrap_or_default()]
}

/// What a white surface that faces the light sends to the camera, where 1 is white.
fn sent(lux: f32, color: [f32; 3]) -> Option<[f32; 3]> {
    let fine = lux.is_finite() && color.iter().all(|x| x.is_finite());
    fine.then(|| {
        color.map(|x| {
            let sent = f64::from(lux) * f64::from(x) / PI / WHITE;
            sent.clamp(-BRIGHTEST, BRIGHTEST) as f32
        })
    })
}

/// Which count of [`Skipped`] goes up.
type Reason = fn(&mut Skipped) -> &mut u32;

fn prepare(thing: &Thing, camera: &Camera, axes: &Axes, meshes: &Meshes) -> Result<Ready, Reason> {
    if !thing.seen {
        return Err(|skipped| &mut skipped.hidden);
    }
    let turn = thing.place.turn;
    let at = seen_from(axes, subtract(thing.place.at, camera.place.at));
    let [x, y, z] = turn.columns().map(|column| seen_from(axes, column));
    if ![at, x, y, z, thing.color]
        .iter()
        .flatten()
        .all(|x| x.is_finite())
    {
        return Err(|skipped| &mut skipped.not_a_number);
    }
    let mesh = meshes.get(thing.mesh);
    if turn.determinant() == 0.0 || matches!(mesh, Some(None)) {
        return Err(|skipped| &mut skipped.no_size);
    }
    if mesh.is_none() {
        return Err(|skipped| &mut skipped.no_mesh);
    }
    let cofactors = turn.cofactors();
    let largest = cofactors
        .iter()
        .flatten()
        .fold(0.0, |largest: f64, x| largest.max(x.abs()));
    let [nx, ny, nz] = cofactors.map(|column| seen_from(axes, column.map(|x| x / largest)));
    Ok(Ready {
        order: (thing.mesh, thing.number),
        values: [at, x, y, z, nx, ny, nz, thing.color],
    })
}

/// The light behind everything, and nothing where that is a colour of the screen.
fn behind(background: Behind) -> wgpu::Color {
    let (Behind::Light(color) | Behind::Screen(color)) = background;
    if matches!(background, Behind::Screen(_)) || color.iter().any(|x| !x.is_finite()) {
        return wgpu::Color::TRANSPARENT;
    }
    let [r, g, b] = color.map(f64::from);
    wgpu::Color { r, g, b, a: 1.0 }
}

fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|x| x.to_le_bytes()).collect()
}
