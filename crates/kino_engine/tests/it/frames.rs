//! Moments made by hand, and whether their pictures are what the numbers say.

use std::f64::consts::PI;

use kino_engine::{
    Behind, Camera, Engine, Exposure, FLICKS_PER_SECOND, Light, Mat3, Mesh, MeshKey, Moment,
    PaintKey, Picture, Place, Quat, Skipped, Surface, Thing, Time, ball, block, plane, sample,
    sample_meshes,
};
use kino_math::{add, color::Space, dot, subtract, unit};

use crate::pictures::{compare, different_points, engine};

const WIDE: f64 = 960.0 / 540.0;
const NONE: Skipped = Skipped {
    hidden: 0,
    not_a_number: 0,
    no_size: 0,
    no_mesh: 0,
    lights: 0,
    camera: false,
    waiting: 0,
    wrong: Vec::new(),
};

#[test]
fn a_moment_becomes_a_picture() {
    let Some(mut engine) = engine() else { return };
    put_sample(&mut engine);
    let moment = sample_at_3();
    let (picture, skipped) = draw(&mut engine, &moment, 960, 540);
    assert_eq!(skipped, NONE);
    let color_at = |at| {
        let [x, y] = moment.camera.point(at, WIDE).unwrap();
        color(&picture, (x * 960.0) as u32, (y * 540.0) as u32)
    };
    let [r, g, b] = color_at([-1.2, 0.7, 0.0]);
    assert!(r > g && r > b, "the box is red: {r} {g} {b}");
    let [r, g, b] = color_at([1.1, 0.8, 0.3]);
    assert!(b > r && b > g, "the ball is blue: {r} {g} {b}");
    let floor = color_at([0.0, 0.0, 3.0]);
    let (least, most) = (floor.iter().min().unwrap(), floor.iter().max().unwrap());
    assert!(most - least <= 8, "the floor is grey: {floor:?}");
    assert_near(color(&picture, 10, 10), [137, 170, 203], "the background");
    compare("sample", &picture, 100);
}

#[test]
fn one_metre_ten_metres_away_is_as_wide_as_the_lens_says() {
    let Some(mut engine) = engine() else { return };
    engine.put_mesh(MeshKey(1), &plane([1.0, 1.0]));
    let upright = turned([1.0, 0.0, 0.0], PI / 2.0);
    let moment = Moment {
        things: vec![thing(1, [0.0, 0.0, -10.0], upright, [1.0, 1.0, 1.0])],
        lights: around(100_000.0),
        ..Moment::default()
    };
    let (picture, _) = draw(&mut engine, &moment, 960, 540);
    let lit = (0..960).filter(|x| color(&picture, *x, 270) != [0, 0, 0]);
    let lit = lit.count() as f64;
    assert!((lit - 93.3).abs() <= 1.0, "{lit}");
}

/// A grey plate that takes back 18 % of the light, in just the light for an exposure value, is the
/// grey in the middle, by day and by night. One stop more is twice the light.
#[test]
fn a_grey_plate_is_as_grey_as_the_exposure_says() {
    let Some(mut engine) = engine() else { return };
    engine.put_mesh(MeshKey(1), &plane([40.0, 40.0]));
    let upright = turned([1.0, 0.0, 0.0], PI / 2.0);
    let grey = |engine: &mut Engine, lux_at: f64, camera: Camera| {
        // What is white sends 1.2 cd/m² for the value 0, and a plate a part of the light by π.
        let lux = PI * 1.2 * lux_at.exp2();
        let moment = Moment {
            things: vec![thing(1, [0.0, 0.0, -10.0], upright, [0.18; 3])],
            lights: around(lux as f32),
            camera,
            ..Moment::default()
        };
        color(&draw(engine, &moment, 64, 36).0, 32, 18)
    };
    for ev in [-3.0, 2.0, 6.5, 10.0, 15.0, 18.0] {
        let scene = Camera::default().exposed(ev, 24.0);
        assert_near(grey(&mut engine, ev, scene), [118; 3], "as its scene says");
    }
    // Each of these takes twice the light or half of it, and the plate in that light stays grey.
    let own = Exposure {
        aperture: 2.0,
        shutter: 180.0,
        iso: 100.0,
        keep: false,
        ..Exposure::default()
    };
    let base = own.ev100(24.0);
    let root = std::f64::consts::SQRT_2;
    for (exposure, stops) in [
        (own, 0.0),
        (
            Exposure {
                aperture: 2.0 * root,
                ..own
            },
            1.0,
        ),
        (
            Exposure {
                shutter: 90.0,
                ..own
            },
            1.0,
        ),
        (
            Exposure {
                shutter: 360.0,
                ..own
            },
            -1.0,
        ),
        (Exposure { iso: 200.0, ..own }, -1.0),
        (Exposure { filter: 3.0, ..own }, 3.0),
        (
            Exposure {
                brighter: 2.0,
                ..own
            },
            -2.0,
        ),
    ] {
        let camera = Camera {
            exposure,
            ..Camera::default()
        };
        let camera = camera.exposed(15.0, 24.0);
        assert!((camera.ev - base - stops).abs() < 1e-9, "{exposure:?}");
        let is = grey(&mut engine, base + stops, camera);
        assert_near(is, [118; 3], &format!("{exposure:?}"));
    }
}

