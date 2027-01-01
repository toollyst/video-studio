mod around;
mod blur;
mod fog;
mod needs;
mod open;
mod photo;
mod rows;
mod shadow;
mod shift;
mod streaks;
mod unseen;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::task::{Context, Poll, Wake, Waker};

use kino_frame::{
    Behind, Camera, Cone, Flat, Lamp, Light, Maps, MeshKey, Moment, PaintKey, PictureKey,
    PictureKind, PictureShape, Place, Repeat, Slot, Surface, Take, Thing,
};
use kino_gpu::{Gpu, Picture, wgpu};
use kino_math::{Mat3, cross, dot, length, subtract};
use kino_mesh::{Mesh, block};
use kino_shade::{LIGHT, Paint};

use crate::by_hand::{Dice, Is, Known, UP, is_white, white, wrong_paints};
use crate::{Ghost, MarkLook, Marked, Meshes, Pictures, ScenePass, Skipped, Stroke, WrongPaint};

/// `None` when there is no card here and none is needed.
fn gpu() -> Option<Gpu> {
    let needed = std::env::var_os("KINO_GPU").is_some();
    match pollster::block_on(Gpu::open()) {
        Err(why) if needed => panic!("{why}"),
        gpu => gpu.ok(),
    }
}

/// A surface, which way it faces, where the camera and the sun are, and how much light comes
/// from there and from all around.
type Case = (Is, [[f64; 3]; 3], [f64; 2]);

/// What the shader that draws makes of them, with the surfaces where it always has them.
fn on_card(gpu: &Gpu, cases: &[Case]) -> Vec<f64> {
    let rest = &*crate::paints::REST;
    let program = Paint::default().programs(LIGHT, rest, false).unwrap().whole
        + "struct Case { n: vec4f, v: vec4f, l: vec4f }
        @group(0) @binding(19) var<storage, read> surfaces: array<kino_Row>;
        @group(0) @binding(6) var<storage, read> cases: array<Case>;
        @group(0) @binding(7) var<storage, read_write> sent: array<vec4f>;
        @compute @workgroup_size(1) fn all(@builtin(global_invocation_id) id: vec3u) {
            let one = cases[id.x];
            let s = kino_own(surfaces[id.x], vec3f());
            let is = kino_ready(s, one.n.xyz, one.v.xyz, vec3f(one.l.w), vec2f());
            sent[id.x] = vec4f(is.rest + kino_from(is, one.l.xyz) * one.v.w, 1.0);
        }";
    let bytes = |numbers: Vec<f64>| -> Vec<u8> {
        let numbers = numbers.into_iter();
        numbers.flat_map(|x| (x as f32).to_le_bytes()).collect()
    };
    let surfaces = bytes(cases.iter().flat_map(|(is, ..)| *is).collect());
    let ways = cases.iter().flat_map(|(_, [n, v, l], [sun, around])| {
        let ways = [[n[0], n[1], n[2], 0.0], [v[0], v[1], v[2], *sun]];
        [ways[0], ways[1], [l[0], l[1], l[2], *around]].concat()
    });
    let ways = bytes(ways.collect());
    let buffer = |size, usage| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let size = cases.len() as u64 * 16;
    let [rows, there] = [surfaces, ways].map(|bytes| {
        let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let buffer = buffer(bytes.len() as u64, usage);
        gpu.queue.write_buffer(&buffer, 0, &bytes);
        buffer
    });
    // Without a sky and a fog nothing is read from these.
    let nothing = buffer(crate::scene_pass::INPUT, wgpu::BufferUsages::UNIFORM);
    let no_lamps = buffer(64, wgpu::BufferUsages::STORAGE);
    let sent = buffer(
        size,
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
    );
    let back = buffer(
        size,
        wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
    );
    let module = crate::paints::shader(gpu, "cases", program);
    let pipeline = gpu
        .device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("all"),
            compilation_options: Default::default(),
            cache: None,
        });
    let table = crate::paints::split_table(gpu);
    let (sky, evenly) = (crate::around::none(gpu), crate::around::evenly(gpu));
    let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
    let bindings = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            entry(0, nothing.as_entire_binding()),
            entry(19, rows.as_entire_binding()),
            entry(2, wgpu::BindingResource::TextureView(&table)),
            entry(4, no_lamps.as_entire_binding()),
            entry(6, there.as_entire_binding()),
            entry(7, sent.as_entire_binding()),
            entry(9, wgpu::BindingResource::TextureView(&sky)),
            entry(10, wgpu::BindingResource::TextureView(&sky)),
            entry(11, wgpu::BindingResource::Sampler(&evenly)),
        ],
    });
    let mut work = gpu.device.create_command_encoder(&Default::default());
    let mut pass = work.begin_compute_pass(&Default::default());
    pass.set_pipeline(&pipeline);
    pass.set_bind_group(0, &bindings, &[]);
    pass.dispatch_workgroups(cases.len() as u32, 1, 1);
    drop(pass);
    work.copy_buffer_to_buffer(&sent, 0, &back, 0, size);
    gpu.queue.submit([work.finish()]);
    back.map_async(wgpu::MapMode::Read, .., |is| is.unwrap());
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    let bytes = back.get_mapped_range(..).unwrap();
    let numbers = bytes.as_chunks::<16>().0.iter();
    let red = numbers.map(|all| f64::from(f32::from_le_bytes(*all.first_chunk().unwrap())));
    red.collect()
}

#[test]
fn nothing_makes_light_of_what_comes_from_all_around() {
    let Some(gpu) = gpu() else { return };
    let cases = white().into_iter();
    let cases: Vec<Case> = cases.map(|(is, v)| (is, [UP, v, UP], [0.0, 1.0])).collect();
    for (sent, (is, ..)) in on_card(&gpu, &cases).into_iter().zip(&cases) {
        // The last bit of a number with 32 of them.
        is_white(is, sent, 1.0 + 1e-6);
    }
}

#[test]
fn the_card_calculates_what_the_formulas_say() {
    let Some(gpu) = gpu() else { return };
    let (mut dice, mut known) = (Dice(29), Known::default());
    let cases = (0..1000).map(|_| {
        let mut part = || dice.between(0.0, 1.0);
        let mut is = [0; 16].map(|_| part());
        // Reflections can be stronger than usual, and nothing makes light faster.
        is[6] *= 2.0;
        is[7] = 1.0 + 1.5 * is[7];
        is[10] += 1.0;
        let light = [part(), part()];
        let n = dice.out_of(UP);
        (is, [n, dice.out_of(n), dice.out_of(n)], light)
    });
    let cases: Vec<Case> = cases.collect();
    for (sent, (is, [n, v, l], light)) in on_card(&gpu, &cases).into_iter().zip(&cases) {
        let wanted = known.light(is, *n, *v, *l, *light);
        let allowed = if wanted < 1.0 {
            1.0 / 255.0
        } else {
            0.01 * wanted
        };
        assert!(
            (sent - wanted).abs() <= allowed,
            "{sent} {wanted} {is:?} {n:?} {v:?} {l:?} {light:?}"
        );
    }
}

