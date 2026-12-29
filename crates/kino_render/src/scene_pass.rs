use std::sync::Arc;

use kino_frame::{
    Behind, Camera, Maps, MeshKey, Moment, PaintKey, PictureKey, Repeat, Slot, Thing,
};
use kino_gpu::{Gpu, wgpu};
use kino_math::{dot, subtract};
use kino_shade::Paint;

use crate::lamps::{self, lamps};
use crate::marks::Marks;
use crate::paints::{Looks, Now, Paints};
use crate::pictures::{Pictures, TAKE_BYTES};
use crate::shadows::{self, Plan};
use crate::{Meshes, WrongPaint};

/// Enough to be far beyond white, and little enough that nothing overflows on the card.
pub(crate) const BRIGHTEST: f64 = 1e18;

pub(crate) const POINT: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 10 => Float32x2];
pub(crate) const THING: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
    2 => Float32x3, 3 => Float32x3, 4 => Float32x3, 5 => Float32x3,
    6 => Float32x3, 7 => Float32x3, 8 => Float32x3, 9 => Uint32, 11 => Uint32x2
];
/// How many bytes that is.
pub(crate) const THING_BYTES: u64 = 7 * 12 + 4 + 8;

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
    /// Lights with an unusable value, and every light from around but the first.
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
    pub(crate) input: wgpu::Buffer,
    /// Where the things are, what they are like and what they take out of pictures.
    things: Option<[wgpu::Buffer; 3]>,
    /// The lights, and which of them are in which part of the picture.
    lamps: [wgpu::Buffer; 2],
    /// Which parts of the picture are looked at from which sun, and what is seen there.
    plan: Plan,
    shadows: shadows::OnCard,
    /// Whether every point only looks at the lights that reach it.
    pub(crate) in_cells: bool,
    /// What the shaders see of that.
    bindings: Option<wgpu::BindGroup>,
    pub(crate) depth: Option<wgpu::Texture>,
    pub(crate) marks: Marks,
}

/// A thing as the card gets it: where it is, how it is turned, how its normals are, and what its
/// surface is like.
pub(crate) struct Ready {
    pub(crate) paint: PaintKey,
    maps: Option<Arc<Maps>>,
    pub(crate) mesh: MeshKey,
    pub(crate) number: u32,
    /// Whether it is only there faintly. Then the number is its color.
    ghost: bool,
    pub(crate) shadow: bool,
    pub(crate) values: [[f32; 3]; 7],
    surface: [f32; 16],
    /// Whether nothing can be at some points of it.
    pub(crate) holes: bool,
    /// The first of what it takes out of pictures and how many, and the same for what makes holes.
    takes: [u32; 2],
    pub(crate) hole_takes: [u32; 2],
}

impl Ready {
    fn pictures(&self) -> &[(PictureKey, Repeat)] {
        self.maps.as_ref().map_or(&[], |maps| &maps.pictures)
    }

    /// How to draw where it is.
    pub(crate) fn looks(&self) -> Looks {
        Looks {
            paint: self.paint,
            holes: self.holes.then(|| self.pictures().to_vec()),
        }
    }

    /// Its number and what makes holes in it, for what only looks which thing is where.
    pub(crate) fn numbered(&self, number: u32) -> [u32; 2] {
        let [first, count] = self.hole_takes;
        [number, first << 4 | count]
    }
}

/// Where every picture lies on what has it, and which one that is.
pub(crate) type Takes = Vec<[u32; 12]>;

