use std::cell::RefCell;
use std::f64::consts::FRAC_1_PI;
use std::rc::Rc;

use kino_frame::{Behind, Camera, Light, Moment, PaintKey, Photo, PictureShape};
use kino_gpu::{Gpu, wgpu};
use kino_math::{cos, dot, sin};
use kino_shade::Paint;

use crate::around::{self, Around, Shines};
use crate::lamps::{self, lamps};
use crate::marks::Marks;
use crate::paints::{Now, Paints, Sides, Way};
use crate::pictures::Pictures;
use crate::rows::{Eye, List, Run, Stills, Table, faint, prepare};
use crate::shadows::{self, Plan};
use crate::{Meshes, WrongPaint, fog, photo, sky};

/// Enough to be far beyond white, and little enough that nothing overflows on the card.
pub(crate) const BRIGHTEST: f64 = 1e18;
/// As much as a picture of 16 bit floats can hold. Real cards make more than that endless.
const MOST: f64 = 65504.0;

pub(crate) const POINT: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 10 => Float32x2];
/// Which row of the table a thing has.
pub(crate) const THING: [wgpu::VertexAttribute; 1] = wgpu::vertex_attr_array![2 => Uint32];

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

/// How many bytes the input of the shaders has.
pub(crate) const INPUT: u64 = 8 * 16;

/// Draws the light of moments onto pictures of one format, which has to hold more than white.
/// Where nothing is but a colour of the screen, the opacity is 0. Pictures
/// of another size are better drawn with [`ScenePass::another`].
pub struct ScenePass {
    pub(crate) paints: Paints,
    pub(crate) input: wgpu::Buffer,
    /// What stands still, which all have together.
    stills: Rc<RefCell<Stills>>,
    /// What is drawn, and what the card knows of it.
    pub(crate) list: List,
    table: Table,
    sent: u64,
    report: Report,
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
    sky: sky::Drawn,
    photo: photo::Drawn,
    fog: fog::Drawn,
    /// The light of the skies, which is there once for all, and that of the last picture.
    skies: Rc<RefCell<around::Kept>>,
    around: Option<Around>,
    /// How much a white surface sends of that, and by how many degrees it is turned to the right.
    lit: ([f32; 3], f64),
}

/// What it took to draw a picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// How many bytes went to the card.
    pub uploaded: u64,
    /// How often something was drawn, however many times it stands there.
    pub draws: u64,
    /// How many triangles that were.
    pub triangles: u64,
    /// How many things may move, and were got ready for this picture alone.
    pub moving: u64,
    /// How many things stand still, and were ready.
    pub still: u64,
}

