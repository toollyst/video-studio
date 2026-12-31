//! How much a fog hides, next to what comes out when all of a way is added up piece by piece.

use std::f64::consts::PI;
use std::sync::Arc;

use kino_frame::{Behind, Fog, Light, Moment, Surface};
use kino_math::{Mat3, cos, exp, pow, sin, sqrt};

use crate::Skipped;
use crate::tests::Scene;
use crate::tests::around::{matte, metal, plate_alone, sent, skies};

const SIZE: u32 = 16;
const FOG: Fog = Fog {
    density: 0.1,
    height: 1.0,
    falloff: Some(3.0),
    start: 0.0,
    sun_glow: 0.5,
    ahead: 0.7,
    max: 1.0,
    dims: 0.0,
    color: Some([1.0; 3]),
};

/// Something black that is `far` away from a camera at this height, which looks up by so many
/// degrees. With 0 there is nothing. Then the way of one point of the picture: how much it goes up
/// on each metre, and how long it is.
fn stage(high: f64, up: f64, far: f64) -> (Moment, f64, f64) {
    let black = Surface {
        base_color: [0.0; 3],
        specular_weight: 0.0,
        ..Surface::default()
    };
    let mut moment = plate_alone([0.0, 0.0, 1.0], black);
    let (s, c) = (sin(up.to_radians()), cos(up.to_radians()));
    let axes = [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]];
    let place = &mut moment.camera.place;
    place.at = [0.0, high, 0.0];
    place.turn = Mat3(axes.map(|axis| axis.map(|x| x as f32)));
    let turn = place.turn;
    // Its front is 0.35 from its middle, which is not deep.
    let (wide, deep) = (far * 4.0, far * 0.001);
    let scale = [wide, wide, deep];
    let thing = &mut moment.things[0].place;
    thing.turn = Mat3([0, 1, 2].map(|at| turn.0[at].map(|x| x * scale[at] as f32)));
    let middle = far + 0.35 * deep;
    thing.at = [0.0, high + s * middle, -c * middle];
    if far == 0.0 {
        moment.things.clear();
    }
    moment.camera.ev = moment.ev;
    // The point right below and beside the middle.
    let aside = 1.0 / f64::from(SIZE);
    let [sx, sy] = moment.camera.scale(1.0);
    let (x, y) = (aside / sx, -aside / sy);
    let long = sqrt(1.0 + x * x + y * y);
    (moment, (s + c * y) / long, far * long)
}

/// All of the fog on a way, in many small pieces.
fn added_up(fog: &Fog, high: f64, up: f64, long: f64) -> f64 {
    const PIECES: u32 = 200_000;
    let step = (long - fog.start).max(0.0) / f64::from(PIECES);
    let less = |at: u32| {
        let above = high + up * (fog.start + (f64::from(at) + 0.5) * step) - fog.height;
        fog.falloff
            .map_or(1.0, |half| pow(0.5, above.max(0.0) / half))
    };
    (0..PIECES).map(less).sum::<f64>() * step * fog.density
}

fn middle(scene: &mut Scene, moment: &Moment) -> [u8; 4] {
    let (picture, skipped) = scene.draw_at(SIZE, moment);
    assert_eq!(skipped, Skipped::default());
    picture[(SIZE * SIZE / 2 + SIZE / 2) as usize]
}

#[test]
fn a_fog_hides_as_much_as_there_is_of_it() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let fars = [
        0.3, 1.0, 3.0, 8.0, 20.0, 75.0, 300.0, 1500.0, 9000.0, 50_000.0,
    ];
    // Below where it gets less, in the middle of that, and high above.
    for high in [-4.0, 0.9, 1.0, 5.0, 31.0] {
        for (n, far) in fars.into_iter().enumerate() {
            for up in [0.0, 25.0, -40.0] {
                let (mut moment, way, long) = stage(high, up, far);
                for (falloff, start) in [(Some(3.0), 0.0), (Some(400.0), 0.1), (None, 0.0)] {
                    let mut fog = Fog {
                        falloff,
                        start,
                        ..FOG
                    };
                    // As much of it that a good deal is hidden, and something is left.
                    fog.density = 1.0;
                    let much = [0.5, 1.0, 2.0][n % 3];
                    fog.density = (much / added_up(&fog, high, way, long)).min(1e12);
                    let wanted = 1.0 - exp(-added_up(&fog, high, way, long));
                    moment.fog = Some(fog);
                    // Where it hides something with its own color, that is not there.
                    let is = 1.0 - f64::from(middle(&mut scene, &moment)[3]) / 255.0;
                    let off = (is - wanted).abs();
                    // Half a number of the picture is 0.002.
                    assert!(off < 0.0025, "{high} {far} {up} {fog:?}: {is} {wanted}");
                }
            }
        }
    }
}

