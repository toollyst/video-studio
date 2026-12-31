//! A picture beside the middle of what a lens shows is that part of a larger one, whatever is in
//! it.

use std::sync::Arc;

use kino_frame::{
    Behind, Camera, Corners, Fog, Lamp, Light, Moment, Opened, Photo, PictureKey, Place, Surface,
};
use kino_math::{Mat3, cos, sin};

use crate::Skipped;
use crate::scene_pass::Quality;
use crate::tests::around::skies;
use crate::tests::photo::{field, put};
use crate::tests::{Scene, boxes};

const SIZE: u32 = 128;

/// Boxes near and far on a floor, seen from a little above and aside. Some lie outside of the
/// picture.
fn stage() -> Moment {
    let mut moment = boxes();
    let one = moment.things[0].clone();
    let put = |number: u32, at: [f64; 3], size: [f32; 3]| {
        let mut thing = one.clone();
        thing.number = number;
        let [x, y, z] = size;
        let turn = Mat3([[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, z]]);
        thing.place = Place { at, turn };
        thing.surface = Surface {
            base_color: [0.8, 0.5, 0.2],
            ..Surface::default()
        };
        thing
    };
    moment.things = vec![put(0, [0.0, -1.0, -8.0], [60.0, 0.1, 60.0])];
    for n in 1..60 {
        let [x, z] = [f64::from(n % 10) - 4.5, -2.0 - f64::from(n / 10) * 1.7];
        let at = [x * 1.4, 0.3 * sin(f64::from(n)) - 0.5, z];
        moment
            .things
            .push(put(n, at, [0.6, 1.0 + (n % 4) as f32 * 2.5, 0.6]));
    }
    let (s, c) = (sin(0.12), cos(0.12));
    moment.camera.place = Place {
        at: [0.2, 0.7, 1.0],
        turn: Mat3([[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]].map(|a| a.map(|x: f64| x as f32))),
    };
    moment
}

fn fog(moment: &mut Moment) {
    moment.fog = Some(Fog {
        density: 0.1,
        height: 0.0,
        falloff: Some(2.0),
        start: 0.0,
        sun_glow: 0.5,
        ahead: 0.7,
        max: 1.0,
        dims: 0.0,
        color: None,
    });
}