impl ScenePass {
    /// Gets ready to draw. `format` is that of the pictures.
    #[must_use]
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        Self::with(
            gpu,
            Paints::new(gpu, format),
            Marks::default(),
            shadows::Maps::default(),
        )
    }

    /// One for other pictures of the same format. What does not depend on the picture is there
    /// only once.
    #[must_use]
    pub fn another(&self, gpu: &Gpu) -> Self {
        Self::with(
            gpu,
            self.paints.clone(),
            self.marks.another(),
            self.shadows.maps.clone(),
        )
    }

    fn with(gpu: &Gpu, paints: Paints, marks: Marks, maps: shadows::Maps) -> Self {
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
            lamps: [64, 4].map(|size| storage(gpu, "lamps", size)),
            plan: Plan::default(),
            shadows: shadows::OnCard::new(maps),
            in_cells: true,
            bindings: None,
            depth: None,
            marks,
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
        pictures: &Pictures,
    ) -> Skipped {
        let size = view.texture().size();
        let mut skipped = Skipped::default();
        let mut all = self.ready(gpu, size, moment, meshes, Some(&mut skipped));
        let count = all.len();
        all.extend(self.ghosts(&moment.camera, meshes));
        let takes = self.take(&mut all, meshes, pictures);
        self.write_things(gpu, &all, &takes, &|thing| match thing.ghost {
            true => thing.numbered(thing.number),
            false => thing.takes,
        });
        self.paints.look();
        let ready = &all[..count];
        self.draw_shadows(gpu, ready, meshes, pictures);
        let marked = self.marks.runs(ready);
        let is_marked = !marked.is_empty() || all.len() > count;
        let is_marked = self.marks.put_strokes(gpu, &moment.camera) || is_marked;
        let depth = depth(gpu, &mut self.depth, size).create_view(&Default::default());

        let mut work = gpu.device.create_command_encoder(&Default::default());
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(behind(moment)),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: match is_marked {
                        true => wgpu::StoreOp::Store,
                        false => wgpu::StoreOp::Discard,
                    },
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        if self.begins(&mut pass) {
            let shaded = self.plan.has_shadows();
            let mut first = 0;
            for painted in ready.chunk_by(|a, b| a.paint == b.paint) {
                let any = [false, true].map(|holes| {
                    let mut all = painted.iter();
                    all.any(|one| one.holes == holes && !one.pictures().is_empty())
                });
                let (bare, with) = match self.paints.now(gpu, painted[0].paint, any, shaded) {
                    Now::Ready(ready) => (ready.bare, ready.pictured),
                    Now::Waiting(plain) => {
                        skipped.waiting += 1;
                        (plain, [None, None])
                    }
                    Now::Wrong(checks, why) => {
                        skipped.wrong.push(why);
                        (checks, [None, None])
                    }
                };
                let same =
                    |a: &Ready, b: &Ready| a.holes == b.holes && a.pictures() == b.pictures();
                for pictured in painted.chunk_by(same) {
                    let list = pictured[0].pictures();
                    let with = with[usize::from(pictured[0].holes)].as_ref();
                    let with = with.filter(|_| !list.is_empty());
                    pass.set_pipeline(with.unwrap_or(&bare));
                    let group = pictures.group(gpu, self.paints.blank(), list);
                    pass.set_bind_group(1, &group, &[]);
                    for same in pictured.chunk_by(|a, b| a.mesh == b.mesh) {
                        let next = first + same.len() as u32;
                        meshes.draw(&mut pass, same[0].mesh, first..next);
                        first = next;
                    }
                }
            }
        }
        drop(pass);
        let part = self.marks.part(ready, meshes, &moment.camera, size);
        let on_card = (meshes, pictures);
        self.draw_marked(gpu, &mut work, size, (&marked, part), on_card);
        self.draw_ghosts(gpu, &mut work, size, (&all, count), on_card);
        gpu.queue.submit([work.finish()]);
        skipped
    }

    /// The ghosts as this camera sees them, those that share a shape beside each other.
    fn ghosts(&self, camera: &Camera, meshes: &Meshes) -> Vec<Ready> {
        let (ghosts, axes) = (self.marks.ghosts(), camera.axes());
        let Some(axes) = axes.filter(|_| !ghosts.is_empty()) else {
            return Vec::new();
        };
        let all = ghosts.iter().flat_map(|ghost| {
            let number = u32::from_le_bytes(ghost.color);
            let ready = ghost.things.iter();
            let ready = ready.filter_map(|thing| prepare(thing, camera, &axes, meshes).ok());
            let ready = ready.filter_map(|one| self.there(one));
            ready.map(move |one| Ready {
                number,
                ghost: true,
                ..one
            })
        });
        let mut all: Vec<_> = all.collect();
        kino_math::sort_by(&mut all, |a, b| (a.paint, a.mesh).cmp(&(b.paint, b.mesh)));
        all
    }

    /// The same with whether it can have holes, and nothing when it is one as a whole.
    fn there(&self, one: Ready) -> Option<Ready> {
        let mut takes = one.maps.iter().flat_map(|maps| &maps.takes);
        let [_, cuts] = self.paints.does(one.paint);
        let holes = cuts || takes.any(|take| take.slot == Slot::Opacity);
        let [.., opacity] = one.surface;
        (holes || opacity >= 0.5).then_some(Ready { holes, ..one })
    }

    /// Looks up where the pictures lie on these.
    pub(crate) fn take(&self, all: &mut [Ready], meshes: &Meshes, pictures: &Pictures) -> Takes {
        let mut takes = Takes::new();
        for one in all {
            let Some(maps) = &one.maps else { continue };
            let uvs = meshes.get(one.mesh).flatten();
            let uvs = uvs.is_some_and(|mesh| mesh.uvs);
            let first = takes.len() as u32;
            for take in &maps.takes {
                let Some(row) = pictures.take(maps, take, uvs) else {
                    continue;
                };
                if take.slot == Slot::Opacity {
                    one.hole_takes = [takes.len() as u32, 1];
                }
                takes.push(row);
            }
            one.takes = [first, takes.len() as u32 - first];
            if self.paints.does(one.paint)[1] {
                one.hole_takes = one.takes;
            }
        }
        takes
    }

    /// Whether there is something to draw. Then the things and what they are like are there for it.
    pub(crate) fn begins(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let (Some([things, ..]), Some(bindings)) = (&self.things, &self.bindings) else {
            return false;
        };
        pass.set_bind_group(0, bindings, &[]);
        pass.set_vertex_buffer(1, things.slice(..));
        true
    }

    /// What of `moment` can be drawn in a picture of this size, in the order in which it is.
    pub(crate) fn ready(
        &mut self,
        gpu: &Gpu,
        size: wgpu::Extent3d,
        moment: &Moment,
        meshes: &Meshes,
        skipped: Option<&mut Skipped>,
    ) -> Vec<Ready> {
        let is_picture = skipped.is_some();
        let mut unsaid = Skipped::default();
        let skipped = skipped.unwrap_or(&mut unsaid);
        let aspect = f64::from(size.width) / f64::from(size.height);
        let mut ready = Vec::new();
        if let Some((lens, deep, axes)) = lens(&moment.camera, aspect) {
            for thing in moment.all() {
                match prepare(thing, &moment.camera, &axes, meshes) {
                    Ok(one) => match self.there(one) {
                        Some(one) => ready.push(one),
                        None => skipped.hidden += 1,
                    },
                    Err(count) => *count(skipped) += 1,
                }
            }
            // Of two surfaces at the same depth the first one stays. So the order must not
            // depend on the order in which the things came.
            let order = |one: &Ready| (one.mesh, one.number);
            kino_math::sort_by(&mut ready, |a, b| {
                let group = |one: &Ready| (one.paint, one.holes);
                let groups = group(a).cmp(&group(b));
                let groups = groups.then_with(|| a.pictures().cmp(b.pictures()));
                groups.then(order(a).cmp(&order(b)))
            });
            // In a plan they would only be in the way.
            self.plan = if is_picture && moment.camera.flat.is_none() {
                let (camera, size) = (&moment.camera, [size.width, size.height]);
                let axes = &axes;
                let seen = shadows::Seen {
                    axes,
                    camera,
                    lens,
                    size,
                    white: moment.camera.white(),
                };
                shadows::plan(&moment.lights, &seen, &ready, meshes, &self.paints)
            } else {
                Plan::default()
            };
            skipped.lights += self.plan.left_out;
            let white = moment.camera.white();
            let seen = lamps::Seen {
                axes: &axes,
                from: moment.camera.place.at,
                lens: (self.in_cells && moment.camera.flat.is_none()).then_some(lens),
                size: [size.width, size.height],
                white,
                shadows: &self.plan,
            };
            let (lit, left_out) = lamps(&moment.lights, &seen);
            skipped.lights += left_out;
            let [r, g, b] = lit.around;
            let around = [r, g, b, lit.words as f32];
            let lens = [lens[0], lens[1], lens[2], white as f32];
            let input = [lens, deep, around, lit.cells];
            let bits = lit.bits.iter().flat_map(|x| x.to_le_bytes()).collect();
            let rows = bytes(lit.rows.as_flattened());
            self.write_lamps(gpu, [rows, bits]);
            gpu.queue
                .write_buffer(&self.input, 0, &bytes(input.as_flattened()));
        } else {
            self.plan = Plan::default();
            skipped.camera = true;
        }
        ready
    }

    /// Gets the lights onto the card. The buffers only ever grow.
    fn write_lamps(&mut self, gpu: &Gpu, all: [Vec<u8>; 2]) {
        for (there, bytes) in self.lamps.iter_mut().zip(all) {
            let size = bytes.len() as u64;
            if there.size() < size {
                let rows = size.div_ceil(48).next_power_of_two();
                *there = storage(gpu, "lamps", rows * 48);
                self.bindings = None;
            }
            gpu.queue.write_buffer(there, 0, &bytes);
        }
    }

    /// Gets the things onto the card. The buffers only ever grow.
    /// `numbers` gives the two that a thing has on its surface.
    pub(crate) fn write_things(
        &mut self,
        gpu: &Gpu,
        ready: &[Ready],
        takes: &Takes,
        numbers: &dyn Fn(&Ready) -> [u32; 2],
    ) {
        if ready.is_empty() {
            return;
        }
        let mut things = Vec::new();
        for (thing, row) in ready.iter().zip(0_u32..) {
            things.extend(bytes(thing.values.as_flattened()));
            let [a, b] = numbers(thing);
            let numbers = [row, a, b];
            things.extend(numbers.map(u32::to_le_bytes).as_flattened());
        }
        let surfaces: Vec<f32> = ready.iter().flat_map(|thing| thing.surface).collect();
        let takes = takes.as_flattened().iter().flat_map(|x| x.to_le_bytes());
        let all = [things, bytes(&surfaces), takes.collect()];
        let enough = |there: &[wgpu::Buffer; 3]| {
            let mut both = there.iter().zip(&all);
            both.all(|(there, bytes)| there.size() >= bytes.len() as u64)
        };
        let there = self.things.take().filter(enough).unwrap_or_else(|| {
            self.bindings = None;
            let buffer = |at: usize, label, row: u64, usage| {
                let rows = (all[at].len() as u64).div_ceil(row).next_power_of_two();
                gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: row * rows,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            [
                buffer(0, "things", THING_BYTES, wgpu::BufferUsages::VERTEX),
                buffer(1, "surfaces", 64, wgpu::BufferUsages::STORAGE),
                buffer(2, "takes", TAKE_BYTES, wgpu::BufferUsages::STORAGE),
            ]
        });
        let there = self.things.insert(there);
        for (buffer, bytes) in there.iter().zip(&all) {
            gpu.queue.write_buffer(buffer, 0, bytes);
        }
        self.bind(gpu);
    }

    /// Puts together what the shaders see, when something of that is new.
    fn bind(&mut self, gpu: &Gpu) {
        if let (Some(there), None) = (&self.things, &self.bindings) {
            let [lamps, cells] = &self.lamps;
            let rows = [&there[1], &there[2], lamps, cells];
            let shadows = self.shadows.texture.as_ref().map(shadows::whole);
            let bindings = self
                .paints
                .bind(gpu, (&self.input, 0), rows, shadows.as_ref());
            self.bindings = Some(bindings);
        }
    }

    /// Looks at the things from the lights, for the picture that comes next.
    fn draw_shadows(&mut self, gpu: &Gpu, ready: &[Ready], meshes: &Meshes, pictures: &Pictures) {
        let Some(there) = &self.things else { return };
        let [lamps, cells] = &self.lamps;
        let rows = [&there[1], &there[2], lamps, cells];
        let (plan, paints) = (&self.plan, &self.paints);
        let on_card = (meshes, pictures, paints);
        if self.shadows.draw(gpu, plan, ready, on_card, rows) {
            self.bindings = None;
            self.bind(gpu);
        }
    }
}