#[test]
fn nothing_jumps_on_the_way_through_a_fog() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    for (up, far) in [(0.0, 12.0), (10.0, 0.0), (0.6, 0.0), (-30.0, 0.0)] {
        let mut last: Option<[u8; 4]> = None;
        for step in 0..400 {
            let (mut moment, ..) = stage(f64::from(step) * 0.05 - 5.0, up, far);
            moment.background = Behind::Light([0.0; 3]);
            moment.fog = Some(FOG);
            let is = middle(&mut scene, &moment);
            let jump = last.map_or(0, |last| last[3].abs_diff(is[3]));
            assert!(jump < 5, "{up} {far} {step}: {jump}");
            last = Some(is);
        }
    }
}

#[test]
fn no_fog_is_no_fog() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut moment = crate::tests::boxes();
    let wanted = scene.draw_at(64, &moment);
    for fog in [
        Fog {
            density: 0.0,
            ..FOG
        },
        Fog { max: 0.0, ..FOG },
        Fog {
            start: 1000.0,
            ..FOG
        },
    ] {
        moment.fog = Some(fog);
        moment.background = Behind::Light([0.0, 0.0, 1.0]);
        let is = scene.draw_at(64, &moment);
        let things = |all: &(Vec<[u8; 4]>, Skipped)| {
            let all = all.0.iter().enumerate();
            let all = all.filter(|(at, _)| fog.start == 0.0 || wanted.0[*at] != [0, 0, 255, 255]);
            all.map(|(_, is)| *is).collect::<Vec<_>>()
        };
        assert!(things(&is) == things(&wanted), "{fog:?}");
    }
    // It never hides more than it may.
    let (mut moment, ..) = stage(0.0, 0.0, 50_000.0);
    moment.fog = Some(Fog { max: 0.6, ..FOG });
    assert_eq!(middle(&mut scene, &moment)[3], 102);
}

/// What is far away in it and what is behind everything look the same, whatever that is.
#[test]
fn far_things_go_over_into_what_is_behind_them() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
    let sky = Arc::new(skies()[1].clone());
    let mut seen = Vec::new();
    for behind in [
        Behind::Sky(Arc::clone(&sky), 60_000.0),
        Behind::Light([0.1, 0.2, 0.3]),
        Behind::Screen([0.2, 0.4, 0.6]),
    ] {
        for color in [None, Some([0.5, 0.4, 0.2])] {
            let [far, none] = [50_000.0, 0.0].map(|far| {
                let (mut moment, ..) = stage(1.0, 0.0, far);
                moment.background = behind.clone();
                moment.fog = Some(Fog { color, ..FOG });
                middle(&mut scene, &moment)
            });
            assert!(near(far, none), "{behind:?} {color:?}: {far:?} {none:?}");
            seen.push(far);
        }
    }
    // A color of a screen is not made of light, so nothing is left to be drawn there.
    assert!(
        [1, 3, 4, 5].iter().all(|at| seen[*at] == [0; 4]),
        "{seen:?}"
    );
    assert!(seen[0][0] > 0);
}

/// A plate that faces up, seen from above, so high above 0. Nothing is between it and the camera.
fn floor(high: f64, lights: Vec<Light>) -> Moment {
    let mut moment = plate_alone([0.0, 1.0, 0.0], matte());
    moment.things[0].place.at[1] = high - 0.35;
    moment.camera.place.at[1] = high + 5.0;
    moment.background = Behind::Light([0.0; 3]);
    moment.lights = lights;
    moment
}