/// Three boxes next to each other in the middle of the picture.
pub(crate) fn boxes() -> Moment {
    let thing = |number| Thing {
        number,
        mesh: MeshKey(1),
        place: Place {
            at: [1.3 * (f64::from(number) - 1.0), 0.0, -4.0],
            turn: Mat3::IDENTITY,
        },
        surface: Surface::default(),
        maps: None,
        paint: PaintKey::default(),
        seen: true,
        shadow: true,
    };
    Moment {
        camera: Camera {
            sensor_mm: [36.0; 2],
            ..Camera::default()
        },
        background: Behind::Light([0.0, 0.0, 1.0]),
        things: [0, 1, 2].map(thing).into(),
        lights: vec![
            Light::Sun {
                toward: [0.3, 0.4, 0.8],
                lux: 60_000.0,
                color: [1.0; 3],
                size: 0.004_65,
                shadows: true,
            },
            Light::Around {
                lux: 30_000.0,
                color: [1.0; 3],
            },
        ],
        ..Moment::default()
    }
}

pub(crate) struct Scene(
    pub(crate) Gpu,
    pub(crate) Meshes,
    pub(crate) ScenePass,
    pub(crate) Pictures,
);

const SIZE: u32 = 128;

impl Scene {
    pub(crate) fn new() -> Option<Self> {
        let gpu = gpu()?;
        let mut meshes = Meshes::default();
        meshes.put(&gpu, MeshKey(1), &block([0.7; 3]));
        let scene = ScenePass::new(&gpu, Picture::FORMAT);
        Some(Self(gpu, meshes, scene, Pictures::default()))
    }

    fn put(&self, key: u64, name: &str, text: &str) -> PaintKey {
        let (name, text) = (name.into(), text.into());
        let paint = Paint { name, text };
        assert!(self.2.put_paint(&self.0, PaintKey(key), &paint));
        PaintKey(key)
    }

    pub(crate) fn draw(&mut self, moment: &Moment) -> (Vec<[u8; 4]>, Skipped) {
        self.draw_at(SIZE, moment)
    }

    pub(crate) fn draw_at(&mut self, size: u32, moment: &Moment) -> (Vec<[u8; 4]>, Skipped) {
        let Self(gpu, meshes, scene, pictures) = self;
        let mut skipped = Skipped::default();
        let picture = gpu.picture(size, size, |view| {
            skipped = scene.draw(gpu, view, moment, meshes, pictures);
        });
        let picture = pollster::block_on(picture).unwrap();
        (picture.rgba.as_chunks::<4>().0.to_vec(), skipped)
    }
}

const OPEN: &str = "fn surface(at: Point, own: Surface) -> Surface {\n    var s = own;\n    ";
const CLOSE: &str = "\n    return s;\n}\n";

#[test]
fn a_wrong_paint_hurts_nobody_else() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut moment = boxes();
    let (good, skipped) = scene.draw(&moment);
    assert_eq!(skipped, Skipped::default());
    let (left, right) = (0..SIZE as usize).partition::<Vec<_>, _>(|x| *x < 44);
    let right: Vec<_> = right.into_iter().filter(|x| *x > 84).collect();
    for ((text, line), key) in wrong_paints().iter().zip(1..) {
        moment.things[1].paint = scene.put(key, "Broken", text);
        let (picture, skipped) = scene.draw(&moment);
        let [
            WrongPaint {
                name,
                line: is,
                why,
            },
        ] = &skipped.wrong[..]
        else {
            panic!("{skipped:?}")
        };
        assert_eq!((name.as_str(), is), ("Broken", line), "{why}");
        assert!(!why.is_empty() && !why.contains('\n'), "{why:?}");
        assert_eq!(skipped.waiting, 0);
        let mut seen = BTreeSet::<[u8; 4]>::new();
        for (row, was) in picture
            .chunks(SIZE as usize)
            .zip(good.chunks(SIZE as usize))
        {
            assert!(left.iter().chain(&right).all(|x| row[*x] == was[*x]));
            seen.extend(row[44..=84].to_vec());
        }
        // Two greys, and the blue behind.
        assert_eq!(seen.len(), 3, "{seen:?}");
        assert!(seen.contains(&[51, 51, 51, 255]) && seen.contains(&[102, 102, 102, 255]));
    }
    // One that nobody put there.
    moment.things[1].paint = PaintKey(99);
    let (_, skipped) = scene.draw(&moment);
    assert_eq!(skipped.wrong[0].name, "99");
}

#[test]
fn a_paint_that_is_not_ready_is_simple_for_now() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut moment = boxes();
    moment.things[1].paint = scene.put(1, "Slow", &format!("{OPEN}s.metalness = 1.0;{CLOSE}"));
    let ready = Rc::new(Cell::new(false));
    let theirs = ready.clone();
    scene.2.paints.hold(async move {
        std::future::poll_fn(|_| match theirs.get() {
            true => std::task::Poll::Ready(()),
            false => std::task::Poll::Pending,
        })
        .await;
    });
    let (simple, skipped) = scene.draw(&moment);
    assert_eq!((skipped.waiting, skipped.wrong.len()), (1, 0));
    ready.set(true);
    pollster::block_on(scene.2.settled());
    let (picture, skipped) = scene.draw(&moment);
    assert_eq!(skipped, Skipped::default());
    assert!(picture != simple);
    // Lambert: the half that faces the camera sends back what comes from all around and 0.8 of
    // the sun, and both make white at 1.2 × 2¹⁵ × π lux.
    let toward = 0.8 / 0.89_f64.sqrt();
    let wanted = 0.5 * (60_000.0 * toward + 30_000.0) / PI / 39_321.6 * 255.0;
    let is = f64::from(simple[(SIZE / 2 * SIZE + SIZE / 2) as usize][0]);
    assert!((is - wanted).abs() <= 1.0, "{is} {wanted}");
}