#[test]
fn a_shifted_picture_is_a_part_of_a_larger_one() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    put(&mut scene, PictureKey(1), field);
    scene.2.hides_from = 0;
    type Change = fn(&mut Moment);
    let cases: [(&str, Change); 9] = [
        ("shadows", |_| {}),
        ("shadows of what is only there", |moment| {
            moment.things.truncate(3);
            let places = [[6.0, -5.0, -8.0], [6.0, -4.3, -8.0], [5.5, -4.4, -8.0]];
            let sizes = [[3.0, 0.1, 3.0], [0.3, 0.3, 0.3], [0.1, 2.0, 0.1]];
            for ((thing, at), size) in moment.things.iter_mut().zip(places).zip(sizes) {
                let [x, y, z] = size;
                let turn = Mat3([[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, z]]);
                thing.place = Place { at, turn };
            }
        }),
        ("sky", |moment| {
            let [sky, ..] = skies();
            moment.background = Behind::Sky(Arc::new(sky), 4000.0);
        }),
        ("photo", |moment| {
            moment.background = Behind::Photo(Photo {
                picture: PictureKey(1),
                turn: 30.0,
                lux: 20_000.0,
            });
        }),
        ("fog", fog),
        ("lamps", |moment| {
            moment.lights.clear();
            for n in 0..40 {
                let [x, z] = [f64::from(n % 8) - 3.5, -1.5 - f64::from(n / 8) * 2.0];
                moment.lights.push(Light::Lamp(Lamp {
                    at: [x * 1.5, 0.6, z],
                    candela: 9000.0,
                    color: [1.0, 0.7, 0.4],
                    size: 0.05,
                    blurs: 1.0,
                    aside: [0.0; 3],
                    reach: Some(1.6),
                    cone: None,
                    shadows: n % 9 == 0,
                }));
            }
        }),
        ("corners", |moment| {
            moment.lights.remove(0);
            moment.corners = Corners {
                reach: 1.0,
                amount: 1.0,
            };
        }),
        ("focus", |moment| {
            moment.camera.focus_m = Some(4.0);
            moment.camera.exposure.aperture = 0.05;
        }),
        ("streaks", |moment| {
            let camera = moment.camera;
            let beside = |by: f64| {
                let mut camera = camera;
                camera.place.at[0] += by;
                camera.place.at[2] += by;
                camera.focal_mm *= 1.0 + by;
                camera
            };
            let mut places = vec![None; moment.things.len()];
            for (thing, way) in moment.things.iter().zip(&mut places).skip(1).step_by(2) {
                let ends = [-0.1, 0.1].map(|by| {
                    let mut place = thing.place;
                    place.at[1] += by;
                    place
                });
                *way = Some(ends);
            }
            moment.opened = Some(Opened {
                cameras: [beside(-0.03), beside(0.03)],
                places,
            });
        }),
    ];
    for (name, change) in cases {
        let mut moment = stage();
        change(&mut moment);
        let quality = |size: u32| Quality {
            ways: 2,
            // As many points, whatever the size of the picture is.
            within: 64.0 / f64::from(size),
            shadows: 4096.0 / f64::from(size),
            blur: 32,
            widest: 24.0 / f64::from(size),
            streaks: 16,
            longest: 16.0 / f64::from(size),
            ..Quality::PLAIN
        };
        let small = moment.camera;
        let every = |moment: &mut Moment, to: &dyn Fn(&mut Camera)| {
            to(&mut moment.camera);
            let opened = moment.opened.iter_mut().flat_map(|is| &mut is.cameras);
            opened.for_each(to);
        };
        every(&mut moment, &|camera| camera.sensor_mm = [72.0; 2]);
        scene.2.set_quality(quality(2 * SIZE));
        let (whole, skipped) = scene.draw_at(2 * SIZE, &moment);
        assert_eq!(skipped, Skipped::default(), "{name}");
        // The middle of a quarter lies a quarter of the picture beside the middle.
        let aside = 36.0 / 2.0 / small.focal_mm;
        let mut most_kinds = 0;
        for (right, down) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            every(&mut moment, &|camera| {
                camera.sensor_mm = small.sensor_mm;
                // While it is open another lens would show another part of it.
                let aside = aside * small.focal_mm / camera.focal_mm;
                camera.shift = [
                    aside * f64::from(2 * right - 1),
                    aside * f64::from(1 - 2 * down),
                ];
            });
            scene.2.set_quality(quality(SIZE));
            let (part, _) = scene.draw_at(SIZE, &moment);
            let [right, down] = [right, down].map(|is| is as u32 * SIZE);
            // At the edges nobody knows what lies beside the picture.
            let inside = 26..SIZE - 26;
            // Where what moves is looked for along its way is another one for every point.
            let most = if name == "streaks" { 16 } else { 3 };
            let (mut off, mut kinds) = (0, std::collections::BTreeSet::new());
            for y in inside.clone() {
                for x in inside.clone() {
                    let is = part[(y * SIZE + x) as usize];
                    let was = whole[((y + down) * 2 * SIZE + x + right) as usize];
                    let far = is.iter().zip(&was).map(|(a, b)| a.abs_diff(*b)).max();
                    off += u32::from(far > Some(most));
                    kinds.insert(is);
                }
            }
            let all = inside.len().pow(2);
            most_kinds = most_kinds.max(kinds.len());
            assert!(
                off as usize * 50 < all,
                "{name} {right} {down}: {off} of {all}"
            );
        }
        assert!(most_kinds > 10, "{name}: {most_kinds}");
    }
}
