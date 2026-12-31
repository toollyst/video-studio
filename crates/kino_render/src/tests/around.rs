//! The light of a sky on surfaces, next to what comes out when all ways are added up by hand.

use std::f64::consts::PI;
use std::sync::Arc;

use kino_frame::{Behind, Moment, Place, Sky, SkySun, Surface};
use kino_math::{Mat3, add, atan2, cos, cross, exp, log2, sin, sqrt, unit};

use crate::Skipped;
use crate::tests::{Scene, boxes};

const SIZE: u32 = 128;

fn scale(a: [f64; 3], by: f64) -> [f64; 3] {
    a.map(|x| x * by)
}

/// How far below the horizon the ground begins in these.
const DIP: f64 = 0.0056;

/// A sky with the sun so high, and light by the sine of the height of a way and the cosine
/// between that and the sun.
fn sky(sun: f64, light: impl Fn(f64, f64) -> f64) -> Sky {
    let (y, flat) = (sin(sun.to_radians()), cos(sun.to_radians()));
    let table = (0..Sky::ABOVE + Sky::BELOW).flat_map(|row| {
        let [high, wide] = Sky::high(row, DIP);
        let light = &light;
        (0..Sky::WIDE).map(move |at| {
            let angle = high * y + wide * flat * cos(Sky::turn(at));
            [light(high, angle) as f32; 3]
        })
    });
    let sun = SkySun {
        // Neither along an axis nor between two.
        toward: [flat * 0.8, y, flat * 0.6].map(|x| x as f32),
        // Nobody should find any of this on a surface.
        disc: [1e6; 3],
        radius: 0.004_65,
        table: table.collect(),
    };
    Sky {
        suns: vec![sun],
        stars: Mat3::IDENTITY,
        starlight: 1.0,
        clear: 1.0,
        dip: DIP as f32,
    }
}

/// How haze scatters light, by the cosine of how far it turns: 45 straight on, 0.06 back.
fn haze(cos: f64) -> f64 {
    let rest = 1.64 - 1.6 * cos;
    0.36 / (rest * sqrt(rest))
}

/// Like a noon, an evening and a gray day.
pub(crate) fn skies() -> [Sky; 3] {
    [
        sky(70.0, |high, angle| match high < 0.0 {
            true => 0.4,
            false => 0.3 + 0.7 * (1.0 - high) * (1.0 - high) + 0.1 * haze(angle),
        }),
        sky(3.0, |high, angle| match high < 0.0 {
            true => 0.05,
            false => 0.02 + 0.2 * exp(-high * 8.0) + 0.5 * haze(angle),
        }),
        sky(40.0, |high, _| match high < 0.0 {
            true => 0.2,
            false => (1.0 + 2.0 * high) / 3.0,
        }),
    ]
}

/// What the table says about a way, as the shader reads it.
fn light(sky: &Sky, [x, y, z]: [f64; 3]) -> f64 {
    let [sx, _, sz] = sky.suns[0].toward.map(f64::from);
    let turn = atan2(x * sz - z * sx, x * sx + z * sz).abs();
    let high = atan2(y, sqrt(x * x + z * z));
    let across = sqrt(turn / PI) * (Sky::WIDE - 1) as f64;
    let quarter = PI / 2.0;
    let (first, up, rows) = if high >= 0.0 {
        (0, sqrt(high / quarter), Sky::ABOVE)
    } else {
        let below = ((-high - DIP) / (quarter - DIP)).max(0.0);
        (Sky::ABOVE, sqrt(below), Sky::BELOW)
    };
    let down = up.min(1.0) * (rows - 1) as f64;
    let (row, at) = (
        (down as usize).min(rows - 2),
        (across as usize).min(Sky::WIDE - 2),
    );
    let (g, f) = (down - row as f64, across - at as f64);
    let there =
        |row: usize, at: usize| f64::from(sky.suns[0].table[(first + row) * Sky::WIDE + at][0]);
    let mix = |a: f64, b: f64, part: f64| a + (b - a) * part;
    let line = |row| mix(there(row, at), there(row, at + 1), f);
    mix(line(row), line(row + 1), g)
}