/// Films ask for every frame, and small pictures for every one.
#[test]
fn only_who_has_to_wait_is_noted() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let moment = boxes();
    for _ in 0..1000 {
        pollster::block_on(scene.2.settled());
    }
    assert_eq!(scene.2.paints.noted(), 0);

    scene.put(1, "Slow", &format!("{OPEN}{CLOSE}"));
    let ready = Rc::new(Cell::new(false));
    let theirs = ready.clone();
    // It answers and tells nobody, so whoever draws has to pass it on.
    scene.2.paints.hold(std::future::poll_fn(move |_| {
        if theirs.get() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }));
    let woken = Arc::new(Count::default());
    let waker = Waker::from(woken.clone());
    let mut two = [0; 2].map(|_| Box::pin(scene.2.settled()));
    let mut look = |is| {
        let mut context = Context::from_waker(&waker);
        two.iter_mut()
            .all(|one| one.as_mut().poll(&mut context) == is)
    };
    assert!(look(Poll::Pending));
    scene.draw(&moment);
    assert_eq!((scene.2.paints.noted(), woken.0.load(Relaxed)), (2, 0));
    ready.set(true);
    scene.draw(&moment);
    assert_eq!((scene.2.paints.noted(), woken.0.load(Relaxed)), (0, 2));
    assert!(look(Poll::Ready(())));
    assert_eq!(scene.2.paints.noted(), 0);
}

#[derive(Default)]
struct Count(AtomicUsize);

impl Wake for Count {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Relaxed);
    }
}

/// [`boxes`] without shadows. With them there is one pipeline more for each.
fn unshaded() -> Moment {
    let mut moment = boxes();
    moment.things.iter_mut().for_each(|one| one.shadow = false);
    moment
}

#[test]
fn numbers_make_no_new_shaders() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut moment = unshaded();
    let mut dice = Dice(3);
    moment.things = (0..1000)
        .map(|number| {
            let numbers = [0; 2].map(|_| dice.between(0.0, 1.0) as f32);
            let mut one = moment.things[1].clone();
            one.number = number;
            (one.surface.roughness, one.surface.metalness) = numbers.into();
            one
        })
        .collect();
    assert_eq!(scene.draw(&moment).1, Skipped::default());
    assert_eq!(scene.2.paints.made(), 1);
    let text = format!("{OPEN}s.roughness = 1.0;{CLOSE}");
    moment.things[0].paint = scene.put(1, "One", &text);
    moment.things[1].paint = scene.put(2, "Two", &text);
    assert_eq!(scene.draw(&moment).1, Skipped::default());
    assert_eq!(scene.2.paints.made(), 2);
    // One for other pictures has the same.
    assert_eq!(scene.2.another(&scene.0).paints.made(), 2);
}

/// A surface whose color comes from a picture, 1 metre wide.
fn colored(key: u64, sides: bool) -> Option<Arc<Maps>> {
    let take = Take {
        slot: Slot::BaseColor,
        instead: [0.8; 3],
        picture: 0,
        from: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        channel: Take::ALL,
        sides,
        green_down: false,
    };
    Some(Arc::new(Maps {
        pictures: vec![(PictureKey(key), Repeat::Repeat)],
        takes: vec![take],
    }))
}

/// Every paint has one pipeline for all surfaces without pictures and one for all others.
#[test]
fn pictures_make_one_more_pipeline_and_only_where_they_are() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut moment = unshaded();
    let (bare, _) = scene.draw(&moment);
    assert_eq!(scene.2.paints.made(), 1);
    // Whatever a paint calls its own things does not matter to the pictures.
    let text = format!(
        "{OPEN}s.metalness = take(0.5);{CLOSE}fn take(spot: f32) -> f32 {{ return spot; }}
        fn push(at: Point) -> vec3f {{ return vec3f(); }}"
    );
    let other = scene.put(1, "Other", &text);
    for (paint, made) in [(PaintKey::default(), 3), (other, 4)] {
        moment.things = (0..100)
            .map(|number| {
                let mut one = unshaded().things[1].clone();
                (one.number, one.paint) = (number, paint);
                one.maps = colored(number.into(), false);
                one
            })
            .collect();
        assert_eq!(scene.draw(&moment).1, Skipped::default());
        assert_eq!(scene.2.paints.made(), made);
    }
    let (again, _) = scene.draw(&unshaded());
    assert!(again == bare);
    // Shadows need one more, only for the paint that is there and without pictures.
    scene.draw(&boxes());
    assert_eq!(scene.2.another(&scene.0).paints.made(), 5);
}

/// A shape without coordinates gets its pictures from three sides, whatever was said about it.
#[test]
fn a_shape_without_coordinates_has_its_pictures_from_the_sides() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let shape = PictureShape {
        size: [4, 4],
        kind: PictureKind::Flat8,
        space: None,
    };
    let key = PictureKey(1);
    scene.3.start(&scene.0, key, shape, 0);
    for level in 0..shape.levels() {
        let [width, height] = shape.level(level);
        let point = |i| [(60 * (i % width)) as u8, (60 * (i / width)) as u8, 90, 255];
        let points: Vec<_> = (0..width * height).map(point).collect();
        assert!(scene.3.rows(&scene.0, key, level, 0, points.as_flattened()));
    }
    let with = block([1.0; 3]);
    let without = Mesh {
        uvs: Vec::new(),
        ..with.clone()
    };
    scene.1.put(&scene.0, MeshKey(2), &with);
    scene.1.put(&scene.0, MeshKey(3), &without);
    let mut draw = |mesh, sides| {
        let mut moment = boxes();
        // Turned, so that three of its sides are seen.
        let place = Place {
            at: [0.0, 0.0, -2.5],
            turn: Mat3([[0.8, 0.36, -0.48], [0.0, 0.8, 0.6], [0.6, -0.48, 0.64]]),
        };
        moment.things.truncate(1);
        let thing = &mut moment.things[0];
        (thing.mesh, thing.place, thing.maps) = (MeshKey(mesh), place, colored(1, sides));
        scene.draw(&moment).0
    };
    let sides = draw(2, true);
    assert!(draw(3, false) == sides);
    assert!(draw(3, true) == sides);
    assert!(draw(2, false) != sides);
}