fn sun(up: f64, size: f32) -> Light {
    let up = up.to_radians();
    Light::Sun {
        toward: [cos(up) as f32, sin(up) as f32, 0.0],
        lux: 100_000.0,
        color: [1.0; 3],
        size,
        shadows: false,
    }
}

/// What a fog that is black itself takes from a light, which is then all there is.
#[test]
fn a_light_loses_what_lies_on_its_way() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let fog = Fog {
        start: 1e4,
        dims: 0.5,
        sun_glow: 0.0,
        ahead: 0.7,
        color: Some([0.0; 3]),
        ..FOG
    };
    let lamp = |high: f64, far: f64| {
        Light::Lamp(kino_frame::Lamp {
            at: [0.0, high + far, 0.0],
            candela: 1000.0,
            color: [1.0; 3],
            size: 0.01,
            blurs: 1.0,
            aside: [0.0; 3],
            reach: Some(1000.0),
            cone: None,
            shadows: false,
        })
    };
    let mut count = 0;
    for high in [-3.0, 0.0, 0.8, 2.0, 9.0] {
        for (light, up, far) in [
            (sun(90.0, 0.5), 1.0, 3000.0),
            (sun(40.0, 0.5), sin(40.0_f64.to_radians()), 3000.0),
            (sun(8.0, 0.5), sin(8.0_f64.to_radians()), 3000.0),
            (lamp(high, 2.0), 1.0, 2.0),
            (lamp(high, 12.0), 1.0, 12.0),
        ] {
            for falloff in [Some(3.0), Some(40.0)] {
                let mut fog = Fog { falloff, ..fog };
                fog.density = 1.0;
                let start = std::mem::replace(&mut fog.start, 0.0);
                fog.density = 0.9 / (fog.dims * added_up(&fog, high, up, far));
                let wanted = exp(-fog.dims * added_up(&fog, high, up, far));
                fog.start = start;
                let mut moment = floor(high, vec![light]);
                let about = match light {
                    Light::Lamp(_) => 1000.0 / far / far,
                    _ => 100_000.0 * up,
                };
                let clear = sent(&mut scene, &mut moment, about / PI);
                moment.fog = Some(fog);
                let is = sent(&mut scene, &mut moment, clear * wanted) / clear;
                // Half a number of the picture is 0.3% of that.
                assert!(
                    (is / wanted - 1.0).abs() < 0.01,
                    "{high} {up} {far} {fog:?}: {is} {wanted}"
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, 50);
}

/// Deep in a fog all is as bright as the fog, whatever it is made of and wherever the suns are.
#[test]
fn in_a_thick_fog_there_is_nothing_but_fog() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let sky = Arc::new(skies()[1].clone());
    let suns = vec![sun(60.0, 0.5), sun(20.0, 0.5)];
    for (behind, color) in [
        (Behind::Light([0.0; 3]), None),
        (Behind::Sky(sky, 60_000.0), None),
    ] {
        for surface in [metal(0.0), metal(1.0), matte()] {
            let mut moment = floor(0.0, suns.clone());
            moment.things[0].surface = surface;
            moment.background = behind.clone();
            let fog = Fog {
                density: 50.0,
                falloff: None,
                start: 0.0,
                sun_glow: 0.0,
                ahead: 0.7,
                dims: 1.0,
                color,
                ..FOG
            };
            // All that is seen is the fog in front, and then only what it does to the plate.
            moment.fog = Some(fog);
            let fog_itself = sent(&mut scene, &mut moment, 60_000.0);
            moment.fog = Some(Fog { start: 1e4, ..fog });
            let plate = sent(&mut scene, &mut moment, 60_000.0);
            let off = (plate / fog_itself - 1.0).abs();
            assert!(off < 0.02, "{behind:?} {surface:?}: {plate} {fog_itself}");
            moment.fog = None;
            let clear = sent(&mut scene, &mut moment, 60_000.0);
            assert!(
                (clear / fog_itself - 1.0).abs() > 0.1,
                "{clear} {fog_itself}"
            );
        }
    }
}
