//! How much light corners get, next to what comes out when it is asked ray by ray, and how smooth
//! edges are.

use std::f64::consts::{PI, TAU};

use kino_frame::{Behind, Corners, Flat, Fog, Light, Moment, Surface};
use kino_math::{Mat3, cos, sin, sqrt};

use crate::tests::{Scene, boxes};
use crate::{Quality, Skipped};

const BEST: Quality = Quality {
    samples: 4,
    ways: 2,
    ..Quality::PLAIN
};

/// Something so dark that nothing it sends comes back to it, in so much light that it is white
/// where nothing takes any away.
fn dark(moment: &mut Moment) {
    moment.corners = Corners {
        reach: 0.5,
        amount: 1.0,
    };
    let surface = Surface {
        base_color: [0.04; 3],
        specular_weight: 0.0,
        ..Surface::default()
    };
    moment.lights = vec![Light::Around {
        lux: (moment.camera.white() * PI / 0.04) as f32,
        color: [1.0; 3],
    }];
    for thing in &mut moment.things {
        thing.surface = surface;
    }
}

/// A camera at `at` that looks down by so many degrees.
fn looks_down(moment: &mut Moment, at: [f64; 3], down: f64) {
    let (s, c) = (sin(down.to_radians()), cos(down.to_radians()));
    let axes = [[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]];
    moment.camera.place.at = at;
    moment.camera.place.turn = Mat3(axes.map(|axis| axis.map(|x| x as f32)));
}

/// A floor, and a wall of this height that stands on it a metre behind the middle.
fn corner(high: f64) -> Moment {
    let mut moment = boxes();
    moment.things.truncate(2);
    let sizes = [[40.0, 1.0, 40.0], [40.0, high, 1.0]];
    let places = [[0.0, -0.5, 0.0], [0.0, high / 2.0, -1.5]];
    for ((thing, size), at) in moment.things.iter_mut().zip(sizes).zip(places) {
        let [x, y, z] = size.map(|x| (x / 0.7) as f32);
        thing.place.turn = Mat3([[x, 0.0, 0.0], [0.0, y, 0.0], [0.0, 0.0, z]]);
        thing.place.at = at;
    }
    moment.background = Behind::Light([0.0; 3]);
    dark(&mut moment);
    looks_down(&mut moment, [0.0, 2.0, 2.0], 35.0);
    moment
}

/// How open the floor is so far in front of that wall, asked ray by ray.
fn asked(high: f64, away: f64) -> f64 {
    const N: u32 = 400;
    let mut open = 0.0;
    for i in 0..N {
        // As many go up as counts on something matte.
        let out = sqrt((f64::from(i) + 0.5) / f64::from(N));
        let up = sqrt(1.0 - out * out);
        for j in 0..N {
            let to = -out * cos((f64::from(j) + 0.5) / f64::from(N) * TAU);
            let long = away / -to;
            let hits = to < 0.0 && long * up < high;
            open += if hits {
                1.0 - ((1.0 - long / 0.5) * 1.6).clamp(0.0, 1.0)
            } else {
                1.0
            };
        }
    }
    open / f64::from(N * N)
}

#[test]
fn a_corner_gets_as_much_light_as_there_is_way_to_it() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    const SIZE: u32 = 512;
    scene.2.set_quality(BEST);
    for high in [0.05, 0.3, 3.0] {
        let moment = corner(high);
        let (picture, skipped) = scene.draw_at(SIZE, &moment);
        assert_eq!(skipped, Skipped::default());
        let [_, scale] = moment.camera.scale(1.0);
        let (at, turn) = (moment.camera.place.at, moment.camera.place.turn.0);
        let mut seen = 0;
        for row in 0..SIZE {
            let y = (1.0 - (f64::from(row) + 0.5) / f64::from(SIZE) * 2.0) / scale;
            let way = [1, 2].map(|i| f64::from(turn[1][i]) * y - f64::from(turn[2][i]));
            let far = -at[1] / way[0];
            let away = at[2] + far * way[1] + 1.0;
            if way[0] >= 0.0 || away < 0.015 {
                continue;
            }
            let is = f64::from(picture[(row * SIZE + SIZE / 2) as usize][0]) / 255.0;
            let wanted = if away > 0.6 { 1.0 } else { asked(high, away) };
            let off = (is / wanted - 1.0).abs();
            assert!(off < 0.1, "{high} {away} {is} {wanted}");
            if away > 0.6 {
                assert_eq!(is, 1.0, "{high} {away}");
            }
            seen += u32::from(away < 0.5);
        }
        assert!(seen > 40, "{seen}");
    }
}

/// What stands alone takes nothing away from itself, however it is turned.
#[test]
fn what_stands_alone_is_as_bright_as_ever() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let mut moment = boxes();
    let (s, c) = (sin(0.6) as f32, cos(0.6) as f32);
    for thing in &mut moment.things {
        thing.place.turn = Mat3([[c, s, 0.0], [-s * c, c * c, s], [s * s, -c * s, c]]);
        thing.place.at[0] *= 1.3;
    }
    let (before, _) = scene.draw(&moment);
    scene.2.set_quality(Quality {
        samples: 1,
        ways: 2,
        ..Quality::default()
    });
    let (after, _) = scene.draw(&moment);
    // At the edges between two sides it is not always clear which of them a point is on.
    let off = before.iter().zip(&after).map(|(a, b)| a[0].abs_diff(b[0]));
    let off: Vec<_> = off.filter(|off| *off > 0).collect();
    assert!(off.len() < 80 && off.iter().all(|x| *x < 5), "{off:?}");
    // In a plan everything lies over something, and nobody wants to see that.
    let mut moment = corner(0.3);
    moment.camera.flat = Some(Flat {
        across: 6.0,
        toward: [0.0, sin(35_f64.to_radians()), cos(35_f64.to_radians())],
        first: 20.0,
        last: -20.0,
    });
    let (after, _) = scene.draw(&moment);
    scene.2.set_quality(Quality::default());
    assert!(scene.draw(&moment).0 == after);
}

