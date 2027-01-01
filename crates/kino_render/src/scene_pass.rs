use std::cell::RefCell;
use std::f64::consts::{FRAC_1_PI, LN_2};
use std::rc::Rc;

use kino_frame::{Behind, Camera, Fog, Light, Moment, PaintKey, Part, Photo, PictureShape};
use kino_gpu::{Gpu, wgpu};
use kino_math::color::Space;
use kino_math::{cos, dot, sin};
use kino_shade::Paint;

use crate::around::{self, Around, Shines};
use crate::lamps::{self, Lamps, lamps};
use crate::marks::{Marks, runs};
use crate::paints::{Now, Paints, Sides, Way};
use crate::part::only;
use crate::pictures::Pictures;
use crate::rows::{Eye, List, Run, Stills, Table, View, faint, prepare};
use crate::shadows::{self, Plan};
use crate::{Meshes, WrongPaint, blur, fog, hidden, open, photo, sky, streaks};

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
pub(crate) const INPUT: u64 = 13 * 16;

/// How much is done for a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quality {
    /// How many samples each of its points has at the edges of things: 1 or 4.
    pub samples: u32,
    /// Along how many ways every point looks for what stands near it and takes light away. With 0
    /// nobody looks.
    pub ways: u32,
    /// How far they look for it at most, as a part of the height of the picture. The few steps on
    /// a longer way would miss what is small.
    pub within: f64,
    /// How many points a sun has for its shadows for each that the picture has, at least.
    pub shadows: f64,
    /// How wide the edge of a shadow of a sun is at most, in points of what the sun sees. As much
    /// has to be around that.
    pub soft: f64,
    /// How many points a lamp has at most for its shadows, across and down. One that shines all
    /// around has half as many for each of six ways.
    pub lamps: f64,
    /// Where all lamps together make a white surface only so bright, they stop, if they have no
    /// end of their own.
    pub faint: f64,
    /// At how many places every point looks for what is blurred over it. With 0 all is sharp.
    pub blur: u32,
    /// Half of the largest circle that a point is blurred to, as a part of the height of the
    /// picture.
    pub widest: f64,
    /// At how many places every point looks for what moves over it. With 0 nothing is spread.
    pub streaks: u32,
    /// How far something is spread at most, as a part of the height of the picture.
    pub longest: f64,
}

impl Quality {
    /// Nothing that a picture could do without.
    pub const PLAIN: Self = Self {
        samples: 1,
        ways: 0,
        within: 0.5,
        shadows: 1.0,
        soft: 32.0,
        lamps: 2048.0,
        faint: 0.0005,
        blur: 32,
        widest: 0.04,
        streaks: 24,
        longest: 0.1,
    };
}