/// What shaders read numbers from.
fn storage(gpu: &Gpu, label: &str, size: u64) -> wgpu::Buffer {
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

impl Drop for ScenePass {
    fn drop(&mut self) {
        forget(&mut self.depth);
        forget(&mut self.marks.depth);
        for one in &mut self.marks.ghosts {
            forget(one);
        }
    }
}

/// How far away each point of a picture of this size is. It stays there for the next one.
pub(crate) fn depth<'a>(
    gpu: &Gpu,
    there: &'a mut Option<wgpu::Texture>,
    size: wgpu::Extent3d,
) -> &'a wgpu::Texture {
    kept(gpu, there, size, wgpu::TextureFormat::Depth32Float)
}

/// Something of each point of a picture of this size, which stays there too.
pub(crate) fn kept<'a>(
    gpu: &Gpu,
    there: &'a mut Option<wgpu::Texture>,
    size: wgpu::Extent3d,
    format: wgpu::TextureFormat,
) -> &'a wgpu::Texture {
    if there.as_ref().is_some_and(|is| is.size() != size) {
        forget(there);
    }
    there.get_or_insert_with(|| {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("places"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    })
}

/// A browser keeps what is only dropped until it clears away.
fn forget(texture: &mut Option<wgpu::Texture>) {
    if let Some(texture) = texture.take() {
        texture.destroy();
    }
}