/// What is closed is not seen from behind, whoever looks from where, and otherwise all is as if
/// nobody knew that it is closed.
#[test]
fn nobody_sees_the_back_of_what_is_closed() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let half = 0.5;
    let shapes = [
        block([1.0; 3]),
        kino_mesh::ball(half, 64, 32),
        kino_mesh::Model::cylinder(0.5, 1.0, 64).draw(0).mesh,
    ];
    for (key, mesh) in (10..).step_by(2).zip(&shapes) {
        assert!(mesh.closed);
        let open = Mesh {
            closed: false,
            ..mesh.clone()
        };
        scene.1.put(&scene.0, MeshKey(key), mesh);
        scene.1.put(&scene.0, MeshKey(key + 1), &open);
    }
    let mut moment = boxes();
    moment.lights.clear();
    moment.things.truncate(1);
    // Each point says which way its surface faces.
    let white = moment.camera.white();
    let shows = format!("s.emission = (at.normal * 0.4 + 0.5) * {white:.6};");
    let dark = "s.base_color = vec3f(); s.specular_weight = 0.0; ";
    let text = format!("{OPEN}{dark}{shows}{CLOSE}");
    let paint = scene.put(1, "Faces", &text);
    let mut dice = Dice(69);
    let (mut backs, mut others) = ([0; 2], 0);
    for n in 0..240 {
        let mut some = |far: f64| dice.between(-far, far);
        let look = [some(1.0), some(0.7), some(1.0)];
        let look = kino_math::unit(look).unwrap_or(UP);
        // Some look from far, some from near, and some from inside.
        let far = [6.0, 2.5, 1.0, 0.45][n % 4] + some(0.2);
        let side = kino_math::unit(cross(UP, look)).unwrap();
        let axes = Mat3([side, cross(look, side), look].map(|way| way.map(|x| x as f32)));
        let at = look.map(|x| x * far);
        let flat = (n % 5 == 0).then(|| Flat {
            toward: look,
            first: some(1.2),
            last: -100.0,
            across: 2.0,
        });
        moment.camera.place = Place { at, turn: axes };
        moment.camera.flat = flat;
        let thing = &mut moment.things[0];
        let mirror = if n % 3 == 0 { -1.0 } else { 1.0 };
        let turn = Mat3([[mirror, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
        (thing.place, thing.paint) = (Place { at: [0.0; 3], turn }, paint);
        let key = 10 + 2 * (n as u64 % 3 + n as u64 / 3) % 6;
        let pictures = [0, 1].map(|open| {
            moment.things[0].mesh = MeshKey(key + open);
            let (picture, skipped) = scene.draw(&moment);
            assert_eq!(skipped, Skipped::default());
            picture
        });
        let both = pictures[0].iter().zip(&pictures[1]);
        others = others.max(both.filter(|(a, b)| a != b).count());
        let is_out = moment.camera.flat.is_none() && far > 1.5;
        for (picture, backs) in pictures.iter().zip(&mut backs).filter(|_| is_out) {
            for point in picture.iter().filter(|point| point[0] > 10) {
                let [x, y, z] = [0, 1, 2].map(|i| (f64::from(point[i]) / 255.0 - 0.5) / 0.4);
                let normal = [x * f64::from(mirror), y, z];
                // At the edge of something round it turns away a little between two points.
                let way = subtract(at, normal.map(|x| x * 0.5));
                *backs += usize::from(dot(normal, way) / length(way) < -0.12);
            }
        }
    }
    println!(
        "seen from behind, without knowing and now: {} {}",
        backs[1], backs[0]
    );
    assert_eq!(backs[0], 0);
    assert!(others < 5, "{others}");
}

/// A flat shape is drawn as if it were two, so that it needs no pipeline of its own. That is the
/// same picture from either side, also with a surface that is not as flat as the shape.
#[test]
fn a_flat_shape_looks_the_same_from_either_side_as_if_drawn_once() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let flat = kino_mesh::Model::plane([1.0, 1.5]).draw(0).mesh;
    // The same, and one point more that nobody sees. So it is not flat any more.
    let mut other = flat.clone();
    other.points.push([0.0, 1.0, 0.0]);
    other.normals.push(UP.map(|x| x as f32));
    if !other.uvs.is_empty() {
        other.uvs.push([0.0; 2]);
    }
    let last = other.points.len() as u32 - 1;
    other.triangles.push([last; 3]);
    scene.1.put(&scene.0, MeshKey(10), &flat);
    scene.1.put(&scene.0, MeshKey(11), &other);
    let bent = "s.normal = normalize(at.normal + 0.4 * sin(9.0 * at.place));";
    let paint = scene.put(1, "Bent", &format!("{OPEN}{bent}{CLOSE}"));
    let mut moment = boxes();
    moment.things.truncate(1);
    let mut dice = Dice(70);
    for n in 0..80 {
        let mut some = |far: f64| dice.between(-far, far);
        let look = [some(1.0), some(1.0), some(1.0)];
        let look = kino_math::unit(look).unwrap_or(UP);
        let side = kino_math::unit(cross(UP, look)).unwrap();
        let axes = Mat3([side, cross(look, side), look].map(|way| way.map(|x| x as f32)));
        moment.camera.place = Place {
            at: look.map(|x| 3.0 * x),
            turn: axes,
        };
        let mirror = if n % 3 == 0 { -1.0 } else { 1.0 };
        let thing = &mut moment.things[0];
        thing.place = Place {
            at: [0.0; 3],
            turn: Mat3([[mirror, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]),
        };
        thing.paint = if n % 2 == 0 {
            paint
        } else {
            PaintKey::default()
        };
        let pictures = [10, 11].map(|key| {
            moment.things[0].mesh = MeshKey(key);
            let (picture, skipped) = scene.draw(&moment);
            assert_eq!(skipped, Skipped::default());
            picture
        });
        assert!(pictures[0].iter().any(|point| *point != pictures[0][0]));
        assert!(pictures[0] == pictures[1], "{n}");
    }
}

#[test]
fn a_paint_can_push_points_out() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut moment = boxes();
    let push = "fn push(at: Point) -> vec3f { return vec3f(0.0, 0.5, 0.0); }";
    let pushed = scene.put(1, "Up", &format!("{OPEN}{CLOSE}{push}"));
    moment.things[1].paint = pushed;
    let (one, skipped) = scene.draw(&moment);
    assert_eq!(skipped, Skipped::default());
    moment.things[1].paint = PaintKey::default();
    moment.things[1].place.at[1] = 0.5;
    let (other, _) = scene.draw(&moment);
    let covered = |all: &[[u8; 4]], at: usize| all[at][0] != 0;
    let wide = SIZE as usize;
    for at in wide + 1..one.len() - wide - 1 {
        let near = [at - wide, at - 1, at, at + 1, at + wide];
        assert!(
            near.iter()
                .any(|near| covered(&one, *near) == covered(&other, at))
        );
    }
    let count = |all: &[[u8; 4]]| (0..all.len()).filter(|at| covered(all, *at)).count();
    assert!(count(&one).abs_diff(count(&other)) < 40);
}

/// How far it is from each point to the nearest that has a number, in points up to 9.
fn far_from(numbers: &[u32]) -> Vec<f64> {
    let wide = SIZE as i32;
    let far = |at: i32| {
        let around = (0..19 * 19).map(|n| [n % 19 - 9, n / 19 - 9]);
        let there = around.filter(|[x, y]| {
            let [x, y] = [at % wide + x, at / wide + y];
            let inside = (0..wide).contains(&x) && (0..wide).contains(&y);
            inside && numbers[(y * wide + x) as usize] > 0
        });
        let far = there.map(|[x, y]| f64::from(x * x + y * y).sqrt());
        far.fold(9.0, f64::min)
    };
    (0..wide * wide).map(far).collect()
}

impl Scene {
    pub(crate) fn numbers(&mut self, moment: &Moment) -> Vec<u32> {
        let Self(gpu, meshes, scene, pictures) = self;
        let picture = scene.numbers(gpu, [SIZE, SIZE], moment, meshes, pictures);
        let picture = pollster::block_on(picture).unwrap();
        let points = picture.rgba.as_chunks::<4>().0.iter();
        points.map(|point| u32::from_le_bytes(*point)).collect()
    }

    /// The same as `draw`, with the lines of what is marked.
    fn marked(&mut self, moment: &Moment, marked: Marked) -> Vec<[u8; 4]> {
        let Self(gpu, meshes, scene, pictures) = self;
        scene.mark(marked);
        let picture = gpu.picture(SIZE, SIZE, |view| {
            scene.draw(gpu, view, moment, meshes, pictures);
            scene.draw_marks(gpu, view);
        });
        let picture = pollster::block_on(picture).unwrap();
        scene.mark(Marked::default());
        picture.rgba.as_chunks::<4>().0.to_vec()
    }
}

/// A line from place to place.
fn line(places: &[[f64; 3]]) -> Vec<Stroke> {
    let pieces = places.windows(2);
    let pieces = pieces.map(|two| Stroke {
        ends: [two[0], two[1]],
        color: [255, 170, 0, 255],
        wide: 2.0,
    });
    pieces.collect()
}

/// Nothing, but as lines would look.
fn looking() -> Marked {
    let look = MarkLook {
        color: [1.0, 2.0 / 3.0, 0.0],
        wide: 2.0,
        behind: 0.35,
        edge: 2.2,
    };
    Marked {
        look,
        ..Marked::default()
    }
}

fn around(number: u32) -> Marked {
    Marked {
        numbers: vec![number],
        ..looking()
    }
}

const ORANGE: [u8; 4] = [255, 170, 0, 255];

/// Whether this is what was there with a faint line over it.
fn is_faint(is: [u8; 4], was: [u8; 4]) -> bool {
    (0..3).all(|i| {
        let [from, to] = [was[i], ORANGE[i]].map(f64::from);
        (from + (to - from) * 0.35 - f64::from(is[i])).abs() < 1.1
    })
}

/// Points of the picture change next to what is marked and nowhere else, wherever it really is.
/// Where something is in front of that, they change only a little.
#[test]
fn a_line_goes_around_what_is_marked() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let push = "fn push(at: Point) -> vec3f { return vec3f(0.0, 0.5, 0.0); }";
    let pushed = scene.put(1, "Up", &format!("{OPEN}{CLOSE}{push}"));
    let own = scene.put(2, "Dark", &format!("{OPEN}s.base_weight = 0.1;{CLOSE}"));
    for (paint, turn) in [
        (PaintKey::default(), 0.0),
        (own, 0.3),
        (pushed, 0.0),
        (pushed, 0.4),
    ] {
        let mut moment = boxes();
        moment.things[1].paint = paint;
        let [sin, cos] = [kino_math::sin(turn), kino_math::cos(turn)].map(|x| x as f32);
        moment.things[1].place.turn = Mat3([[cos, -sin, 0.0], [sin, cos, 0.0], [0.0, 0.0, 1.0]]);
        // The one on the right is in front of half of it.
        moment.things[2].place.at = [0.35, 0.2, -3.0];
        let (bare, _) = scene.draw(&moment);
        let whole = scene.numbers(&moment);
        let mut alone = moment.clone();
        alone.things = vec![moment.things[1].clone()];
        let shape = scene.numbers(&alone);
        assert!(shape.iter().all(|number| [0, 2].contains(number)));
        // Both say the same where nothing is in front.
        let seen = |at: usize| whole[at] == 2;
        assert!((0..shape.len()).all(|at| !seen(at) || shape[at] == 2));
        let far = far_from(&shape);
        let is_seen: Vec<_> = (0..shape.len()).map(|at| u32::from(seen(at))).collect();
        let to_seen = far_from(&is_seen);

        let marked = scene.marked(&moment, around(1));
        let (mut clear, mut faint) = (0, 0);
        for at in 0..far.len() {
            if far[at] == 0.0 || far[at] >= 2.5 {
                assert_eq!(marked[at], bare[at], "{at}");
            } else if to_seen[at] <= 1.5 {
                assert_eq!(marked[at], ORANGE, "{at}");
                clear += 1;
            } else if far[at] <= 1.5 && to_seen[at] >= 2.5 {
                let (is, was) = (marked[at], bare[at]);
                assert!(is_faint(is, was), "{at}: {was:?} {is:?}");
                faint += 1;
            }
        }
        assert!(clear > 60 && faint > 15, "{clear} {faint}");
        // It is gone with the mark.
        assert!(scene.draw(&moment).0 == bare);
        // What is not in the picture has no line, nor what nobody knows.
        assert!(scene.marked(&moment, around(7)) == bare);
    }
}