impl Default for Quality {
    fn default() -> Self {
        Self::PLAIN
    }
}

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
    /// In how many slices of the last picture what stands still was drawn.
    remade: u64,
    report: Report,
    /// The lights, and which of them are in which part of the picture.
    lamps: [wgpu::Buffer; 2],
    /// Which parts of the picture are looked at from which sun, and what is seen there.
    pub(crate) plan: Plan,
    shadows: shadows::OnCard,
    /// Whether every point only looks at the lights that reach it.
    pub(crate) in_cells: bool,
    /// Whether what is not in the picture is left out.
    pub(crate) leaves_out: bool,
    /// From how many triangles on what is hidden is left out as well.
    pub(crate) hides_from: u64,
    pub(crate) hidden: hidden::OnCard,
    /// How often the last picture left out what is hidden.
    hides: u64,
    /// What the shaders see of that.
    bindings: Option<wgpu::BindGroup>,
    /// How far away everything in the last picture is, for what is drawn over it.
    pub(crate) depth: Option<wgpu::Texture>,
    pub(crate) quality: Quality,
    /// Which one of several pictures of the same moment comes next.
    n: u32,
    /// The part of a larger picture that is drawn, and where that begins.
    part: Option<Part>,
    /// Whether nothing is seen behind everything.
    is_open: bool,
    /// The light and the depth of every sample.
    many: [Option<wgpu::Texture>; 2],
    /// How far away everything is, where the other one has to stay as it was.
    before: Option<wgpu::Texture>,
    open: open::Drawn,
    pub(crate) marks: Marks,
    sky: sky::Drawn,
    photo: photo::Drawn,
    fog: fog::Drawn,
    blur: blur::Drawn,
    streaks: streaks::Drawn,
    /// By how much the last picture was moved.
    moved: [f32; 2],
    /// What drew the fog of the last picture.
    over: Option<fog::Ready>,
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
    /// How many of both are not in the picture, and were not drawn.
    pub unseen: u64,
    /// How many of the pictures that lights see had to be drawn anew with what stands still.
    pub shadows: u64,
    /// How many of those in the picture are hidden behind others. The card tells it a little
    /// later. Until then it is that of an earlier picture, and so many triangles are too many.
    pub hidden: u64,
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
            Default::default(),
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
            (
                self.sky.another(),
                self.photo.another(),
                self.fog.another(),
                (self.blur.another(), self.streaks.another()),
            ),
            (
                Rc::clone(&self.skies),
                self.open.another(),
                self.hidden.another(),
            ),
        )
    }

    /// Draws like this from the next picture on.
    pub fn set_quality(&mut self, quality: Quality) {
        if self.quality != quality {
            self.quality = quality;
            self.paints.usually(quality.samples);
            self.forget();
        }
    }

    /// Which one of several pictures of the same moment comes next. Each lies a little beside the
    /// others and has other samples, so that their mean is better than any of them. The first is
    /// number 0 and lies where it should. What is marked is only looked for in that one.
    pub fn set_nth(&mut self, n: u32) {
        self.n = n;
    }

    /// Draws only this part of each picture from the next one on, or all of it. Away from its edges
    /// it is the same as in the whole one, see [`ScenePass::around`], if it begins at a multiple of
    /// [`ScenePass::STEP`].
    pub fn set_part(&mut self, part: Option<Part>) {
        self.part = part;
    }

    /// Where nothing stands the opacity is 0 from now on, whatever is behind everything. That shines
    /// all the same.
    pub fn set_open(&mut self, is_open: bool) {
        self.is_open = is_open;
    }

    /// What is as large as a picture and not needed for every one.
    fn forget(&mut self) {
        let [light, depth] = &mut self.many;
        for one in [light, depth, &mut self.before] {
            forget(one);
        }
        self.open.forget();
        self.blur.forget();
        self.streaks.forget();
        self.bindings = None;
    }

    fn with(
        gpu: &Gpu,
        paints: Paints,
        marks: Marks,
        maps: shadows::Maps,
        stills: Rc<RefCell<Stills>>,
        (sky, photo, fog, (blur, streaks)): (
            sky::Drawn,
            photo::Drawn,
            fog::Drawn,
            (blur::Drawn, streaks::Drawn),
        ),
        (skies, open, hidden): (Rc<RefCell<around::Kept>>, open::Drawn, hidden::OnCard),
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
            remade: 0,
            report: Report::default(),
            lamps: [64, 4].map(|size| storage(gpu, "lamps", size)),
            plan: Plan::default(),
            shadows: shadows::OnCard::new(maps),
            in_cells: true,
            leaves_out: true,
            hides_from: hidden::MANY,
            hidden,
            hides: 0,
            bindings: None,
            depth: None,
            quality: Quality::default(),
            n: 0,
            part: None,
            is_open: false,
            many: [None, None],
            before: None,
            open,
            marks,
            sky,
            photo,
            fog,
            blur,
            streaks,
            moved: [0.0; 2],
            over: None,
            skies,
            around: None,
            lit: ([0.0; 3], 0.0),
        }
    }

    /// How many bytes the shadows have on the card, which are there once for all that were made
    /// from one, and how many everything has that only this one draws with.
    #[must_use]
    pub fn bytes(&self) -> [u64; 2] {
        let of = |one: &Option<wgpu::Texture>, each: u64| {
            let one = one.as_ref();
            one.map_or(0, |is| {
                let samples = u64::from(is.sample_count());
                u64::from(is.width()) * u64::from(is.height()) * samples * each
            })
        };
        let [light, far] = &self.many;
        let depth = of(&self.depth, 4) + of(&self.before, 4) + of(far, 4) + of(light, 8);
        let lamps = self.lamps.iter().map(wgpu::Buffer::size).sum::<u64>();
        [
            self.shadows.maps.bytes(),
            depth
                + self.open.bytes()
                + self.blur.bytes()
                + self.streaks.bytes()
                + lamps
                + self.table.bytes()
                + self.hidden.bytes(),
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
        let part = self.part.unwrap_or(Part {
            whole: [size.width, size.height],
            at: [0; 2],
            size: [size.width, size.height],
        });
        let own = self.part.map(|part| only(moment, &part));
        // What is drawn of it is all that there is from here on, but for the shadows.
        let (all_of_it, moment) = (moment.camera, own.as_ref().unwrap_or(moment));
        let mut skipped = Skipped::default();
        let before = meshes.drawn();
        (self.sent, self.remade) = (0, 0);
        let aspect = f64::from(size.width) / f64::from(size.height);
        let seen = lens(&moment.camera, aspect);
        let lens = seen.filter(|_| moment.camera.flat.is_none());
        let is_dark = moment.corners.reach > 0.0 && moment.corners.amount > 0.0;
        let looks = lens.filter(|_| is_dark && self.quality.ways > 0);
        if self.open.is_new(gpu, looks.map(|_| size)) {
            self.bindings = None;
        }
        let whole = (&all_of_it, part);
        self.ready(gpu, whole, moment, (meshes, pictures), Some(&mut skipped));
        self.paints.look();
        self.draw_shadows(gpu, meshes, pictures);
        let marked = self.marks.runs(&self.list);
        let is_marked = !marked.is_empty() || !self.list.faint().is_empty();
        let is_marked = self.marks.put_strokes(gpu, &moment.camera) || is_marked;
        let samples = self.quality.samples;
        let sky = self.sky(gpu, view, moment, pictures);

        let near = self.list.near(&Eye::of(&moment.camera, aspect), meshes);
        let sides = |run: &Run| self.list.sides(run, &near, meshes, &self.paints);
        let sides: Vec<Sides> = self.list.runs.iter().map(sides).collect();

        let mut work = gpu.device.create_command_encoder(&Default::default());
        let is_first = self.n == 0;
        // Of several samples nobody can take one for all, so where things are is drawn alone.
        let alone = (looks.is_some() || samples > 1 && is_marked && is_first).then(|| {
            let there = match samples > 1 && is_first {
                true => &mut self.depth,
                false => &mut self.before,
            };
            depth(gpu, there, size).create_view(&Default::default())
        });
        let own = match samples {
            1 => &mut self.depth,
            _ => &mut self.many[1],
        };
        let depth = kept(gpu, own, (size, samples), DEPTH).create_view(&Default::default());
        let finds = self.leaves_out;
        let plan = seen.filter(|_| finds).and_then(|lens| {
            let fronts: Vec<bool> = sides.iter().map(|sides| *sides != Sides::Both).collect();
            let least = self.hides_from;
            hidden::Plan::of(
                (&self.list, least),
                meshes,
                &moment.camera,
                &lens,
                size,
                (&fronts, alone.is_some()),
            )
        });
        let hides = plan.is_some();
        if let Some(plan) = &plan {
            let (rows, sent) = self.hidden.put(gpu, plan, size);
            self.sent += sent;
            let mut depths = vec![(samples, depth.clone())];
            // Between the samples of a point there can be a gap where its middle is.
            depths.extend(
                alone
                    .iter()
                    .filter(|_| samples > 1)
                    .map(|is| (1, is.clone())),
            );
            for (_, depth) in &depths {
                self.draw_first(gpu, &mut work, depth, (plan, &rows), (meshes, pictures));
            }
            self.hidden.find(gpu, &mut work, plan, &depths, size);
        }
        if let Some(there) = &alone {
            let all = match hides {
                true => {
                    let all = self.list.runs.iter().map(|run| {
                        let one = self.list.get(run.like);
                        (one.looks(), one.mesh, run.all.clone())
                    });
                    all.collect()
                }
                false => runs(self.list.iter().zip(0..), &|_| true),
            };
            self.draw_places(
                gpu,
                &mut work,
                (None, there),
                (&all, hides),
                (meshes, pictures),
            );
            if let Some((lens, ..)) = looks {
                let how = (self.quality.ways, self.quality.within, self.n);
                let lens = (lens, moment.camera.shift, part.whole[1]);
                (self.open).draw(gpu, &mut work, there, lens, moment.corners, how);
            }
        }
        let fog = self.fog(gpu, view, moment, &depth);
        let how = (self.quality.blur, self.quality.widest, self.n);
        let blurred = blur::How::of(&moment.camera, &part, how);
        let how = (self.quality.streaks, self.quality.longest);
        let spread = streaks::How::of(moment, &part, how, (self.moved, self.n));
        let still = match spread {
            Some(_) => Some(self.streaks.still(gpu, view.texture())),
            None => {
                self.streaks.forget();
                None
            }
        };
        // What is drawn first when what moves is spread later.
        let done = still.as_ref().unwrap_or(view);
        let sharp = match blurred {
            Some(_) => Some(self.blur.sharp(gpu, view.texture())),
            None => {
                self.blur.forget();
                None
            }
        };
        // What is drawn first when it is blurred later.
        let to = sharp.as_ref().unwrap_or(done);
        let many = (samples > 1).then(|| {
            let (light, format) = (&mut self.many[0], to.texture().format());
            kept(gpu, light, (size, samples), format).create_view(&Default::default())
        });
        // Where each point has several, they become one with the last that is drawn.
        let (drawn, whole) = match &many {
            Some(many) => (many, Some(to)),
            None => (to, None),
        };
        let (time, count) = (gpu.timed("things"), meshes.drawn()[0]);
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            timestamp_writes: time.writes(),
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: drawn,
                depth_slice: None,
                resolve_target: whole.filter(|_| fog.is_none()),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(match self.is_open {
                        true => wgpu::Color::TRANSPARENT,
                        false => behind(moment),
                    }),
                    store: match whole.is_none() || fog.is_some() {
                        true => wgpu::StoreOp::Store,
                        false => wgpu::StoreOp::Discard,
                    },
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0.0),
                    store: match is_marked && samples == 1
                        || fog.is_some()
                        || blurred.is_some()
                        || spread.is_some()
                    {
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
            let foggy = dims(moment).is_some();
            let like = |run: &Run| self.list.get(run.like);
            let paint = |a: &Run, b: &Run| like(a).paint == like(b).paint;
            let mut at = 0;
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
                            foggy,
                            sides: sides[at],
                            pictured: !list.is_empty(),
                            holes: one.holes,
                            samples,
                            by: moment.finish.ways.light,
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
                        let (mesh, rows) = (like(run).mesh, run.all.clone());
                        match hides {
                            true => meshes.draw_seen(&mut pass, mesh, (at, rows), &self.hidden),
                            false => meshes.draw(&mut pass, mesh, rows, way.sides != Sides::Both),
                        }
                        at += 1;
                    }
                }
            }
        }
        if let Some((pipeline, group)) = sky {
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
            gpu.drew(1);
        }
        drop(pass);
        gpu.drew(meshes.drawn()[0] - count);
        if let Some(fog) = &fog {
            let time = gpu.timed("fog");
            gpu.drew(1);
            let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
                timestamp_writes: time.writes(),
                label: Some("fog"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: drawn,
                    depth_slice: None,
                    resolve_target: whole,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: match whole.is_none() {
                            true => wgpu::StoreOp::Store,
                            false => wgpu::StoreOp::Discard,
                        },
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&fog.over);
            pass.set_bind_group(0, &fog.group, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some(how) = blurred {
            (self.blur).draw(gpu, &mut work, (&depth, samples), how, done);
        }
        if let Some(how) = &spread {
            let (depth, things) = ((&depth, samples), (&self.list, meshes));
            self.sent += (self.streaks).draw(gpu, &mut work, depth, how, things, view);
        }
        self.over = fog;
        if is_first {
            let part = self.marks.part(&self.list, meshes, &moment.camera, size);
            let on_card = (meshes, pictures);
            self.draw_marked(gpu, &mut work, size, (&marked, part), on_card);
            self.draw_ghosts(gpu, &mut work, size, on_card);
        }
        gpu.queue.submit([work.finish()]);
        let [draws, triangles] = meshes.drawn();
        let [moving, still, unseen] = self.list.counts().map(|count| count as u64);
        self.report = Report {
            uploaded: self.sent,
            draws: draws - before[0],
            triangles: triangles - before[1],
            moving,
            still,
            unseen,
            shadows: self.remade,
            hidden: 0,
        };
        self.hides = match (hides, alone.is_some()) {
            (false, _) => 0,
            (true, false) => 1,
            (true, true) => 2,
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
        if self.is_open {
            return None;
        }
        let texture = view.texture();
        let aspect = f64::from(texture.width()) / f64::from(texture.height());
        let ([wide, high, _], _, axes) = lens(&moment.camera, aspect)?;
        let axes = moment.camera.along(axes);
        let format = (texture.format(), self.quality.samples);
        if let Behind::Photo(photo) = &moment.background {
            let (_, picture) = pictures.alone(photo.picture)?;
            let more = f64::from(photo.lux * PictureShape::SKY) / moment.camera.white();
            let more = more.min(BRIGHTEST) as f32;
            let how = (&photo::within(photo, &axes), [wide, high], more);
            return Some(self.photo.ready(gpu, format, &picture, how));
        }
        let Behind::Sky(is, much) = &moment.background else {
            return None;
        };
        let point = 2.0 / (high * texture.height() as f32);
        let more = (f64::from(*much) / moment.camera.white()) as f32;
        let how = (&axes, [wide, high], Some(point), more);
        Some(self.sky.ready(gpu, format, is, how))
    }

    /// What draws the fog of this moment, when there is one. `depth` is how far away everything is.
    fn fog(
        &mut self,
        gpu: &Gpu,
        view: &wgpu::TextureView,
        moment: &Moment,
        depth: &wgpu::TextureView,
    ) -> Option<fog::Ready> {
        let is = moment.seen_fog()?;
        let texture = view.texture();
        let aspect = f64::from(texture.width()) / f64::from(texture.height());
        let (lens, _, axes) = lens(&moment.camera, aspect)?;
        let axes = moment.camera.along(axes);
        let (much, turn) = self.lit;
        let lit = fog::Lit {
            sky: self.around.as_ref(),
            much,
            turn,
        };
        let format = (texture.format(), self.quality.samples);
        let seen = (&axes, lens);
        Some(
            self.fog
                .ready(gpu, format, (moment, is), seen, (depth, lit)),
        )
    }

    /// Draws how much is left of what is behind everything in the last picture, where nothing else
    /// is: 1 where all of it is seen, and 0 where the fog hides it or something stands there. That
    /// is a picture of one 16 bit float.
    pub fn draw_left(&self, gpu: &Gpu, view: &wgpu::TextureView) {
        let mut work = gpu.device.create_command_encoder(&Default::default());
        let time = gpu.timed("fog");
        let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
            timestamp_writes: time.writes(),
            label: Some("left"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if let Some(fog) = &self.over {
            gpu.drew(1);
            pass.set_pipeline(&fog.left);
            pass.set_bind_group(0, &fog.group, &[]);
            pass.draw(0..3, 0..1);
        }
        drop(pass);
        gpu.queue.submit([work.finish()]);
    }

    /// What it took to draw the last picture.
    #[must_use]
    pub fn report(&self) -> Report {
        let [hidden, triangles] = match self.hides {
            0 => [0; 2],
            _ => self.hidden.said(),
        };
        Report {
            hidden: hidden / self.hides.max(1),
            triangles: self.report.triangles.saturating_sub(triangles),
            ..self.report
        }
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
        (whole, part): (&Camera, Part),
        moment: &Moment,
        (meshes, pictures): (&Meshes, &Pictures),
        skipped: Option<&mut Skipped>,
    ) {
        let [width, height] = part.size;
        let is_picture = skipped.is_some();
        let mut unsaid = Skipped::default();
        let skipped = skipped.unwrap_or(&mut unsaid);
        let aspect = f64::from(width) / f64::from(height);
        if let Some((lens, deep, axes)) = lens(&moment.camera, aspect) {
            let on_card = (meshes, pictures, &self.paints);
            let still = self.stills.borrow_mut().of(&moment.still, on_card);
            *skipped = still.skipped.clone();
            let mut moving = Vec::with_capacity(moment.things.len());
            let opened = moment.opened.as_ref().map(|opened| &opened.places);
            for (n, thing) in moment.things.iter().enumerate() {
                let way = opened.and_then(|ways| *ways.get(n)?);
                match prepare(thing, meshes, &self.paints) {
                    Ok(mut one) => {
                        one.way = way;
                        moving.push(one);
                    }
                    Err(count) => *count(skipped) += 1,
                }
            }
            let ghosts = self.marks.ghosts().iter().filter(|_| is_picture);
            let ghosts = ghosts.map(|ghost| {
                let color = u32::from_le_bytes(ghost.color);
                faint(&ghost.things, color, meshes, &self.paints)
            });
            let from = moment.camera.place.at;
            let view = match self.leaves_out {
                true => View::of(&moment.camera, lens, &axes, part.size),
                false => View::default(),
            };
            let ghosts = ghosts.collect();
            self.list
                .fill(still, moving, ghosts, (from, &view), on_card);
            let ready = &self.list;
            // In a plan they would only be in the way.
            self.plan = if is_picture && moment.camera.flat.is_none() {
                // They are the same in every part of a picture.
                let [wide, high] = part.whole.map(f64::from);
                let seen = shadows::Seen {
                    axes: &axes,
                    camera: whole,
                    lens: self::lens(whole, wide / high).map_or(lens, |(lens, ..)| lens),
                    size: part.whole,
                    is_whole: part.size == part.whole,
                    white: moment.camera.white(),
                    quality: self.quality,
                };
                shadows::plan(&moment.lights, &seen, ready)
            } else {
                Plan::default()
            };
            skipped.lights += self.plan.left_out;
            let white = moment.camera.white();
            let seen = lamps::Seen {
                axes: &axes,
                from: moment.camera.place.at,
                lens: (self.in_cells && moment.camera.flat.is_none()).then_some(lens),
                shift: moment.camera.shift,
                size: part.size,
                white,
                faint: self.quality.faint,
                shadows: &self.plan,
            };
            let (mut lit, left_out) = lamps(&moment.lights, &seen);
            let fog = in_fog(moment, &mut lit);
            skipped.lights += left_out;
            let around = self.light_around(gpu, moment, is_picture.then_some(pictures));
            self.lit = around.unwrap_or((lit.around, 0.0));
            let ([r, g, b], turn) = self.lit;
            let turn = turn.to_radians();
            let point = part.size.map(|side| 2.0 / side as f32);
            let turn = [cos(turn) as f32, sin(turn) as f32, point[0], point[1]];
            let around = [r, g, b, lit.words as f32];
            let lens = [lens[0], lens[1], lens[2], white as f32];
            let [right, up, back] = axes.map(|[x, y, z]| [x as f32, y as f32, z as f32, 0.0]);
            // As wide as the samples of a point are apart, so that all together fill it evenly.
            let wide = if self.quality.samples > 1 { 0.25 } else { 1.0 };
            let moved = [(2, width), (3, height)].map(|(base, side)| {
                let part = halton(self.n, base) - 0.5;
                let part = if self.n == 0 { 0.0 } else { part };
                (part * wide * 2.0 / f64::from(side)) as f32
            });
            let turned = f64::from(self.n) * 0.618_033_988_749_894_8 % 1.0;
            let turned = (turned * std::f64::consts::TAU) as f32;
            self.moved = moved;
            let beside = [0, 1].map(|i| match moment.camera.flat.is_some() {
                true => moved[i],
                false => moved[i] - lens[i] * moment.camera.shift[i] as f32,
            });
            let moved = [beside[0], beside[1], turned, 0.0];
            let [thick, color, suns, mut ahead] = fog;
            [ahead[1], ahead[2]] = part.at.map(|x| x as f32);
            let input = [
                lens, deep, around, lit.cells, right, up, back, turn, moved, thick, color, suns,
                ahead,
            ];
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
            let rows = (
                [things, takes, lamps, cells],
                zones.as_entire_buffer_binding(),
            );
            let shadows = self.shadows.texture.as_ref().map(shadows::whole);
            let open = self.open.open.as_ref();
            let open = open.map(|open| open.create_view(&Default::default()));
            let around = (self.around.as_ref(), open.as_ref());
            let bindings = self
                .paints
                .bind(gpu, (&self.input, 0), rows, shadows.as_ref(), around);
            self.bindings = Some(bindings);
        }
    }

    /// Looks at the things from the lights, for the picture that comes next.
    fn draw_shadows(&mut self, gpu: &Gpu, meshes: &Meshes, pictures: &Pictures) {
        let Some([things, takes, _]) = self.table.looked_up() else {
            return;
        };
        let [lamps, cells] = &self.lamps;
        let rows = [things, takes, lamps, cells];
        let (plan, paints) = (&self.plan, &self.paints);
        let on_card = (meshes, pictures, paints);
        let (is_new, sent, remade) = self.shadows.draw(gpu, plan, &self.list, on_card, rows);
        self.sent += sent;
        self.remade = remade;
        if is_new {
            self.bindings = None;
            self.bind(gpu);
        }
    }
}

/// The fog of this moment, when light gets lost in it, and which part of that on each metre.
fn dims(moment: &Moment) -> Option<(&Fog, f64)> {
    let fog = moment.seen_fog()?;
    let much = (fog.density * fog.dims).min(1e30);
    (much > 0.0).then_some((fog, much))
}

/// What the shader has to know of the fog. Its suns come behind all that is in the rows.
fn in_fog(moment: &Moment, lit: &mut Lamps) -> [[f32; 4]; 4] {
    let Some((fog, much)) = dims(moment) else {
        return [[0.0; 4]; 4];
    };
    let first = lit.rows.len();
    let suns = lit.rows[..lit.count].iter().filter(|row| row[3] < 0.0);
    let suns: Vec<_> = suns.copied().collect();
    let color = fog.color.map(|color| {
        let light = Space::Linear.to_acescg(color.map(f64::from));
        light.map(|x| x as f32)
    });
    let [r, g, b] = color.unwrap_or_default();
    let eye = moment.camera.place.at[1];
    let less = fog.falloff.map_or(0.0, |half| LN_2 / half.max(1e-6));
    let thick = [much, fog.height - eye, less, fog.max.clamp(0.0, 1.0)];
    let glow = fog.sun_glow.clamp(0.0, 1.0);
    let count = if color.is_some() { 0 } else { suns.len() };
    lit.rows.extend(suns);
    [
        thick.map(|x| x as f32),
        [r, g, b, f32::from(u8::from(color.is_some()))],
        [first as f32, count as f32, glow as f32, eye as f32],
        [fog.ahead as f32, 0.0, 0.0, 0.0],
    ]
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
        self.forget();
        forget(&mut self.depth);
        forget(&mut self.marks.depth);
        for one in &mut self.marks.ghosts {
            forget(one);
        }
    }
}

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The `n`th of a row of parts of 1 that fill it more and more evenly.
fn halton(mut n: u32, base: u32) -> f64 {
    let (mut part, mut all) = (1.0, 0.0);
    while n > 0 {
        part /= f64::from(base);
        all += part * f64::from(n % base);
        n /= base;
    }
    all
}

/// How far away each point of a picture of this size is. It stays there for the next one.
pub(crate) fn depth<'a>(
    gpu: &Gpu,
    there: &'a mut Option<wgpu::Texture>,
    size: wgpu::Extent3d,
) -> &'a wgpu::Texture {
    kept(gpu, there, (size, 1), DEPTH)
}

/// Something of each point of a picture of this size, which stays there too, and how many samples
/// each point has.
pub(crate) fn kept<'a>(
    gpu: &Gpu,
    there: &'a mut Option<wgpu::Texture>,
    (size, samples): (wgpu::Extent3d, u32),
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
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    })
}

/// A browser keeps what is only dropped until it clears away.
pub(crate) fn forget(texture: &mut Option<wgpu::Texture>) {
    if let Some(texture) = texture.take() {
        texture.destroy();
    }
}

pub(crate) type Axes = [[f64; 3]; 3];

/// The lens as the shader wants it, how deep something is in a flat picture, and the camera's
/// axes. `None` when it takes no picture.
pub(crate) fn lens(camera: &Camera, aspect: f64) -> Option<([f32; 3], [f32; 4], Axes)> {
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
        _ => return wgpu::Color::TRANSPARENT,
    };
    let more = moment.brighter();
    let [r, g, b] = color.map(|x| (f64::from(x) * more).clamp(-MOST, MOST));
    wgpu::Color { r, g, b, a: 1.0 }
}

pub(crate) fn bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|x| x.to_le_bytes()).collect()
}
