//! What moves, next to the mean of many pictures of all that time.

use kino_frame::{Behind, Camera, Moment, Opened, Place, Surface, Thing};
use kino_math::{Mat3, cos, sin};

use crate::Skipped;
use crate::scene_pass::Quality;
use crate::tests::{Scene, boxes};

const SIZE: u32 = 256;
/// Of so many pictures the mean is what is right.
const MANY: i32 = 64;

/// How a thing or the camera moves: where it is for a part of the way, from -0.5 to 0.5.
type Goes = fn(f64) -> Place;

fn placed(at: [f64; 3], size: [f64; 3], turned: f64) -> Place {
    let (sin, cos) = (sin(turned), cos(turned));
    let [x, y, z] = size.map(|x| x / 0.7);
    let turn = [
        [cos * x, sin * x, 0.0],
        [-sin * y, cos * y, 0.0],
        [0.0, 0.0, z],
    ];
    Place {
        at,
        turn: Mat3(turn.map(|column| column.map(|x| x as f32))),
    }
}

/// A picture of things that shine so much, each somewhere at a part of the way.
struct Goings {
    things: Vec<(Goes, f32)>,
    camera: fn(f64, Camera) -> Camera,
}

impl Goings {
    fn at(&self, t: f64) -> Moment {
        let mut moment = boxes();
        let one = moment.things[0].clone();
        moment.lights.clear();
        moment.background = Behind::Light([0.0; 3]);
        let white = moment.camera.white() as f32;
        let things = self
            .things
            .iter()
            .enumerate()
            .map(|(n, (goes, light))| Thing {
                number: n as u32,
                place: goes(t),
                surface: Surface {
                    base_color: [0.0; 3],
                    specular_weight: 0.0,
                    emission: [light * white; 3],
                    ..Surface::default()
                },
                ..one.clone()
            });
        moment.things = things.collect();
        moment.camera = (self.camera)(t, moment.camera);
        moment
    }

    fn opened(&self) -> Moment {
        let mut now = self.at(0.0);
        let [first, last] = [self.at(-0.5), self.at(0.5)];
        let ends = first.things.iter().zip(&last.things).zip(&now.things);
        let places = ends.map(|((a, b), now)| {
            (a.place != now.place || b.place != now.place).then_some([a.place, b.place])
        });
        now.opened = Some(Opened {
            places: places.collect(),
            cameras: [first.camera, last.camera],
        });
        now
    }
}

fn stands(_: f64, camera: Camera) -> Camera {
    camera
}

fn picture(scene: &mut Scene, moment: &Moment) -> Vec<f64> {
    let (picture, skipped) = scene.draw_at(SIZE, moment);
    assert_eq!(skipped, Skipped::default());
    picture.iter().map(|is| f64::from(is[0])).collect()
}

fn mean(scene: &mut Scene, goings: &Goings) -> Vec<f64> {
    let mut all = vec![0.0; (SIZE * SIZE) as usize];
    for n in 0..MANY {
        let t = (f64::from(n) + 0.5) / f64::from(MANY) - 0.5;
        let one = picture(scene, &goings.at(t));
        for (sum, is) in all.iter_mut().zip(one) {
            *sum += is / f64::from(MANY);
        }
    }
    all
}

/// How far they are apart on average, where anything moves at all, as a part of the same for the
/// picture in which nothing is spread.
fn left(is: &[f64], wanted: &[f64], still: &[f64]) -> f64 {
    let apart = |of: &[f64]| {
        let all = of.iter().zip(wanted).map(|(a, b)| (a - b).abs());
        all.sum::<f64>()
    };
    apart(is) / apart(still)
}

fn save(name: &str, all: [&[f64]; 3]) {
    let Ok(folder) = std::env::var("KINO_SEE") else {
        return;
    };
    let mut bytes = format!("P5 {} {SIZE} 255\n", SIZE * 3).into_bytes();
    for y in 0..SIZE as usize {
        for one in all {
            let from = y * SIZE as usize;
            bytes.extend(one[from..from + SIZE as usize].iter().map(|x| *x as u8));
        }
    }
    std::fs::write(format!("{folder}/{name}.pgm"), bytes).unwrap();
}