/// Whatever has a paint of its own can be anywhere, so its lines are looked for in the whole
/// picture. The others are only looked for where they can be, and nothing is missing there.
#[test]
fn lines_are_looked_for_where_they_can_be() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let same = scene.put(1, "Same", &format!("{OPEN}{CLOSE}"));
    let mut most = 0;
    let flat = Flat {
        across: 3.0,
        toward: [0.0, 0.0, 1.0],
        first: 5.0,
        last: -20.0,
    };
    for turn in 0..80 {
        let at = f64::from(turn);
        let [sin, cos] = [kino_math::sin(at), kino_math::cos(at)].map(|x| x as f32);
        let mut moment = boxes();
        moment.camera.flat = (turn % 2 == 1).then_some(flat);
        // Anywhere: beside the picture, at its edges, around the camera and behind it.
        moment.things[1].place = Place {
            at: [2.5 * f64::from(sin), 2.0 * f64::from(cos), -3.5 + at % 5.0],
            turn: Mat3([[cos, sin, 0.0], [-sin, cos, 0.3], [0.0, 0.2, 1.0]]),
        };
        let part = scene.marked(&moment, around(1));
        let (bare, _) = scene.draw(&moment);
        most = most.max((0..bare.len()).filter(|i| part[*i] != bare[*i]).count());
        moment.things[1].paint = same;
        assert!(scene.marked(&moment, around(1)) == part, "{turn}");
    }
    assert!(most > 100, "{most}");
}