/// However the picture is cut out of the sensor, a plate that is measured in it is as wide as it is.
#[test]
fn every_sensor_and_ratio_shows_what_the_lens_sees() {
    let Some(mut engine) = engine() else { return };
    let sensors = [[36.0, 24.0], [36.0, 20.25], [27.99, 19.22], [36.7, 25.54]];
    let sizes = [[1920, 1080], [1920, 804], [1080, 1080], [1080, 1920]];
    for (n, (sensor_mm, lens)) in sensors
        .into_iter()
        .zip([18.0, 35.0, 85.0, 50.0])
        .enumerate()
    {
        for (m, [wide, high]) in sizes.into_iter().enumerate() {
            let aspect = f64::from(wide) / f64::from(high);
            let used = f64::min(sensor_mm[0], sensor_mm[1] * aspect);
            // It takes nine tenths of the width, ten metres ahead.
            let plate = 0.9 * 10.0 * used / lens;
            let key = MeshKey(100 + (n * 4 + m) as u64);
            engine.put_mesh(key, &plane([plate as f32, 1.0]));
            let upright = turned([1.0, 0.0, 0.0], PI / 2.0);
            let camera = Camera {
                sensor_mm,
                focal_mm: lens,
                ..Camera::default()
            };
            let moment = Moment {
                camera,
                things: vec![thing(key.0, [0.0, 0.0, -10.0], upright, [1.0; 3])],
                lights: around(100_000.0),
                ..Moment::default()
            };
            let (picture, _) = draw(&mut engine, &moment, wide, high);
            let lit = (0..wide).filter(|x| color(&picture, *x, high / 2) != [0, 0, 0]);
            let part = lit.count() as f64 / f64::from(wide);
            let half = |x: f64| kino_math::atan(x).to_degrees();
            let is = 2.0 * half(plate / part / 20.0);
            let formula = camera.angles(aspect)[0].to_degrees();
            assert!((formula - 2.0 * half(used / lens / 2.0)).abs() < 1e-9);
            assert!((is - formula).abs() < 0.05, "{n} {m}: {is}, not {formula}");
        }
    }
}

#[test]
fn light_is_as_bright_as_calculated() {
    let Some(mut engine) = engine() else { return };
    let checked = check_light(&mut engine, [1.0, 1.0, 1.0], 20);
    assert_eq!(checked, 20);
}

#[test]
fn light_is_right_on_mirrored_and_squashed_things_too() {
    let Some(mut engine) = engine() else { return };
    for size in [[-1.0, 1.0, 1.0], [1.0, 3.0, 0.5]] {
        assert_eq!(check_light(&mut engine, size, 5), 5);
    }
}

#[test]
fn the_order_of_things_does_not_change_the_picture() {
    let Some(mut engine) = engine() else { return };
    put_sample(&mut engine);
    let mut dice = Dice(7);
    let mut moment = sample_at_3();
    for number in 10..38 {
        let key = 2 + number % 2;
        let at = [dice.between(-2.0, 2.0), dice.between(0.0, 2.0), 0.0];
        let turn = turned([0.3, 1.0, 0.1], dice.between(0.0, 6.0));
        moment
            .things
            .push(thing(key.into(), at, turn, dice.color()));
        moment.things.last_mut().unwrap().number = number;
    }
    // Exactly where the floor is.
    moment.things.push(Thing {
        number: 99,
        surface: matte([0.0, 1.0, 0.0]),
        ..moment.things[0].clone()
    });
    let (first, _) = draw(&mut engine, &moment, 480, 270);
    for _ in 0..100 {
        for i in (1..moment.things.len()).rev() {
            moment.things.swap(i, dice.below(i as u64 + 1) as usize);
        }
        assert!(draw(&mut engine, &moment, 480, 270).0 == first);
    }
}