pub(crate) type Axes = [[f64; 3]; 3];

/// The lens as the shader wants it, how deep something is in a flat picture, and the camera's
/// axes. `None` when it takes no picture.
fn lens(camera: &Camera, aspect: f64) -> Option<([f32; 3], [f32; 4], Axes)> {
    let axes = camera.axes()?;
    let [sx, sy] = camera.scale(aspect);
    let lens = [sx, sy, camera.near].map(|x| x as f32);
    let fine = lens.iter().all(|x| x.is_normal() && *x > 0.0);
    let Some(flat) = camera.flat else {
        return fine.then_some((lens, [0.0; 4], axes));
    };
    let range = flat.first - flat.last;
    let [x, y, z] = seen_from(&axes, flat.toward.map(|x| x / range));
    let here = (dot(flat.toward, camera.place.at) - flat.last) / range;
    let deep = [x, y, z, here as f32];
    let fine = fine && deep.iter().all(|x| x.is_finite());
    fine.then_some(([lens[0], lens[1], 0.0], deep, axes))
}

/// `v` as the camera sees it: how far to its right, up and back.
pub(crate) fn seen_from(axes: &Axes, v: [f64; 3]) -> [f32; 3] {
    axes.map(|axis| dot(v, axis) as f32)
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
    let cofactors = turn.cofactors();
    let largest = cofactors
        .iter()
        .flatten()
        .fold(0.0, |largest: f64, x| largest.max(x.abs()));
    // As flat as a photo it is seen, and as thin as a line it is not.
    if largest == 0.0 || matches!(mesh, Some(None)) {
        return Err(|skipped| &mut skipped.no_size);
    }
    if mesh.is_none() {
        return Err(|skipped| &mut skipped.no_mesh);
    }
    let [nx, ny, nz] = cofactors.map(|column| seen_from(axes, column.map(|x| x / largest)));
    Ok(Ready {
        paint: thing.paint,
        maps: thing.maps.clone(),
        mesh: thing.mesh,
        number: thing.number,
        ghost: false,
        shadow: thing.shadow,
        values: [at, x, y, z, nx, ny, nz],
        surface,
        holes: false,
        takes: [0; 2],
        hole_takes: [0; 2],
    })
}

/// The light behind everything, and nothing where that is a colour of the screen.
fn behind(moment: &Moment) -> wgpu::Color {
    let (Behind::Light(color) | Behind::Screen(color)) = moment.background;
    if matches!(moment.background, Behind::Screen(_)) || color.iter().any(|x| !x.is_finite()) {
        return wgpu::Color::TRANSPARENT;
    }
    let more = moment.brighter();
    let [r, g, b] = color.map(|x| (f64::from(x) * more).clamp(-BRIGHTEST, BRIGHTEST));
    wgpu::Color { r, g, b, a: 1.0 }
}

pub(crate) fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|x| x.to_le_bytes()).collect()
}