/// In front of everything the whole way is seen, and behind the boxes only a little of it. Where two
/// of its pieces meet it is as everywhere.
#[test]
fn a_way_is_faint_where_something_is_in_front_of_it() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let moment = boxes();
    let (bare, _) = scene.draw(&moment);
    let numbers = scene.numbers(&moment);
    let seen = |p: [f64; 3]| {
        let at = moment.camera.point(p, 1.0).unwrap();
        at.map(|x| x * f64::from(SIZE))
    };
    let [front, back] = [-3.0, -5.0].map(|z| {
        let way = (0..=16).map(|i| [f64::from(i) / 8.0 - 1.0, 0.0, z]);
        way.collect::<Vec<_>>()
    });
    for (way, is_behind) in [(front, false), (back, true)] {
        let ends = [way[0], way[16]].map(|p| seen(p)[0].round() as usize);
        let marked = scene.marked(
            &moment,
            Marked {
                strokes: line(&way),
                ..looking()
            },
        );
        let mut faint = 0;
        for (at, (is, was)) in marked.iter().zip(&bare).enumerate() {
            let [x, y] = [at % SIZE as usize, at / SIZE as usize];
            if !(63..65).contains(&y) || !(ends[0]..ends[1]).contains(&x) {
                assert_eq!(is, was, "{x} {y}");
            } else if is_behind && numbers[at] > 0 {
                assert!(is_faint(*is, *was), "{x} {y}: {was:?} {is:?}");
                faint += 1;
            } else {
                assert_eq!(*is, ORANGE, "{x} {y}");
            }
        }
        assert_eq!(faint > 20, is_behind, "{faint}");
    }
}

/// One that begins behind the camera comes in from the side, and one that is all behind it is not
/// there.
#[test]
fn a_way_past_the_camera_is_cut_off() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let moment = boxes();
    let (bare, _) = scene.draw(&moment);
    let mut look = |ends: [[f64; 3]; 2]| {
        let strokes = line(&ends);
        let marked = scene.marked(
            &moment,
            Marked {
                strokes,
                ..looking()
            },
        );
        let changed = (0..bare.len()).filter(|at| marked[*at] != bare[*at]);
        let places = changed.map(|at| [at % SIZE as usize, at / SIZE as usize]);
        places
            .map(|at| at.map(|x| x as f64 + 0.5))
            .collect::<Vec<_>>()
    };
    let (behind, ahead) = ([0.3, -0.4, 2.0], [-0.5, 1.0, -6.0]);
    let there = look([behind, ahead]);
    assert_eq!(look([ahead, behind]), there);
    let seen = |part: f64| {
        let p = [0, 1, 2].map(|i| ahead[i] + (behind[i] - ahead[i]) * part);
        let at = moment.camera.point(p, 1.0).unwrap();
        at.map(|x| x * f64::from(SIZE))
    };
    let ([ax, ay], [bx, by]) = (seen(0.0), seen(0.7));
    let long = (bx - ax).hypot(by - ay);
    for [x, y] in &there {
        let off = ((bx - ax) * (y - ay) - (by - ay) * (x - ax)) / long;
        assert!(off.abs() < 1.6, "{x} {y}: {off}");
    }
    // It goes on to the end of the picture.
    let ends = there
        .iter()
        .any(|at| at.iter().any(|x| [0.5, 127.5].contains(x)));
    assert!(ends && there.len() > 60, "{}", there.len());
    assert!(look([behind, [1.0, 2.0, 3.0]]).is_empty());
    // To the same place it is a dot.
    let dot = look([ahead, ahead]);
    assert!((4..=9).contains(&dot.len()), "{dot:?}");
    let [x, y] = seen(0.0);
    assert!(
        dot.iter().all(|at| (at[0] - x).hypot(at[1] - y) < 2.2),
        "{dot:?}"
    );
}

/// A ghost is seen where nothing is in front of it, each point of it once, and is stronger where
/// it ends. Of two the nearer one is seen.
#[test]
fn a_ghost_lies_over_the_picture_once() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut moment = boxes();
    let mut thing = moment.things[0].clone();
    moment.things.clear();
    let bare = scene.draw(&moment).0[0];
    let mut at = |z: f64, color: [u8; 4]| {
        thing.place = Place {
            at: [0.0, 0.0, z],
            ..Place::default()
        };
        Ghost {
            things: vec![thing.clone()],
            color,
        }
    };
    let ([red, green], middle) = (
        [at(-6.0, [255, 0, 0, 100]), at(-9.0, [0, 255, 0, 60])],
        (SIZE / 2 * SIZE + SIZE / 2) as usize,
    );
    let mut look = |moment: &Moment, ghosts: Vec<Ghost>| {
        let marked = Marked {
            ghosts,
            ..looking()
        };
        scene.marked(moment, marked)
    };
    let mixed = |color: [u8; 4]| {
        let part = f64::from(color[3]) / 255.0;
        [0, 1, 2].map(|i| f64::from(bare[i]) * (1.0 - part) + f64::from(color[i]) * part)
    };
    let near =
        |is: [u8; 4], color: [f64; 3]| (0..3).all(|i| (f64::from(is[i]) - color[i]).abs() < 2.0);
    let alone = look(&moment, vec![red.clone()]);
    assert!(near(alone[middle], mixed(red.color)), "{:?}", alone[middle]);
    // Whatever changed is of its color, or stronger beside its end.
    let ends = [255, 0, 0, 220];
    let (mut inside, mut edge) = (0, 0);
    for is in alone.iter().filter(|is| **is != bare) {
        match near(*is, mixed(red.color)) {
            true => inside += 1,
            false => {
                assert!(near(*is, mixed(ends)), "{is:?}");
                edge += 1;
            }
        }
    }
    assert!(inside > edge && edge > 20, "{inside} {edge}");
    // The order does not matter.
    let both = look(&moment, vec![red.clone(), green.clone()]);
    assert!(near(both[middle], mixed(red.color)));
    assert!(both == look(&moment, vec![green.clone(), red.clone()]));
    let behind = look(&moment, vec![green.clone()]);
    assert!(near(behind[middle], mixed(green.color)));
    // Behind something that is there, nothing is seen of it.
    let mut front = boxes().things.remove(0);
    front.place = Place {
        at: [0.0, 0.0, -4.0],
        ..Place::default()
    };
    moment.things = vec![front];
    let hidden = look(&moment, vec![red, green]);
    assert!(hidden == look(&moment, Vec::new()));
}