#[test]
fn what_moves_is_where_it_was_while_the_shutter_was_open() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    // Bars from the bottom to the top behind it all.
    const BARS: [Goes; 5] = [
        |_| placed([-2.4, 0.0, -9.0], [0.4, 9.0, 0.1], 0.0),
        |_| placed([-1.2, 0.0, -9.0], [0.4, 9.0, 0.1], 0.0),
        |_| placed([0.0, 0.0, -9.0], [0.4, 9.0, 0.1], 0.0),
        |_| placed([1.2, 0.0, -9.0], [0.4, 9.0, 0.1], 0.0),
        |_| placed([2.4, 0.0, -9.0], [0.4, 9.0, 0.1], 0.0),
    ];
    let bars = || BARS.map(|goes| (goes, 0.3));
    let with = |things: &[(Goes, f32)], camera| Goings {
        things: things.iter().copied().chain(bars()).collect(),
        camera,
    };
    let block: Goes = |t| placed([t * 0.9, 0.0, -4.0], [0.8, 0.8, 0.1], 0.0);
    let post: Goes = |_| placed([0.3, 0.0, -3.0], [0.15, 4.0, 0.1], 0.0);
    let small: Goes = |t| placed([t * 1.2, t * 0.5, -4.0], [0.08, 0.08, 0.05], 0.0);
    let turns: Goes = |t| placed([0.0, 0.0, -4.0], [1.6, 0.3, 0.1], 0.4 + t * 0.5);
    let nearer: Goes = |t| placed([0.2, 0.1, -4.0 + t * 1.5], [0.9, 0.9, 0.1], 0.0);
    let pans = |t: f64, mut camera: Camera| {
        let (sin, cos) = (sin(t * 0.12) as f32, cos(t * 0.12) as f32);
        camera.place.turn = Mat3([[cos, 0.0, -sin], [0.0, 1.0, 0.0], [sin, 0.0, cos]]);
        camera
    };
    let goes = |t: f64, mut camera: Camera| {
        camera.place.at[0] += t * 0.5;
        camera
    };
    let zooms = |t: f64, camera: Camera| Camera {
        focal_mm: 35.0 * (1.0 + t * 0.3),
        ..camera
    };
    for samples in [1, 4] {
        for (name, most, goings) in [
            ("block", 0.17, with(&[(block, 0.9)], stands)),
            ("behind", 0.33, with(&[(block, 0.9), (post, 0.6)], stands)),
            ("small", 0.27, with(&[(small, 0.95)], stands)),
            ("turns", 0.3, with(&[(turns, 0.9)], stands)),
            ("nearer", 0.28, with(&[(nearer, 0.9)], stands)),
            ("pans", 0.08, with(&[(post, 0.9)], pans)),
            ("goes", 0.15, with(&[(post, 0.9)], goes)),
            ("zooms", 0.29, with(&[(post, 0.9)], zooms)),
        ] {
            let quality = Quality {
                samples,
                streaks: 48,
                longest: 0.5,
                ..Quality::PLAIN
            };
            scene.2.set_quality(quality);
            let wanted = mean(&mut scene, &goings);
            let still = picture(&mut scene, &goings.at(0.0));
            let is = picture(&mut scene, &goings.opened());
            save(&format!("{name}{samples}"), [&still, &wanted, &is]);
            let left = left(&is, &wanted, &still);
            println!("{name} {samples}: {left:.3}");
            assert!(left < most, "{name} with {samples}: {left}");
        }
    }
}