impl ScenePass {
    /// Gets ready to draw. `format` is that of the pictures.
    #[must_use]
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        Self::with(
            gpu,
            Paints::new(gpu, format),
            Marks::default(),
            shadows::Maps::default(),
            Rc::default(),
            Default::default(),
            Rc::default(),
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
            Rc::clone(&self.stills),
            (self.sky.another(), self.photo.another(), self.fog.another()),
            Rc::clone(&self.skies),
        )
    }

    fn with(
        gpu: &Gpu,
        paints: Paints,
        marks: Marks,
        maps: shadows::Maps,
        stills: Rc<RefCell<Stills>>,
        (sky, photo, fog): (sky::Drawn, photo::Drawn, fog::Drawn),
        skies: Rc<RefCell<around::Kept>>,
    ) -> Self {
        let input = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("scene"),
            size: INPUT,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            paints,
            input,
            stills,
            list: List::default(),
            table: Table::default(),
            sent: 0,
            report: Report::default(),
            lamps: [64, 4].map(|size| storage(gpu, "lamps", size)),
            plan: Plan::default(),
            shadows: shadows::OnCard::new(maps),
            in_cells: true,
            bindings: None,
            depth: None,
            marks,
            sky,
            photo,
            fog,
            skies,
            around: None,
            lit: ([0.0; 3], 0.0),
        }
    }

    /// How many bytes the shadows have on the card, which are there once for all that were made
    /// from one, and how many everything has that only this one draws with.
    #[must_use]
    pub fn bytes(&self) -> [u64; 2] {
        let depth = self.depth.as_ref();
        let depth = depth.map_or(0, |is| u64::from(is.width()) * u64::from(is.height()) * 4);
        let lamps = self.lamps.iter().map(wgpu::Buffer::size).sum::<u64>();
        [
            self.shadows.maps.bytes(),
            depth + lamps + self.table.bytes(),
        ]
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
        let before = meshes.drawn();
        self.sent = 0;
        self.ready(gpu, size, moment, (meshes, pictures), Some(&mut skipped));
        self.paints.look();
        self.draw_shadows(gpu, meshes, pictures);
        let marked = self.marks.runs(&self.list);
        let is_marked = !marked.is_empty() || !self.list.faint().is_empty();
        let is_marked = self.marks.put_strokes(gpu, &moment.camera) || is_marked;
        let depth = depth(gpu, &mut self.depth, size).create_view(&Default::default());
        let sky = self.sky(gpu, view, moment, pictures);
        let fog = self.fog(gpu, view, moment, &depth);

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
                    store: match is_marked || fog.is_some() {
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
            let under_sky = self.around.is_some();
            let like = |run: &Run| self.list.get(run.like);
            let aspect = f64::from(size.width) / f64::from(size.height);
            let near = self.list.near(&Eye::of(&moment.camera, aspect), meshes);
            let paint = |a: &Run, b: &Run| like(a).paint == like(b).paint;
            for painted in self.list.runs.chunk_by(paint) {
                let mut said = false;
                let same = |a: &Run, b: &Run| {
                    let (a, b) = (like(a), like(b));
                    a.holes == b.holes && a.pictures() == b.pictures()
                };
                for pictured in painted.chunk_by(same) {
                    let one = like(&pictured[0]);
                    let list = one.pictures();
                    let group = pictures.group(gpu, self.paints.blank(), list);
                    pass.set_bind_group(1, &group, &[]);
                    let mut last = None;
                    for run in pictured {
                        let way = Way {
                            shaded,
                            under_sky,
                            sides: self.list.sides(run, &near, meshes, &self.paints),
                            pictured: !list.is_empty(),
                            holes: one.holes,
                        };
                        if last != Some(way) {
                            last = Some(way);
                            let pipeline = match self.paints.now(gpu, one.paint, way) {
                                Now::Ready(pipeline) => pipeline,
                                Now::Waiting(plain) => {
                                    skipped.waiting += u32::from(!said);
                                    said = true;
                                    plain
                                }
                                Now::Wrong(checks, why) => {
                                    if !said {
                                        skipped.wrong.push(why);
                                    }
                                    said = true;
                                    checks
                                }
                            };
                            pass.set_pipeline(&pipeline);
                        }
                        let alone = way.sides != Sides::Both;
                        meshes.draw(&mut pass, like(run).mesh, run.all.clone(), alone);
                    }
                }
            }
        }
        if let Some((pipeline, group)) = sky {
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        drop(pass);
        if let Some((pipeline, group)) = fog {
            let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("fog"),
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
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        let part = self.marks.part(&self.list, meshes, &moment.camera, size);
        let on_card = (meshes, pictures);
        self.draw_marked(gpu, &mut work, size, (&marked, part), on_card);
        self.draw_ghosts(gpu, &mut work, size, on_card);
        gpu.queue.submit([work.finish()]);
        let [draws, triangles] = meshes.drawn();
        let [moving, still] = self.list.counts().map(|count| count as u64);
        self.report = Report {
            uploaded: self.sent,
            draws: draws - before[0],
            triangles: triangles - before[1],
            moving,
            still,
        };
        skipped
    }

    /// What to multiply the light of the sky with, when there is one. Then it is on the card.
    /// And by how many degrees it is turned to the right.
    fn light_around(
        &mut self,
        gpu: &Gpu,
        moment: &Moment,
        pictures: Option<&Pictures>,
    ) -> Option<([f32; 3], f64)> {
        let mut skies = self.skies.borrow_mut();
        let photo = |light: &Light| match light {
            Light::Photo(photo) => Some(*photo),
            _ => None,
        };
        let photo = moment.lights.iter().find_map(photo);
        let new = match (photo, &moment.background, pictures) {
            (Some(photo), _, Some(pictures)) => {
                pictures.alone(photo.picture).map(|(level, view)| {
                    let from = Shines::Photo(photo.picture, level, &view);
                    (skies.of(gpu, &from), photo.lux, photo.turn)
                })
            }
            (None, Behind::Sky(sky, much), Some(_)) => {
                Some((skies.of(gpu, &Shines::Sky(sky)), *much, 0.0))
            }
            _ => None,
        };
        drop(skies);
        let place = |is: &Around| is.place;
        if self.around.as_ref().map(place) != new.as_ref().map(|(is, ..)| place(is)) {
            self.bindings = None;
        }
        let more = new.as_ref().map(|(is, much, turn)| {
            let more = f64::from(*much) * f64::from(is.scale) / moment.camera.white();
            ([more.min(BRIGHTEST) as f32; 3], *turn)
        });
        self.around = new.map(|(is, ..)| is);
        more
    }

    /// What draws the sky behind this moment, when there is one that can be seen.
    fn sky(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        moment: &Moment,
        pictures: &Pictures,
    ) -> Option<(wgpu::RenderPipeline, wgpu::BindGroup)> {
        let texture = view.texture();
        let aspect = f64::from(texture.width()) / f64::from(texture.height());
        let ([wide, high, _], _, axes) = lens(&moment.camera, aspect)?;
        if let Behind::Photo(photo) = &moment.background {
            let (_, picture) = pictures.alone(photo.picture)?;
            let more = f64::from(photo.lux * PictureShape::SKY) / moment.camera.white();
            let more = more.min(BRIGHTEST) as f32;
            let how = (&photo::within(photo, &axes), [wide, high], more);
            return Some(self.photo.ready(gpu, texture.format(), &picture, how));
        }
        let Behind::Sky(is, much) = &moment.background else {
            return None;
        };
        let point = 2.0 / (high * texture.height() as f32);
        let more = (f64::from(*much) / moment.camera.white()) as f32;
        let how = (&axes, [wide, high], Some(point), more);
        Some(self.sky.ready(gpu, texture.format(), is, how))
    }

    /// What draws the fog of this moment, when there is one. `depth` is how far away everything is.
    fn fog(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        moment: &Moment,
        depth: &wgpu::TextureView,
    ) -> Option<(wgpu::RenderPipeline, wgpu::BindGroup)> {
        let is = fog::fog_of(moment)?;
        let texture = view.texture();
        let aspect = f64::from(texture.width()) / f64::from(texture.height());
        let (lens, _, axes) = lens(&moment.camera, aspect)?;
        let (much, turn) = self.lit;
        let lit = fog::Lit {
            sky: self.around.as_ref(),
            much,
            turn,
        };
        let (format, seen) = (texture.format(), (&axes, lens));
        Some(
            self.fog
                .ready(gpu, format, (moment, is), seen, (depth, lit)),
        )
    }

    /// What it took to draw the last picture.
    #[must_use]
    pub fn report(&self) -> Report {
        self.report
    }

    /// Whether there is something to draw. Then the things and what they are like are there for it.
    pub(crate) fn begins(&self, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let (Some(order), Some(bindings)) = (self.table.order(), &self.bindings) else {
            return false;
        };
        pass.set_bind_group(0, bindings, &[]);
        pass.set_vertex_buffer(1, order.slice(..));
        true
    }

    /// Gets on the card what of `moment` can be drawn in a picture of this size, and all that has to
    /// be known for it.
    pub(crate) fn ready(
        &mut self,
        gpu: &Gpu,
        size: wgpu::Extent3d,
        moment: &Moment,
        (meshes, pictures): (&Meshes, &Pictures),
        skipped: Option<&mut Skipped>,
    ) {
        let is_picture = skipped.is_some();
        let mut unsaid = Skipped::default();
        let skipped = skipped.unwrap_or(&mut unsaid);
        let aspect = f64::from(size.width) / f64::from(size.height);
        if let Some((lens, deep, axes)) = lens(&moment.camera, aspect) {
            let on_card = (meshes, pictures, &self.paints);
            let still = self.stills.borrow_mut().of(&moment.still, on_card);
            *skipped = still.skipped.clone();
            let mut moving = Vec::with_capacity(moment.things.len());
            for thing in &moment.things {
                match prepare(thing, meshes, &self.paints) {
                    Ok(one) => moving.push(one),
                    Err(count) => *count(skipped) += 1,
                }
            }
            let ghosts = self.marks.ghosts().iter().filter(|_| is_picture);
            let ghosts = ghosts.map(|ghost| {
                let color = u32::from_le_bytes(ghost.color);
                faint(&ghost.things, color, meshes, &self.paints)
            });
            let from = moment.camera.place.at;
            self.list
                .fill(still, moving, ghosts.collect(), from, on_card);
            let ready = &self.list;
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
                shadows::plan(&moment.lights, &seen, ready, meshes, &self.paints)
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
            let around = self.light_around(gpu, moment, is_picture.then_some(pictures));
            self.lit = around.unwrap_or((lit.around, 0.0));
            let ([r, g, b], turn) = self.lit;
            let turn = turn.to_radians();
            let turn = [cos(turn) as f32, sin(turn) as f32, 0.0, 0.0];
            let around = [r, g, b, lit.words as f32];
            let lens = [lens[0], lens[1], lens[2], white as f32];
            let [right, up, back] = axes.map(|[x, y, z]| [x as f32, y as f32, z as f32, 0.0]);
            let input = [lens, deep, around, lit.cells, right, up, back, turn];
            let bits = lit.bits.iter().flat_map(|x| x.to_le_bytes()).collect();
            let rows = bytes(lit.rows.as_flattened());
            self.write_lamps(gpu, [rows, bits]);
            gpu.queue
                .write_buffer(&self.input, 0, &bytes(input.as_flattened()));
            self.sent += INPUT;
            let (is_new, sent) = self.table.put(gpu, &self.list, from);
            self.sent += sent;
            if is_new {
                self.bindings = None;
            }
            self.bind(gpu);
        } else {
            self.plan = Plan::default();
            self.list = List::default();
            skipped.camera = true;
        }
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
            self.sent += size;
        }
    }

    /// Puts together what the shaders see, when something of that is new.
    fn bind(&mut self, gpu: &Gpu) {
        if let (Some([things, takes, zones]), None) = (self.table.looked_up(), &self.bindings) {
            let [lamps, cells] = &self.lamps;
            let rows = [things, takes, lamps, cells, zones];
            let shadows = self.shadows.texture.as_ref().map(shadows::whole);
            let around = self.around.as_ref();
            let bindings = self
                .paints
                .bind(gpu, (&self.input, 0), rows, shadows.as_ref(), around);
            self.bindings = Some(bindings);
        }
    }

    /// Looks at the things from the lights, for the picture that comes next.
    fn draw_shadows(&mut self, gpu: &Gpu, meshes: &Meshes, pictures: &Pictures) {
        let Some([things, takes, zones]) = self.table.looked_up() else {
            return;
        };
        let [lamps, cells] = &self.lamps;
        let rows = [things, takes, lamps, cells, zones];
        let (plan, paints) = (&self.plan, &self.paints);
        let on_card = (meshes, pictures, paints);
        let (is_new, sent) = self.shadows.draw(gpu, plan, &self.list, on_card, rows);
        self.sent += sent;
        if is_new {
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

/// The light behind everything, and nothing where that is a colour of the screen.
fn behind(moment: &Moment) -> wgpu::Color {
    let color = match moment.background {
        Behind::Light(color) if color.iter().all(|x| x.is_finite()) => color,
        // It is drawn over this.
        Behind::Sky(..) => return wgpu::Color::BLACK,
        // This stands for it until it is there.
        Behind::Photo(Photo { lux, .. }) => {
            let light = f64::from(lux) * FRAC_1_PI / moment.camera.white();
            let [r, g, b] = [light.clamp(0.0, MOST); 3];
            return wgpu::Color { r, g, b, a: 1.0 };
        }
        // A fog with a color of its own is all that can be there.
        _ => {
            let [r, g, b] = fog::color_of(moment).unwrap_or([0.0; 3]);
            return wgpu::Color { r, g, b, a: 0.0 };
        }
    };
    let more = moment.brighter();
    let [r, g, b] = color.map(|x| (f64::from(x) * more).clamp(-MOST, MOST));
    wgpu::Color { r, g, b, a: 1.0 }
}

pub(crate) fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|x| x.to_le_bytes()).collect()
}