/// The same numbers come from things that share a shape and from things that do not.
#[test]
fn every_point_says_which_thing_is_there() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.1.put(&scene.0, MeshKey(2), &block([0.7; 3]));
    let mut moment = boxes();
    let numbers = scene.numbers(&moment);
    let middle = (SIZE / 2 * SIZE) as usize;
    let row: BTreeSet<_> = numbers[middle..middle + SIZE as usize].iter().collect();
    assert_eq!(row, BTreeSet::from([&0, &1, &2, &3]));
    moment.things[1].mesh = MeshKey(2);
    moment.things.reverse();
    assert!(scene.numbers(&moment) == numbers);
    moment.things.remove(0).number = 9;
    assert!(scene.numbers(&moment).iter().all(|number| *number < 3));
    moment.things.clear();
    assert!(scene.numbers(&moment).iter().all(|number| *number == 0));
}

/// On a ground without end the streak of light runs straight down from the sun, wherever the
/// camera stands and looks. Where a processor draws, a place on such a ground is told a little
/// beside where it is.
#[test]
fn the_sun_on_a_wide_ground_does_not_swing() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.1.put(&scene.0, MeshKey(5), &block([1e6, 0.1, 1e6]));
    let mut moment = plate();
    moment.things[0].surface.specular_weight = 1.0;
    moment.things[0].surface.roughness = 0.3;
    moment.things[0].surface.base_color = [0.0; 3];
    moment.things[0].surface.ior = 1.5;
    moment.camera.ev = 9.0;
    let mut dice = Dice(4);
    let (mut rows, mut widest) = (0, 0.0_f64);
    for _ in 0..20 {
        let [x, high, z] = [(-300.0, 300.0), (0.3, 3.0), (-300.0, 300.0)]
            .map(|(a, b)| f64::from(dice.between(a, b) as f32));
        moment.camera.place.at = [x, high, z];
        moment.things[0].place.at = [0.0, -0.05, 0.0];
        moment.lights = vec![Light::Sun {
            toward: [0.0, 0.2, -1.0],
            lux: 10_000.0,
            color: [1.0; 3],
            size: 0.004_65,
            shadows: false,
        }];
        let (picture, _) = scene.draw(&moment);
        let size = SIZE as usize;
        for y in size * 3 / 4..size - 2 {
            let row = &picture[y * size..(y + 1) * size];
            let light = |x: usize| f64::from(row[x][0]);
            let all: f64 = (0..size).map(light).sum();
            // Some processors see nothing at all of so large a thing from so near.
            if all == 0.0 {
                continue;
            }
            rows += 1;
            assert!(all > 1000.0, "{all}");
            let middle = (0..size).map(|x| (x as f64 + 0.5) * light(x)).sum::<f64>() / all;
            widest = widest.max((middle / size as f64 - 0.5).abs());
        }
    }
    assert!(rows > 20 && widest < 0.002, "{rows} {widest}");
}

const LAMP: Lamp = Lamp {
    at: [0.0; 3],
    candela: 100.0,
    color: [1.0; 3],
    size: 0.05,
    blurs: 1.0,
    aside: [0.0; 3],
    reach: None,
    cone: None,
    shadows: true,
};

/// A white plate 4 m in front of the camera, 0.05 thick, and what is in the middle of it.
fn plate() -> Moment {
    let mut moment = boxes();
    moment.things.truncate(1);
    moment.things[0].mesh = MeshKey(5);
    moment.things[0].place.at = [0.0, 0.0, -4.025];
    moment.things[0].surface = Surface {
        base_color: [1.0; 3],
        specular_weight: 0.0,
        diffuse_roughness: 0.0,
        ..Surface::default()
    };
    moment.lights.clear();
    moment
}

/// How much light is on the plate, in lux, read out of the picture at a place on the plate.
fn lux_at(scene: &mut Scene, moment: &mut Moment, place: [f64; 2], about: f64) -> f64 {
    // Bright, and not too bright to be read.
    moment.camera.ev = kino_math::log2(about / PI / 0.8 / 1.2);
    let (picture, skipped) = scene.draw(moment);
    assert_eq!(skipped, Skipped::default());
    let scale = moment.camera.scale(1.0);
    let half = f64::from(SIZE) / 2.0;
    let [x, y] = [0, 1].map(|i| place[i] * scale[i] / 4.0 * half);
    let at = (half - y) as usize * SIZE as usize + (half + x) as usize;
    f64::from(picture[at][0]) / 255.0 * moment.camera.white() * PI
}

/// What books say: 1000 lumens are 79.58 candela, which is 19.89 lux two metres away.
#[test]
fn lamps_are_as_bright_as_they_say() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene
        .1
        .put(&scene.0, MeshKey(5), &block([20.0, 20.0, 0.05]));
    let mut moment = plate();
    let bulb = |at| Lamp {
        at,
        candela: (1000.0 / (4.0 * PI)) as f32,
        ..LAMP
    };
    let near = |is: f64, should: f64| {
        assert!((is / should - 1.0).abs() < 0.01, "{is} lux, not {should}");
    };
    moment.lights = vec![Light::Lamp(bulb([0.0, 0.0, -2.0]))];
    near(lux_at(&mut scene, &mut moment, [0.0; 2], 19.89), 19.89);
    // One metre beside it, it is further away and falls in at an angle.
    let beside = 79.577 * 2.0 / kino_math::pow(5.0, 1.5);
    near(lux_at(&mut scene, &mut moment, [1.0, 0.0], beside), beside);
    near(lux_at(&mut scene, &mut moment, [0.0, -1.0], beside), beside);
    // Half as far is four times as much, and none is brighter than its own surface.
    moment.lights = vec![Light::Lamp(bulb([0.0, 0.0, -3.0]))];
    near(lux_at(&mut scene, &mut moment, [0.0; 2], 79.58), 79.58);
    let large = Lamp {
        size: 2.0,
        ..bulb([0.0, 0.0, -3.0])
    };
    moment.lights = vec![Light::Lamp(large)];
    near(lux_at(&mut scene, &mut moment, [0.0; 2], 19.89), 19.89);

    // A spot that is 60 degrees wide, and soft from 30 on. Straight ahead it is as bright as it
    // says, and at 22.5 degrees its cosine is where the light has got so much weaker.
    let cone = Cone::new([0.0, 0.0, -1.0], 60.0, 0.5);
    let candela = 1000.0 * cone.candela();
    let spot = Lamp {
        candela: candela as f32,
        cone: Some(cone),
        ..bulb([0.0, 0.0, -2.0])
    };
    moment.lights = vec![Light::Lamp(spot)];
    let middle = candela / 4.0;
    near(lux_at(&mut scene, &mut moment, [0.0; 2], middle), middle);
    let cos = |angle: f64| kino_math::cos(angle.to_radians());
    let x = 2.0 * kino_math::sin(22.5_f64.to_radians()) / cos(22.5);
    let edge = (cos(22.5) - cos(30.0)) / (cos(15.0) - cos(30.0));
    let there = middle * cos(22.5).powi(3) * edge * edge;
    let is = lux_at(&mut scene, &mut moment, [x, 0.0], there);
    // The point is up to half a point of the picture away.
    assert!((is / there - 1.0).abs() < 0.1, "{is} {there}");
    assert_eq!(lux_at(&mut scene, &mut moment, [1.3, 0.0], middle), 0.0);

    // A sun and two lamps together are as much as each alone.
    let sun = Light::Sun {
        toward: [0.0, 0.0, 1.0],
        lux: 10.0,
        color: [1.0; 3],
        size: 0.004_65,
        shadows: true,
    };
    let two = Light::Lamp(bulb([0.0, 0.0, -2.0]));
    moment.lights = vec![sun, two, sun, two];
    near(lux_at(&mut scene, &mut moment, [0.0; 2], 59.8), 59.78);
    // Beyond its reach there is nothing of it.
    let short = |reach| {
        let reach = Some(reach);
        Light::Lamp(Lamp {
            reach,
            ..bulb([0.0, 0.0, -2.0])
        })
    };
    moment.lights = vec![short(1.9)];
    assert_eq!(lux_at(&mut scene, &mut moment, [0.0; 2], 19.89), 0.0);
    moment.lights = vec![short(20.0)];
    near(lux_at(&mut scene, &mut moment, [0.0; 2], 19.89), 19.89);
}