#[test]
fn what_is_nearer_covers_what_is_behind() {
    let Some(mut engine) = engine() else { return };
    engine.put_mesh(MeshKey(1), &block([1.0, 1.0, 1.0]));
    for (red, blue) in [(1, 2), (2, 1)] {
        let mut near = thing(1, [0.0, 0.0, -4.0], Mat3::IDENTITY, [1.0, 0.0, 0.0]);
        let mut far = thing(1, [0.0, 0.0, -6.0], Mat3::IDENTITY, [0.0, 0.0, 1.0]);
        (near.number, far.number) = (red, blue);
        let moment = Moment {
            things: vec![near, far],
            lights: around(100_000.0),
            ..Moment::default()
        };
        let [r, g, b] = color(&draw(&mut engine, &moment, 64, 36).0, 32, 18);
        assert!(r > 100 && g == 0 && b == 0, "{r} {g} {b}");
    }
}

#[test]
fn far_from_the_origin_nothing_shakes() {
    let Some(mut engine) = engine() else { return };
    put_sample(&mut engine);
    let mut moment = sample_at_3();
    let (here, _) = draw(&mut engine, &moment, 960, 540);
    let places = moment.things.iter_mut().map(|thing| &mut thing.place);
    for place in places.chain([&mut moment.camera.place]) {
        place.at = add(place.at, [50_000.0, 0.0, 50_000.0]);
    }
    let (there, _) = draw(&mut engine, &moment, 960, 540);
    // What a sun sees moves by whole points from the middle of the world, so the edges of the
    // shadows are a part of a point somewhere else there. Everything else is the same.
    let edges = different_points(&here, &there);
    assert!(edges < 3600, "{edges}");
    let mut without = sample_at_3();
    for light in moment.lights.iter_mut().chain(&mut without.lights) {
        if let Light::Sun { shadows, .. } = light {
            *shadows = false;
        }
    }
    let (here, _) = draw(&mut engine, &without, 960, 540);
    let (there, _) = draw(&mut engine, &moment, 960, 540);
    assert_eq!(different_points(&here, &there), 0);
}

#[test]
fn a_shape_goes_onto_the_card_once() {
    let Some(mut engine) = engine() else { return };
    let mesh = block([1.0, 1.0, 1.0]);
    assert!(engine.put_mesh(MeshKey(1), &mesh));
    assert!(!engine.put_mesh(MeshKey(1), &mesh));
}

#[test]
fn bad_values_are_left_out_and_counted() {
    let Some(mut engine) = engine() else { return };
    put_sample(&mut engine);
    engine.put_mesh(MeshKey(4), &Mesh::default());
    let (before, _) = draw(&mut engine, &sample_at_3(), 960, 540);
    let mut dice = Dice(2);
    for round in 0..1000 {
        let (mut moment, mut expected) = bad_moment(&mut dice);
        if round % 10 == 0 {
            break_camera(&mut moment.camera, round / 10);
            expected = Skipped {
                camera: true,
                ..NONE
            };
        }
        let (picture, skipped) = draw(&mut engine, &moment, 64, 36);
        assert_eq!(skipped, expected, "{moment:?}");
        assert_eq!(picture.rgba.len(), 64 * 36 * 4);
        if round % 10 == 0 {
            let background = if matches!(moment.background, Behind::Light(color) if color[1].is_nan())
            {
                [0; 3]
            } else {
                [137, 170, 203]
            };
            for i in 0..64 * 36 {
                assert_near(color(&picture, i % 64, i / 64), background, "no camera");
            }
        }
    }
    let (after, _) = draw(&mut engine, &sample_at_3(), 960, 540);
    assert!(before == after);
}

