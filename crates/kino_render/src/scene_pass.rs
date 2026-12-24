use std::f64::consts::PI;

use kino_frame::{Behind, Camera, Light, MeshKey, Moment, PaintKey, Thing};
use kino_gpu::{Gpu, wgpu};
use kino_math::{dot, subtract, unit};
use kino_shade::Paint;

use crate::paints::{Now, Paints};
use crate::{Meshes, WrongPaint};

/// How bright white is: a camera set for a sunny day, exposure value 15 at ISO 100. The 1.2
/// is the usual allowance for what a lens keeps for itself. The shader has the same number.
const WHITE: f64 = 1.2 * 32768.0;

/// Enough to be far beyond white, and little enough that nothing overflows on the card.
const BRIGHTEST: f64 = 1e18;

pub(crate) const POINT: [wgpu::VertexAttribute; 2] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3];
pub(crate) const THING: [wgpu::VertexAttribute; 8] = wgpu::vertex_attr_array![
    2 => Float32x3, 3 => Float32x3, 4 => Float32x3, 5 => Float32x3,
    6 => Float32x3, 7 => Float32x3, 8 => Float32x3, 9 => Uint32
];
/// How many bytes that is.
pub(crate) const THING_BYTES: u64 = 7 * 12 + 4;

/// What was left out of a picture, and why. A thing is counted once, for the first reason
/// that fits, in this order. Then what is not drawn as it should be.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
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
    /// How many paints in it are not ready. The same picture is another one a little later.
    pub waiting: u32,
    /// The paints in it that cannot be used.
    pub wrong: Vec<WrongPaint>,
}

/// Draws the light of moments onto pictures of one format, which has to hold more than white.
/// Where nothing is but a colour of the screen, the opacity is 0. Pictures
/// of another size are better drawn with [`ScenePass::another`].
pub struct ScenePass {
    pub(crate) paints: Paints,
    input: wgpu::Buffer,
    /// Where the things are and what they are like, and what the shaders see of that.
    things: Option<(wgpu::Buffer, wgpu::Buffer, wgpu::BindGroup)>,
    depth: Option<wgpu::Texture>,
}

/// A thing as the card gets it: where it is, how it is turned, how its normals are, and what its
/// surface is like.
struct Ready {
    order: (PaintKey, MeshKey, u32),
    values: [[f32; 3]; 7],
    surface: [f32; 16],
}

impl ScenePass {
    /// Gets ready to draw. `format` is that of the pictures.
    #[must_use]
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        Self::with(gpu, Paints::new(gpu, format))
    }

    /// One for other pictures of the same format. What does not depend on the picture is there
    /// only once.
    #[must_use]
    pub fn another(&self, gpu: &Gpu) -> Self {
        Self::with(gpu, self.paints.clone())
    }

    fn with(gpu: &Gpu, paints: Paints) -> Self {
        let input = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene"),
            size: size_of::<[[f32; 4]; 4]>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            paints,
            input,
            things: None,
            depth: None,
        }
    }

    /// Gives the card a paint, for this one and all that were made from it. Does nothing and
    /// gives `false` when the key is taken: a paint that changed needs a new one. Until the card
    /// has read it, what has this paint is drawn in a simple way.
    pub fn put_paint(&self, gpu: &Gpu, key: PaintKey, paint: &Paint) -> bool {
        self.paints.put(gpu, key, paint)
    }

    /// Waits until the card has read every paint. What is drawn after that stays.
    pub fn settled(&self) -> impl Future<Output = ()> + use<> {
        self.paints.settled()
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
        self.paints.look();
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
        if let Some((things, _, bindings)) = &self.things {
            pass.set_bind_group(0, bindings, &[]);
            pass.set_vertex_buffer(1, things.slice(..));
            let mut first = 0;
            for painted in ready.chunk_by(|a, b| a.order.0 == b.order.0) {
                let pipeline = match self.paints.now(painted[0].order.0) {
                    Now::Ready(pipeline) => pipeline,
                    Now::Waiting(plain) => {
                        skipped.waiting += 1;
                        plain
                    }
                    Now::Wrong(checks, why) => {
                        skipped.wrong.push(why);
                        checks
                    }
                };
                pass.set_pipeline(&pipeline);
                for same in painted.chunk_by(|a, b| a.order.1 == b.order.1) {
                    let next = first + same.len() as u32;
                    if let Some(Some(mesh)) = meshes.get(same[0].order.1) {
                        pass.set_vertex_buffer(0, mesh.points.slice(..));
                        pass.set_index_buffer(mesh.corners.slice(..), wgpu::IndexFormat::Uint32);
                        pass.draw_indexed(0..mesh.count, 0, first..next);
                    }
                    first = next;
                }
            }
        }
        drop(pass);
        gpu.queue.submit([work.finish()]);
        skipped
    }

    /// Gets the things onto the card. The buffers only ever grow.
    fn write_things(&mut self, gpu: &Gpu, ready: &[Ready]) {
        if ready.is_empty() {
            return;
        }
        let rows = ready.iter().zip(0_u32..).flat_map(|(thing, row)| {
            let values = bytes(thing.values.as_flattened());
            values.into_iter().chain(row.to_le_bytes())
        });
        let rows: Vec<u8> = rows.collect();
        let surfaces: Vec<f32> = ready.iter().flat_map(|thing| thing.surface).collect();
        let surfaces = bytes(&surfaces);
        let enough = |(things, ..): &(wgpu::Buffer, _, _)| things.size() >= rows.len() as u64;
        let there = self.things.take().filter(enough).unwrap_or_else(|| {
            let room = ready.len().next_power_of_two() as u64;
            let buffer = |label, size, usage| {
                gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: size * room,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            let things = buffer("things", THING_BYTES, wgpu::BufferUsages::VERTEX);
            let surfaces = buffer("surfaces", 64, wgpu::BufferUsages::STORAGE);
            let bindings = self.paints.bind(gpu, &self.input, &surfaces);
            (things, surfaces, bindings)
        });
        let (things, are, _) = self.things.insert(there);
        gpu.queue.write_buffer(things, 0, &rows);
        gpu.queue.write_buffer(are, 0, &surfaces);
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
    let surface = thing.surface.numbers();
    let places = [at, x, y, z];
    let mut numbers = places.as_flattened().iter().chain(&surface);
    if !numbers.all(|x| x.is_finite()) {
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
        order: (thing.paint, thing.mesh, thing.number),
        values: [at, x, y, z, nx, ny, nz],
        surface,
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