/// Every point only looks at the lights whose bit its cell has, and that must change nothing.
#[test]
fn cells_leave_out_no_light() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.1.put(&scene.0, MeshKey(5), &block([40.0, 0.1, 40.0]));
    let mut dice = Dice(73);
    let mut moment = boxes();
    moment.things[0].mesh = MeshKey(5);
    moment.things[0].place.at = [0.0, -1.0, -15.0];
    for n in 0..60_u32 {
        let mut thing = moment.things[1].clone();
        thing.number = n + 10;
        thing.place.at = [
            dice.between(-8.0, 8.0),
            dice.between(-1.0, 4.0),
            dice.between(-30.0, -2.0),
        ];
        moment.things.push(thing);
    }
    // Weak enough for the lamps to be seen.
    for light in &mut moment.lights {
        if let Light::Sun { lux, .. } | Light::Around { lux, .. } = light {
            *lux /= 300.0;
        }
    }
    let suns = moment.lights.clone();
    for (count, turn) in [(1, 0.0), (33, 0.3), (500, 0.0), (500, -0.7), (500, 2.0)] {
        moment.lights = suns.clone();
        moment.camera.place.turn = kino_math::Quat::about([0.2, 1.0, 0.1], turn)
            .and_then(kino_math::Quat::to_mat3)
            .unwrap();
        for _ in 0..count {
            let toward = [0; 3].map(|_| dice.between(-1.0, 1.0) as f32);
            let cone = dice.between(1.0, 179.0);
            let cone = Cone::new(toward, cone, dice.between(0.0, 1.0));
            let reach = dice.between(0.3, 9.0);
            moment.lights.push(Light::Lamp(Lamp {
                at: [
                    dice.between(-12.0, 12.0),
                    dice.between(-1.0, 6.0),
                    dice.between(-35.0, 4.0),
                ],
                candela: dice.between(10.0, 3000.0) as f32,
                color: [0; 3].map(|_| dice.between(0.0, 1.0) as f32),
                reach: (dice.between(0.0, 1.0) < 0.8).then_some(reach as f32),
                cone: (dice.between(0.0, 1.0) < 0.5).then_some(cone),
                ..LAMP
            }));
        }
        moment.camera.ev = 9.0;
        moment.camera.shift = [0.2, -0.3];
        let (cells, skipped) = scene.draw(&moment);
        assert_eq!(skipped.lights, 0);
        scene.2.in_cells = false;
        let (all, _) = scene.draw(&moment);
        scene.2.in_cells = true;
        assert!(cells == all, "{count} {turn}");
        // It would be the same as well if all of it was white.
        let grey = all.iter().filter(|is| (1..255).contains(&is[0])).count();
        assert!(grey * 3 > all.len(), "{grey}");
        moment.lights = suns.clone();
        // One alone can be where nothing is.
        assert!(count == 1 || scene.draw(&moment).0 != all, "{count} {turn}");
    }
}

/// A hundred in one place are a hundred times as bright, and none is left out.
#[test]
fn there_is_room_for_any_number_of_lights() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene
        .1
        .put(&scene.0, MeshKey(5), &block([20.0, 20.0, 0.05]));
    let mut moment = plate();
    let lamp = Lamp {
        at: [0.0, 0.0, -2.0],
        ..LAMP
    };
    for count in [100, 2000] {
        moment.lights = vec![Light::Lamp(lamp); count];
        let should = 25.0 * count as f64;
        let is = lux_at(&mut scene, &mut moment, [0.0; 2], should);
        assert!((is / should - 1.0).abs() < 0.01, "{is} {should}");
    }
    // Something that is no number is said, and the others stay.
    let wrong = Lamp {
        candela: f32::NAN,
        ..lamp
    };
    moment.lights = vec![Light::Lamp(wrong), Light::Lamp(lamp)];
    moment.camera.ev = 5.0;
    assert_eq!(scene.draw(&moment).1.lights, 1);
}

/// `cargo test -p kino_render --release --lib what_stands_still -- --ignored --nocapture`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn what_stands_still_costs() {
    for (count, lit) in [(0, false), (10_000, false), (10_000, true)] {
        let Some(Scene(gpu, meshes, mut scene, pictures)) = Scene::new() else {
            return;
        };
        let mut moment = boxes();
        let one = moment.things[1].clone();
        let still = (0..count).map(|n| {
            let mut one = one.clone();
            one.number = n + 100;
            one.place.at = [f64::from(n % 100) - 50.0, 0.0, -f64::from(n / 100) - 5.0];
            one
        });
        moment.still = Arc::new(still.collect());
        for light in &mut moment.lights {
            if let Light::Sun { shadows, .. } = light {
                *shadows = lit;
            }
        }
        let mut took = Vec::new();
        for n in 0..60 {
            moment.camera.place.at[0] = f64::from(n) * 0.01;
            let picture = gpu.picture(320, 180, |view| {
                let start = std::time::Instant::now();
                scene.draw(&gpu, view, &moment, &meshes, &pictures);
                took.push(start.elapsed().as_secs_f64() * 1e6);
            });
            pollster::block_on(picture).unwrap();
        }
        took.sort_by(f64::total_cmp);
        println!("{count} still, shadows {lit}: {:.0} µs", took[30]);
    }
}