/// The sample with up to twelve more things and four more lights, most of them with something
/// wrong, and what has to be left out of it.
fn bad_moment(dice: &mut Dice) -> (Moment, Skipped) {
    let (mut moment, mut skipped) = (sample_at_3(), NONE);
    let wrong = |dice: &mut Dice| {
        [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300][dice.below(4) as usize]
    };
    for number in 0..dice.below(13) {
        let at = [0; 3].map(|_| dice.between(-3.0, 3.0));
        let turn = turned([1.0, 2.0, 3.0], dice.between(0.0, 6.0));
        let mut thing = thing(1 + dice.below(3), at, turn, dice.color());
        thing.number = 100 + number as u32;
        let (i, j) = (dice.below(3) as usize, dice.below(3) as usize);
        let [hidden, broken, flat, empty, unknown, odd] = [0; 6].map(|_| dice.below(5) == 0);
        if odd {
            // Allowed: it is only very far away, very long and very thin.
            thing.place.at[i] = 1e17;
            thing.place.turn = Mat3([[1e17, 0.0, 0.0], [0.0, 1e-30, 0.0], [0.0, 0.0, -1.0]]);
        }
        if flat {
            // As flat as a photo it is seen, and as thin as a line it is not.
            thing.place.turn.0[i] = [0.0; 3];
            thing.place.turn.0[j] = [0.0; 3];
        }
        if broken {
            match dice.below(3) {
                0 => thing.place.at[i] = wrong(dice),
                1 => thing.place.turn.0[i][j] = wrong(dice) as f32,
                _ => thing.surface.base_color[i] = wrong(dice) as f32,
            }
        }
        if empty || unknown {
            thing.mesh = MeshKey(if empty { 4 } else { 77 });
        }
        thing.seen = !hidden;
        if hidden {
            skipped.hidden += 1;
        } else if broken {
            skipped.not_a_number += 1;
        } else if (flat && i != j) || empty {
            skipped.no_size += 1;
        } else if unknown {
            skipped.no_mesh += 1;
        }
        moment.things.push(thing);
    }
    for _ in 0..dice.below(5) {
        moment.lights.push(match dice.below(4) {
            0 => sun([0.0; 3], 100.0),
            1 => sun([wrong(dice) as f32, 1.0, 0.0], 100.0),
            2 => around(wrong(dice) as f32)[0],
            _ => {
                // There can be as many as one likes.
                moment.lights.push(sun([0.0, 1.0, 0.0], 100.0));
                continue;
            }
        });
        skipped.lights += 1;
    }
    if dice.below(2) == 0 {
        moment.lights.reverse();
    }
    if dice.below(4) == 0 {
        moment.background = Behind::Light([0.1, f32::NAN, 0.1]);
    }
    (moment, skipped)
}

fn break_camera(camera: &mut Camera, way: usize) {
    match way % 8 {
        0 => camera.place.at[0] = f64::NAN,
        1 => camera.place.turn = Mat3([[0.0; 3]; 3]),
        2 => camera.focal_mm = 0.0,
        3 => camera.sensor_mm[0] = -36.0,
        4 => camera.near = 0.0,
        5 => camera.near = f64::INFINITY,
        6 => camera.focal_mm = 1e300,
        _ => camera.place.turn.0[2][1] = f32::NAN,
    }
}