/// Something in front of the camera that faces it, in the light of that sky alone.
fn plate(sky: &Arc<Sky>, faces: [f64; 3], surface: Surface) -> Moment {
    let mut moment = plate_alone(faces, surface);
    moment.background = Behind::Sky(Arc::clone(sky), 1.0);
    moment
}

/// The same without any light.
pub(crate) fn plate_alone(faces: [f64; 3], surface: Surface) -> Moment {
    let mut moment = boxes();
    let other = if faces[1].abs() > 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let right = unit(cross(other, faces)).unwrap();
    let axes = [right, cross(faces, right), faces];
    moment.things.truncate(1);
    moment.things[0].place.at = [0.0; 3];
    moment.things[0].surface = surface;
    let turn = Mat3(axes.map(|axis| axis.map(|x| x as f32)));
    moment.things[0].place.turn = turn;
    moment.camera.place = Place {
        at: scale(faces, 6.0),
        turn,
    };
    moment.lights.clear();
    moment
}

/// What is sent to the camera from the middle of the picture, in cd/m².
pub(crate) fn sent(scene: &mut Scene, moment: &mut Moment, about: f64) -> f64 {
    moment.camera.ev = log2(about / 0.4 / 1.2);
    let (picture, skipped) = scene.draw_at(SIZE, moment);
    assert_eq!(skipped, Skipped::default());
    let middle = (SIZE * SIZE / 2 + SIZE / 2) as usize;
    f64::from(picture[middle][0]) / 255.0 * moment.camera.white()
}

pub(crate) fn matte() -> Surface {
    Surface {
        base_color: [1.0; 3],
        specular_weight: 0.0,
        diffuse_roughness: 0.0,
        ..Surface::default()
    }
}

pub(crate) fn metal(roughness: f32) -> Surface {
    Surface {
        base_color: [1.0; 3],
        metalness: 1.0,
        roughness,
        ..Surface::default()
    }
}

/// Ways spread evenly over everything.
pub(crate) fn ways(count: u32) -> impl Iterator<Item = [f64; 3]> {
    (0..count).map(move |n| {
        let y = (f64::from(n) + 0.5) / f64::from(count) * 2.0 - 1.0;
        let (flat, turn) = (sqrt(1.0 - y * y), f64::from(n) * 2.399_963_229_728_653);
        [flat * cos(turn), y, flat * sin(turn)]
    })
}

/// The mean of what comes from the ways that `spread` finds for two numbers from 0 to 1, each
/// with how much it counts. They are around `n`, with their first number along it.
pub(crate) fn mean(
    light: impl Fn([f64; 3]) -> f64,
    n: [f64; 3],
    spread: impl Fn(f64) -> (f64, f64),
) -> f64 {
    let other = if n[1].abs() > 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let x = unit(cross(other, n)).unwrap();
    let y = cross(n, x);
    let (mut all, mut weights) = (0.0, 0.0);
    for i in 0..200 {
        let (along, weight) = spread((f64::from(i) + 0.5) / 200.0);
        if weight <= 0.0 {
            continue;
        }
        let flat = sqrt((1.0 - along * along).max(0.0));
        for k in 0..200 {
            let turn = (f64::from(k) + 0.5) / 200.0 * 2.0 * PI;
            let side = add(scale(x, flat * cos(turn)), scale(y, flat * sin(turn)));
            all += weight * light(add(side, scale(n, along)));
            weights += weight;
        }
    }
    all / weights
}

#[test]
fn under_a_white_sky_everything_white_is_white() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let white = Arc::new(sky(30.0, |_, _| 1.0));
    for n in ways(12) {
        for surface in [matte(), metal(0.0), metal(0.3), metal(1.0)] {
            let is = sent(&mut scene, &mut plate(&white, n, surface), 1.0);
            assert!((is - 1.0).abs() < 0.01, "{n:?} {is} {surface:?}");
        }
    }
}