/// White in front of black, whose edges lie across the points of the picture.
fn slanted() -> Moment {
    let mut moment = boxes();
    let (s, c) = (sin(0.21) as f32, cos(0.21) as f32);
    let place = &mut moment.things[1].place;
    place.turn = Mat3([[c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0]]);
    moment.things = vec![moment.things[1].clone()];
    moment.background = Behind::Light([0.0; 3]);
    dark(&mut moment);
    moment
}

fn mean_of(scene: &mut Scene, moment: &Moment, count: u32) -> Vec<f64> {
    let mut sum = vec![0.0; 128 * 128];
    for n in 0..count {
        scene.2.set_nth(n);
        let (picture, _) = scene.draw(moment);
        for (sum, point) in sum.iter_mut().zip(picture) {
            *sum += f64::from(point[0]) / 255.0 / f64::from(count);
        }
    }
    scene.2.set_nth(0);
    sum
}

#[test]
fn edges_are_smooth_and_get_better() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let moment = slanted();
    let kinds = |picture: &[f64]| {
        let all = picture.iter().map(|x| (x * 255.0).round() as u32);
        all.collect::<std::collections::BTreeSet<_>>().len()
    };
    let rough = mean_of(&mut scene, &moment, 1);
    assert_eq!(kinds(&rough), 2);
    scene.2.set_quality(BEST);
    let one = mean_of(&mut scene, &moment, 1);
    assert_eq!(kinds(&one), 5);
    let many = mean_of(&mut scene, &moment, 16);
    let truth = mean_of(&mut scene, &moment, 256);
    // How far off the points are that lie on an edge.
    let off = |picture: &[f64]| {
        let edge = truth.iter().zip(picture);
        let edge = edge.filter(|(is, _)| **is > 0.01 && **is < 0.99);
        let off: Vec<f64> = edge.map(|(is, x)| (is - x).abs()).collect();
        off.iter().sum::<f64>() / off.len() as f64
    };
    let all = [&rough, &one, &many].map(|picture| off(picture));
    assert!(all[0] > 0.2 && all[1] < 0.1 && all[2] < 0.015, "{all:?}");
}

/// What is close is in no fog. Where it ends, a point is something between it and the fog.
#[test]
fn there_is_no_bright_line_in_front_of_a_fog() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.2.set_quality(BEST);
    let mut moment = slanted();
    moment.things[0].surface.base_color = [0.0; 3];
    moment.things[0].surface.specular_weight = 0.0;
    moment.background = Behind::Light([1.0; 3]);
    let white = moment.camera.white() as f32;
    moment.lights = vec![Light::Around {
        lux: 0.5 * std::f32::consts::PI * white,
        color: [1.0; 3],
    }];
    moment.fog = Some(Fog {
        density: 0.5,
        height: 0.0,
        falloff: None,
        start: 6.0,
        sun_glow: 0.0,
        ahead: 0.7,
        max: 1.0,
        dims: 0.0,
        color: None,
    });
    moment.camera.ev = moment.ev;
    let (picture, _) = scene.draw(&moment);
    let most = picture.iter().map(|point| point[0]).max();
    assert_eq!(picture[0][0].max(127), 128, "{:?}", picture[0]);
    assert_eq!(most, Some(picture[0][0]));
    let between = picture.iter().filter(|x| x[0] > 10 && x[0] < 120).count();
    assert!(between > 40, "{between}");
}

#[test]
fn a_corner_is_as_dark_as_the_scene_says() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.2.set_quality(BEST);
    let mut row = |reach, amount| {
        let mut moment = corner(3.0);
        moment.corners = Corners { reach, amount };
        let (picture, _) = scene.draw_at(128, &moment);
        let rows = (0..128).map(|y| i32::from(picture[y * 128 + 64][0]));
        rows.collect::<Vec<_>>()
    };
    let (none, half, all, more) = (row(0.5, 0.0), row(0.5, 0.5), row(0.5, 1.0), row(0.5, 2.0));
    assert!(none.iter().all(|x| *x == 255), "{none:?}");
    assert_eq!(row(0.0, 1.0), none);
    for (y, all) in all.iter().enumerate() {
        assert!(((255 - all) - 2 * (255 - half[y])).abs() <= 2, "{y}");
        let wanted = (255 - 2 * (255 - all)).max(0);
        assert!((more[y] - wanted).abs() <= 2, "{y}");
    }
    // It goes on for as far as it reaches.
    let dark = |row: &[i32]| row.iter().filter(|x| **x < 250).count();
    let (far, near) = (row(1.5, 1.0), row(0.1, 1.0));
    assert!(dark(&far) > dark(&all) + 10 && dark(&all) > dark(&near) + 10);
}
