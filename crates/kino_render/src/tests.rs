use std::cell::Cell;
use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::task::{Context, Poll, Wake, Waker};

use kino_frame::{Behind, Camera, Light, MeshKey, Moment, PaintKey, Place, Surface, Thing};
use kino_gpu::{Gpu, Picture, wgpu};
use kino_math::Mat3;
use kino_mesh::block;
use kino_shade::{LIGHT, Paint};

use crate::by_hand::{Dice, Is, Known, UP, is_white, white, wrong_paints};
use crate::{Meshes, ScenePass, Skipped, WrongPaint};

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
    let rest = include_str!("scene_pass.wgsl");
    let program = Paint::default().programs(LIGHT, rest).unwrap().whole
        + "struct Case { n: vec4f, v: vec4f, l: vec4f }
        @group(0) @binding(3) var<storage, read> cases: array<Case>;
        @group(0) @binding(4) var<storage, read_write> sent: array<vec4f>;
        @compute @workgroup_size(1) fn all(@builtin(global_invocation_id) id: vec3u) {
            let one = cases[id.x];
            let s = kino_own(kino_rows[id.x], vec3f());
            sent[id.x] = vec4f(kino_light(s, one.n.xyz, one.v.xyz, one.l.xyz, vec3f(one.v.w),
                vec3f(one.l.w), vec2f()), 1.0);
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
    let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
    let bindings = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            entry(1, rows.as_entire_binding()),
            entry(2, wgpu::BindingResource::TextureView(&table)),
            entry(3, there.as_entire_binding()),
            entry(4, sent.as_entire_binding()),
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
fn boxes() -> Moment {
    let thing = |number| Thing {
        number,
        mesh: MeshKey(1),
        place: Place {
            at: [1.3 * (f64::from(number) - 1.0), 0.0, -4.0],
            turn: Mat3::IDENTITY,
        },
        surface: Surface::default(),
        paint: PaintKey::default(),
        seen: true,
    };
    Moment {
        camera: Camera::default(),
        background: Behind::Light([0.0, 0.0, 1.0]),
        things: [0, 1, 2].map(thing).into(),
        lights: vec![
            Light::Sun {
                toward: [0.3, 0.4, 0.8],
                lux: 60_000.0,
                color: [1.0; 3],
            },
            Light::Around {
                lux: 30_000.0,
                color: [1.0; 3],
            },
        ],
        ..Moment::default()
    }
}

struct Scene(Gpu, Meshes, ScenePass);

const SIZE: u32 = 128;

impl Scene {
    fn new() -> Option<Self> {
        let gpu = gpu()?;
        let mut meshes = Meshes::default();
        meshes.put(&gpu, MeshKey(1), &block([0.7; 3]));
        let scene = ScenePass::new(&gpu, Picture::FORMAT);
        Some(Self(gpu, meshes, scene))
    }

    fn put(&self, key: u64, name: &str, text: &str) -> PaintKey {
        let (name, text) = (name.into(), text.into());
        let paint = Paint { name, text };
        assert!(self.2.put_paint(&self.0, PaintKey(key), &paint));
        PaintKey(key)
    }

    fn draw(&mut self, moment: &Moment) -> (Vec<[u8; 4]>, Skipped) {
        let Self(gpu, meshes, scene) = self;
        let mut skipped = Skipped::default();
        let picture = gpu.picture(SIZE, SIZE, |view| {
            skipped = scene.draw(gpu, view, moment, meshes);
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

#[test]
fn numbers_make_no_new_shaders() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut moment = boxes();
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