/// By how much each is next to what it should be, at most: as a part of that, and as a part of
/// what the brightest one should be.
pub(crate) fn off(all: &[[f64; 2]]) -> [f64; 2] {
    let most = |of: &dyn Fn(&[f64; 2]) -> f64| all.iter().map(of).fold(0.0, f64::max);
    let brightest = most(&|[_, wanted]| *wanted);
    [
        most(&|[is, wanted]| (is / wanted - 1.0).abs()),
        most(&|[is, wanted]| (is - wanted).abs() / brightest),
    ]
}

/// A picture says it to one part in a hundred.
#[test]
fn what_is_matte_adds_up_all_ways() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    for (sky, allowed) in skies().into_iter().zip([0.02; 3]) {
        let sky = Arc::new(sky);
        let all = ways(20).map(|n| {
            let wanted = mean(|way| light(&sky, way), n, |part| (sqrt(1.0 - part), 1.0));
            [
                sent(&mut scene, &mut plate(&sky, n, matte()), wanted),
                wanted,
            ]
        });
        let [each, of_all] = off(&all.collect::<Vec<_>>());
        println!("{each:.3} {of_all:.3}");
        assert!(each < allowed && of_all < 0.02, "{each} {of_all}");
    }
}

/// There are a few to look into, and what is between two of them is mixed. Next to the sun at
/// evening, where light falls to a hundredth within a hand's width, that is seen most.
#[test]
fn a_rough_mirror_blurs_the_sky() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    for (sky, allowed) in skies().into_iter().zip([0.07, 0.2, 0.05]) {
        let sky = Arc::new(sky);
        for roughness in [0.1, 0.25, 0.4, 0.5, 0.6, 0.75, 0.9, 1.0] {
            let a = roughness * roughness;
            // Of what is there, and between two of that.
            let part = if roughness * 4.0 % 1.0 == 0.0 {
                0.03
            } else {
                0.08
            };
            let all = ways(12).map(|n| {
                // Straight on, with GGX and what one side of a surface hides of the other.
                let wanted = mean(
                    |way| light(&sky, way),
                    n,
                    |part| {
                        let two = (1.0 - part) / (1.0 + (a * a - 1.0) * part);
                        let nl = 2.0 * two - 1.0;
                        let hidden = nl + sqrt(a * a + (1.0 - a * a) * nl * nl);
                        (nl, if nl > 0.0 { nl / hidden } else { 0.0 })
                    },
                );
                let surface = metal(roughness as f32);
                [
                    sent(&mut scene, &mut plate(&sky, n, surface), wanted),
                    wanted,
                ]
            });
            let [each, of_all] = off(&all.collect::<Vec<_>>());
            println!("{roughness}: {each:.3} {of_all:.3}");
            assert!(
                each < allowed && of_all < part,
                "{roughness}: {each} {of_all}"
            );
        }
    }
}

/// How long a new sky takes, once all is there to make it with.
#[test]
#[ignore = "takes the time"]
#[allow(clippy::disallowed_methods)]
fn a_new_sky_costs() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut times = Vec::new();
    for n in 0..12 {
        let sky = Arc::new(skies()[n % 3].clone());
        let mut moment = plate(&sky, [0.0, 0.0, 1.0], matte());
        for new in [true, false] {
            let begin = std::time::Instant::now();
            sent(&mut scene, &mut moment, 1.0);
            times.push((new, begin.elapsed().as_secs_f64() * 1e3));
        }
    }
    let mut news: Vec<_> = times.iter().filter(|one| one.0).map(|one| one.1).collect();
    news.sort_by(f64::total_cmp);
    println!("MS {:.0} of {news:.0?}", news[news.len() / 2]);
}