/// Its own edge left a bright line in a streak when something stood right behind it.
#[test]
fn a_streak_is_the_same_however_near_something_is_behind_it() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    let edges: [Goes; 3] = [
        |t| placed([5.03 + t * 0.5, 0.0, -4.0], [10.0, 9.0, 0.02], 0.0),
        |t| placed([5.034 + t * 0.5, 0.0, -4.0], [10.0, 9.0, 0.02], 0.0),
        |t| placed([5.039 + t * 0.5, 0.0, -4.0], [10.0, 9.0, 0.02], 0.0),
    ];
    // Each goes back by another part of its distance: from 0.5 % to 10 %.
    let behind: [Goes; 6] = [
        |_| placed([0.0, 0.0, -9.0], [40.0, 40.0, 0.02], 0.0),
        |_| placed([0.0, 0.0, -4.02], [40.0, 40.0, 0.0], 0.0),
        |_| placed([0.0, 0.0, -4.04], [40.0, 40.0, 0.0], 0.0),
        |_| placed([0.0, 0.0, -4.12], [40.0, 40.0, 0.0], 0.0),
        |_| placed([0.0, 0.0, -4.25], [40.0, 40.0, 0.0], 0.0),
        |_| placed([0.0, 0.0, -4.4], [40.0, 40.0, 0.0], 0.0),
    ];
    scene.2.set_quality(Quality {
        samples: 4,
        streaks: 48,
        longest: 0.5,
        ..Quality::PLAIN
    });
    let middle = (SIZE * SIZE / 2) as usize;
    for (n, edge) in edges.into_iter().enumerate() {
        let mut first: Option<Vec<f64>> = None;
        for wall in behind {
            let goings = Goings {
                things: vec![(edge, 0.9), (wall, 0.0)],
                camera: stands,
            };
            let is = picture(&mut scene, &goings.opened());
            let row = &is[middle..middle + SIZE as usize];
            let falls = row.windows(2).map(|two| two[0] - two[1]);
            let most = falls.fold(0.0, f64::max);
            assert!(most <= 2.0, "{n}: {row:?}");
            let first = first.get_or_insert_with(|| is.clone());
            let apart = is.iter().zip(&*first).map(|(a, b)| (a - b).abs());
            assert!(apart.fold(0.0, f64::max) <= 1.0, "{n}: {row:?}");
        }
    }
}

/// The side of something thin that is seen from very flat covers less than a point. A card can take
/// it for nearer than the front there, and then nobody knew that this point moves.
#[test]
fn a_streak_has_no_line_wherever_in_a_point_its_edge_is() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    scene.2.set_quality(Quality {
        samples: 4,
        streaks: 48,
        longest: 0.5,
        ..Quality::PLAIN
    });
    let wall: Goes = |_| placed([0.0, 0.0, -9.0], [40.0, 40.0, 0.02], 0.0);
    let edge: Goes = |t| placed([6.0 + t * 0.5, 0.0, -4.0], [10.0, 9.0, 0.01], 0.0);
    let goings = Goings {
        things: vec![(edge, 0.9), (wall, 0.0)],
        camera: stands,
    };
    let middle = (SIZE * SIZE / 2) as usize;
    // More than a point in all.
    for n in 0..32 {
        let mut moment = goings.opened();
        let by = f64::from(n) * 0.001;
        moment.things[0].place.at[0] += by;
        let opened = moment.opened.as_mut().unwrap();
        for place in opened.places[0].iter_mut().flatten() {
            place.at[0] += by;
        }
        let is = picture(&mut scene, &moment);
        let row = &is[middle..middle + SIZE as usize];
        let falls = row.windows(2).map(|two| two[0] - two[1]);
        assert!(falls.fold(0.0, f64::max) <= 2.0, "{n}: {row:?}");
    }
}

#[test]
fn what_stands_still_stays_as_it_was_whatever_was_drawn_before() {
    let Some(mut scene) = Scene::new() else {
        return;
    };
    for samples in [1, 4] {
        let quality = Quality {
            samples,
            ..Quality::PLAIN
        };
        scene.2.set_quality(quality);
        let mut moment = boxes();
        let (still, _) = scene.draw_at(SIZE, &moment);
        // Only the one on the left moves, and it is far from the others.
        let there = moment.things[0].place;
        let ends = [-0.1, 0.1].map(|by| Place {
            at: [there.at[0] + by, there.at[1], there.at[2]],
            ..there
        });
        moment.opened = Some(Opened {
            cameras: [moment.camera; 2],
            places: vec![Some(ends), None, None],
        });
        let (moved, _) = scene.draw_at(SIZE, &moment);
        let (again, _) = scene.draw_at(SIZE, &moment);
        assert!(moved == again && moved != still);
        let half = |of: &[[u8; 4]]| -> Vec<_> {
            let rows = of.chunks(SIZE as usize);
            rows.flat_map(|row| row[110..].to_vec()).collect()
        };
        assert!(half(&moved) == half(&still));

        // Without a place to look at nothing is spread, and nothing is left of what was.
        scene.2.set_quality(Quality {
            streaks: 0,
            ..quality
        });
        assert!(scene.draw_at(SIZE, &moment).0 == still);
        scene.2.set_quality(quality);
        moment.opened = None;
        assert!(scene.draw_at(SIZE, &moment).0 == still);
    }
}