/// Draws a ball of radius 1 with this size on its three axes, and compares `wanted` points
/// of it with what comes out when the same is calculated here. Gives how many it compared.
fn check_light(engine: &mut Engine, size: [f64; 3], wanted: usize) -> usize {
    let (albedo, toward) = ([0.6, 0.35, 0.15], [0.4, 0.7, 0.5]);
    let (sun_lux, sun_color) = (90_000.0, [1.0, 0.8, 0.55]);
    let (around_lux, around_color) = (12_000.0, [0.7, 0.9, 1.0]);
    engine.put_mesh(MeshKey(1), &ball(1.0, 256, 128));
    let [w, h, d] = size.map(|x| x as f32);
    let turn = Mat3([[w, 0.0, 0.0], [0.0, h, 0.0], [0.0, 0.0, d]]);
    let at = [0.3, -0.2, -7.0];
    let moment = Moment {
        things: vec![thing(1, at, turn, albedo.map(|x| x as f32))],
        lights: vec![
            Light::Sun {
                toward: toward.map(|x| x as f32),
                lux: sun_lux as f32,
                color: sun_color.map(|x| x as f32),
                size: 0.004_65,
                shadows: false,
            },
            Light::Around {
                lux: around_lux as f32,
                color: around_color.map(|x| x as f32),
            },
        ],
        ..Moment::default()
    };
    let (picture, skipped) = draw(engine, &moment, 960, 540);
    assert_eq!(skipped, NONE);

    let (mut dice, mut checked) = (Dice(5), 0);
    for _ in 0..100_000 {
        if checked == wanted {
            break;
        }
        let (x, y) = (dice.below(960) as u32, dice.below(540) as u32);
        let middle = [(f64::from(x) + 0.5) / 960.0, (f64::from(y) + 0.5) / 540.0];
        let (_, ray) = moment.camera.ray(middle, WIDE).unwrap();
        // Where the ray meets the ball, in the space in which it is round.
        let shrink = |v: [f64; 3]| [v[0] / size[0], v[1] / size[1], v[2] / size[2]];
        let (from, way) = (shrink(subtract([0.0; 3], at)), shrink(ray));
        let (a, b, c) = (dot(way, way), dot(from, way), dot(from, from) - 1.0);
        let inside = b * b - a * c;
        if inside < 0.0 {
            continue;
        }
        let far = (-b - inside.sqrt()) / a;
        let normal = unit(shrink(add(from, way.map(|x| x * far)))).unwrap();
        let cos = dot(normal, unit(toward).unwrap());
        // Not at the edge, and only where the sun gets to.
        if cos < 0.05 || dot(normal, ray) > -0.3 {
            continue;
        }
        let expected = [0, 1, 2].map(|i| {
            let light = sun_lux * sun_color[i] * cos + around_lux * around_color[i];
            albedo[i] / PI * light / (1.2 * 32768.0)
        });
        let expected = Space::Srgb.from_acescg(expected);
        let expected = expected.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
        assert_near(color(&picture, x, y), expected, &format!("at {x}, {y}"));
        checked += 1;
    }
    checked
}

fn sample_at_3() -> Moment {
    sample(Time::from_flicks(3 * FLICKS_PER_SECOND))
}

fn put_sample(engine: &mut Engine) {
    for (key, mesh) in sample_meshes() {
        assert!(engine.put_mesh(key, &mesh));
    }
}

fn draw(engine: &mut Engine, moment: &Moment, width: u32, height: u32) -> (Picture, Skipped) {
    pollster::block_on(engine.picture_of(moment, width, height)).unwrap()
}

fn thing(mesh: u64, at: [f64; 3], turn: Mat3, color: [f32; 3]) -> Thing {
    Thing {
        number: 0,
        mesh: MeshKey(mesh),
        place: Place { at, turn },
        surface: matte(color),
        maps: None,
        paint: PaintKey::default(),
        seen: true,
        shadow: true,
    }
}

/// What sends the same back to everywhere, so that it is easy to calculate.
pub fn matte(base_color: [f32; 3]) -> Surface {
    Surface {
        base_color,
        specular_weight: 0.0,
        ..Surface::default()
    }
}

fn turned(axis: [f64; 3], angle: f64) -> Mat3 {
    Quat::about(axis, angle).unwrap().to_mat3().unwrap()
}

fn sun(toward: [f32; 3], lux: f32) -> Light {
    Light::Sun {
        toward,
        lux,
        color: [1.0; 3],
        size: 0.004_65,
        shadows: true,
    }
}

fn around(lux: f32) -> Vec<Light> {
    vec![Light::Around {
        lux,
        color: [1.0; 3],
    }]
}

fn color(picture: &Picture, x: u32, y: u32) -> [u8; 3] {
    let i = (y * picture.width + x) as usize * 4;
    [picture.rgba[i], picture.rgba[i + 1], picture.rgba[i + 2]]
}

fn assert_near(is: [u8; 3], expected: [u8; 3], what: &str) {
    let near = is.iter().zip(&expected).all(|(a, b)| a.abs_diff(*b) <= 1);
    assert!(near, "{what}: {is:?}, expected {expected:?}");
}

/// Random numbers that are the same in every run (SplitMix64).
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }

    fn below(&mut self, end: u64) -> u64 {
        self.next() % end
    }

    fn between(&mut self, from: f64, to: f64) -> f64 {
        from + (to - from) * (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn color(&mut self) -> [f32; 3] {
        [0; 3].map(|_| self.between(0.0, 1.0) as f32)
    }
}
