use std::collections::BTreeMap;
use std::f64::consts::PI;

use kino_math::{cross, dot, length, sin, sqrt, subtract, unit};

use crate::{HARD, Model, SEAM};

/// What is known of a shape without looking at it.
struct Known {
    called: String,
    model: Model,
    /// How much is inside of the shape as it is made of flat faces, when a formula says it.
    volume: Option<f64>,
    /// And of the round one.
    round: Option<f64>,
    size: [f64; 3],
    /// Whether every face looks away from the middle.
    bulges: bool,
    /// Whether one metre is 1 on the picture everywhere.
    measured: bool,
}

/// How much of a circle an even shape with so many corners covers.
fn part(around: u32) -> f64 {
    let n = f64::from(around);
    n * sin(2.0 * PI / n) / (2.0 * PI)
}

/// How wide a ring is along x and along z.
fn wide(radius: f64, around: u32) -> [f64; 2] {
    let mut most = [0.0_f64; 2];
    let mut least = [0.0_f64; 2];
    for n in 0..around {
        let turn = 2.0 * PI * f64::from(n) / f64::from(around);
        for (i, x) in [-sin(turn), -kino_math::cos(turn)].into_iter().enumerate() {
            (most[i], least[i]) = (most[i].max(x), least[i].min(x));
        }
    }
    [0, 1].map(|i| (most[i] - least[i]) * radius)
}

const AROUND: [u32; 6] = [3, 4, 7, 64, 129, 1024];
const SIZES: [[f64; 3]; 5] = [
    [1.0, 1.0, 1.0],
    [0.01, 2.0, 9.0],
    [1.4, 0.3, 7.0],
    [10.0, 0.001, 10.0],
    [0.7, 3.3, 0.1],
];

fn all() -> Vec<Known> {
    let mut all = Vec::new();
    for size in SIZES {
        let [w, h, d] = size;
        let volume = w * h * d;
        let least = w.min(h).min(d);
        let box_ = |round: f64, steps| Known {
            called: format!("box {size:?} {round} {steps}"),
            model: Model::rounded(size, round, steps),
            volume: (round == 0.0).then_some(volume),
            round: {
                let r = round.min(least / 2.0);
                let inner = size.map(|x| x - 2.0 * r);
                let [a, b, c] = inner;
                let sides = 2.0 * r * (a * b + b * c + c * a);
                let round = PI * r * r * (a + b + c) + 4.0 / 3.0 * PI * r * r * r;
                (steps >= 32).then_some(a * b * c + sides + round)
            },
            size,
            bulges: true,
            measured: false,
        };
        all.push(box_(0.0, 4));
        for steps in [1, 2, 5, 64] {
            all.push(box_(0.1 * least, steps));
            // Exactly half of the shortest side, and more than that.
            all.push(box_(0.5 * least, steps));
        }
        all.push(box_(9.0, 3));
        all.push(Known {
            called: format!("ramp {size:?}"),
            model: Model::ramp(size),
            volume: Some(volume / 2.0),
            round: None,
            size,
            bulges: true,
            measured: true,
        });
        for steps in [1, 2, 5, 12, 1024] {
            let n = f64::from(steps);
            all.push(Known {
                called: format!("stairs {size:?} {steps}"),
                model: Model::stairs(size, steps),
                volume: Some(volume * (n + 1.0) / (2.0 * n)),
                round: None,
                size,
                bulges: steps == 1,
                measured: true,
            });
        }
    }
    for (radius, high) in [(0.5, 1.0), (5.0, 0.01), (0.02, 9.0), (1.3, 0.7)] {
        for around in AROUND {
            let circle = PI * radius * radius;
            let [x, z] = wide(radius, around);
            let known = |called: &str, model, volume: f64, high| Known {
                called: format!("{called} {radius} {high} {around}"),
                model,
                volume: Some(volume * part(around)),
                round: Some(volume),
                size: [x, high, z],
                bulges: true,
                measured: true,
            };
            let model = Model::cylinder(radius, high, around);
            all.push(known("cylinder", model, circle * high, high));
            let model = Model::cone(radius, high, around);
            all.push(known("cone", model, circle * high / 3.0, high));
            for (length, up) in [(high, 1), (high, 16), (0.0, 1), (0.0, 64), (high, 300)] {
                let ball = 4.0 / 3.0 * circle * radius;
                let model = Model::capsule(radius, length, around, up);
                all.push(Known {
                    volume: None,
                    round: (up >= 64).then_some(ball + circle * length),
                    measured: false,
                    ..known(&format!("capsule {up}"), model, ball, length + 2.0 * radius)
                });
            }
            all.push(Known {
                volume: None,
                round: Some(4.0 / 3.0 * circle * radius),
                measured: false,
                ..known(
                    "ball",
                    Model::ball(radius as f32, around, 128),
                    0.0,
                    2.0 * radius,
                )
            });
        }
    }
    all
}

/// Every edge is there exactly twice, once in each direction, and there are no other points.
fn is_closed(called: &str, model: &Model) {
    let mut edges = BTreeMap::new();
    for face in model.faces() {
        for (i, a) in face.iter().enumerate() {
            let b = face[(i + 1) % face.len()];
            assert_ne!(*a, b, "{called}");
            let count = edges.entry((*a, b)).or_insert(0);
            *count += 1;
            assert_eq!(*count, 1, "{called}: {a} {b} goes the same way twice");
        }
    }
    for (a, b) in edges.keys() {
        assert!(
            edges.contains_key(&(*b, *a)),
            "{called}: {a} {b} has one face"
        );
    }
    let (points, edges, faces) = (model.points.len(), edges.len() / 2, model.sizes.len());
    assert_eq!(points + faces, edges + 2, "{called}");
    let mut used = vec![false; points];
    for point in &model.corners {
        used[*point as usize] = true;
    }
    assert!(used.into_iter().all(|used| used), "{called}");
}

#[test]
fn every_shape_is_closed_and_as_large_as_a_formula_says() {
    let all = all();
    assert!(all.len() > 240);
    for Known {
        called,
        model,
        volume,
        round,
        size,
        bulges,
        measured,
    } in &all
    {
        assert_eq!(model.check(), Ok(()), "{called}");
        is_closed(called, model);
        let [least, most] = model.bounds().unwrap();
        for i in 0..3 {
            let [a, b] = [least[i], most[i]].map(f64::from);
            assert!(
                (b - a - size[i]).abs() < 1e-6,
                "{called}: {} for {}",
                b - a,
                size[i]
            );
            // The same around the origin, unless a ring has an odd number of corners.
            assert!(
                (a + b).abs() < 1e-6 || size[i] != size[0].max(size[2]) || i != 1,
                "{called}"
            );
        }

        let count = model.points.len() as f64;
        let inside = [0, 1, 2].map(|i| model.points.iter().map(|p| f64::from(p[i]) / count).sum());
        let drawn = model.draw(0);
        let point = |at: u32| drawn.mesh.points[at as usize].map(f64::from);
        let (mut six, mut flat_all, mut real_all) = (0.0, 0.0, 0.0);
        for triangle in &drawn.mesh.triangles {
            let [a, b, c] = triangle.map(point);
            six += dot(a, cross(b, c));
            let front = cross(subtract(b, a), subtract(c, a));
            let area = length(front);
            // A box ten metres wide and a millimetre high, with 64 pieces in that, has faces
            // that are thinner than what a number can say.
            if area < 1e-9 {
                continue;
            }
            if *bulges && area > 1e-7 {
                assert!(
                    dot(front, subtract(a, inside)) > 0.0,
                    "{called}: {a:?} {b:?} {c:?}"
                );
            }
            for corner in triangle {
                let normal = drawn.mesh.normals[*corner as usize].map(f64::from);
                let is_tip = length(normal) < 1e-5 && called.starts_with("cone");
                assert!(is_tip || (length(normal) - 1.0).abs() < 1e-6, "{called}");
                assert!(
                    dot(normal, front) > 0.0 || area < 1e-6,
                    "{called}: {normal:?}"
                );
            }
            let [a, b, c] = triangle.map(|at| drawn.mesh.uvs[at as usize].map(f64::from));
            let [x, y] = [0, 1].map(|i| [b[i] - a[i], c[i] - a[i]]);
            // Down is up there, so what goes around one way goes the other way here.
            let flat = x[1] * y[0] - x[0] * y[1];
            assert!(flat > -1e-6 * area.max(1e-6), "{called}: {flat} of {area}");
            // Ten metres away on the picture, a number is exact to a thousandth of a millimetre.
            let near = 1e-3 * area + 2e-5;
            assert!(
                !measured || (flat - area).abs() < near,
                "{called}: {flat} {area}"
            );
            (flat_all, real_all) = (flat_all + flat, real_all + area);
        }
        if *measured {
            assert!((flat_all / real_all - 1.0).abs() < 1e-4, "{called}");
        }
        if let Some(volume) = volume {
            assert!(
                (six / 6.0 / volume - 1.0).abs() < 1e-3,
                "{called}: {} {volume}",
                six / 6.0
            );
        }
        let around = called.rsplit(' ').next().unwrap();
        if let Some(round) = round
            && around.parse().is_ok_and(|n: u32| n >= 64)
        {
            let part = six / 6.0 / round;
            assert!((0.99..1.001).contains(&part), "{called}: {part}");
        }
    }
}

#[test]
fn a_shape_can_stand_on_the_floor() {
    for Known { called, model, .. } in all() {
        let high = |model: &Model| model.bounds().unwrap().map(|p| p[1]);
        let [least, most] = high(&model);
        let standing = model.on_floor();
        let [floor, top] = high(&standing);
        assert_eq!(floor, 0.0, "{called}");
        assert!((top - (most - least)).abs() <= 1e-6, "{called}");
    }
}

#[test]
fn the_side_of_a_cone_and_of_a_capsule_looks_where_it_should() {
    let (radius, height) = (0.7, 2.0);
    let cone = Model::cone(radius, height, 12);
    for (n, face) in cone.faces().take(12).enumerate() {
        let normals = &cone.normals[3 * n..3 * n + 3];
        for (point, normal) in face.iter().zip(normals).skip(1) {
            let [x, _, z] = cone.points[*point as usize].map(f64::from);
            let expected = unit([x / radius * height, radius, z / radius * height]).unwrap();
            for (is, expected) in normal.iter().zip(expected) {
                assert!((f64::from(*is) - expected).abs() < 1e-6);
            }
        }
        // The tip looks nowhere, and counts for nothing in between.
        assert!(length(normals[0].map(f64::from)) < 1e-5);
    }
    let capsule = Model::capsule(0.3, 1.2, 16, 8);
    for (point, normal) in capsule.corners.iter().zip(&capsule.normals) {
        let [x, y, z] = capsule.points[*point as usize].map(f64::from);
        let from = [x, y - y.clamp(-0.6, 0.6), z];
        let expected = from.map(|x| x / 0.3);
        assert!((0..3).all(|i| (f64::from(normal[i]) - expected[i]).abs() < 1e-5));
    }
}

/// Light breaks off at a line where two faces meet when they do not agree there on where the
/// surface looks. Only at a real edge they do not.
#[test]
fn what_is_round_looks_the_same_way_on_both_sides_of_a_line() {
    // At the largest edge of these, or at one of 45 degrees and more, that is no mistake.
    let edge = 2.0 * sin(PI / 8.0) - 1e-3;
    for Known { called, model, .. } in all() {
        let mesh = model.draw(0).mesh;
        // Points at the same place are one.
        let bits = |at: &u32| mesh.points[*at as usize].map(|x| (x + 0.0).to_bits());
        let mut all: Vec<u32> = (0..u32::try_from(mesh.points.len()).unwrap()).collect();
        all.sort_unstable_by_key(bits);
        let mut place = vec![0_u32; all.len()];
        for (n, same) in (0..).zip(all.chunk_by(|a, b| bits(a) == bits(b))) {
            same.iter().for_each(|at| place[*at as usize] = n);
        }
        // The same line twice stands next to each other once they are in order.
        let mut lines = Vec::with_capacity(mesh.triangles.len() * 3);
        for triangle in &mesh.triangles {
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                let mut ends = [triangle[from], triangle[to]];
                ends.sort_unstable_by_key(|at| place[*at as usize]);
                let is = ends.map(|at| mesh.normals[at as usize]);
                lines.push((ends.map(|at| place[at as usize]), is));
            }
        }
        let mut order: Vec<_> = (0..).zip(&lines).map(|(n, one)| (one.0, n)).collect();
        order.sort_unstable();
        // As the graphics card has it, some way from one to the other.
        let looks = |ends: [[f32; 3]; 2]| {
            let [a, b] = ends.map(|one| one.map(f64::from));
            let on = |part: f64| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * part);
            [0.05, 0.5, 0.95].map(|part| unit(on(part)).unwrap())
        };
        for same in order.chunk_by(|a, b| a.0 == b.0) {
            let ends = |n: usize| lines[same[n].1].1;
            // Most are the same on both sides, and nothing is apart there.
            for n in (1..same.len()).filter(|n| ends(*n) != ends(0)) {
                for (is, other) in looks(ends(n)).iter().zip(&looks(ends(0))) {
                    let apart = length(subtract(*is, *other));
                    assert!(apart < 1e-4 || apart > edge, "{called}: {apart}");
                }
            }
        }
    }
}

#[test]
fn stairs_have_a_face_for_each_side_and_marks_where_they_are_cut() {
    let stairs = Model::stairs([1.0, 0.9, 1.4], 5);
    assert_eq!(stairs.sizes.len(), 14);
    assert_eq!(stairs.sizes.iter().max(), Some(&12));
    let hard = |model: &Model| {
        model
            .edges
            .iter()
            .filter(|one| one.mark & HARD != 0)
            .count()
    };
    assert_eq!(hard(&stairs), 3 * 12);
    let cut = stairs.edges.iter().filter(|one| one.mark & SEAM != 0);
    assert_eq!(cut.count(), 2 * 12 + 3);
    assert_eq!(hard(&Model::cylinder(1.0, 1.0, 9)), 18);
    assert_eq!(hard(&Model::cone(1.0, 1.0, 9)), 9);
    assert_eq!(hard(&Model::capsule(1.0, 1.0, 9, 3)), 0);
    // The lowest one is at the front, where one goes up.
    let first = stairs.faces().next().unwrap();
    let ends = first.iter().map(|at| stairs.points[*at as usize]);
    assert!(ends.clone().all(|[_, y, z]| z == 0.7 && y < -0.26));
    assert_eq!(stairs.face_normal(first), [0.0, 0.0, 1.0]);
}

#[test]
fn nothing_is_left_of_a_shape_without_a_size() {
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        for model in [
            Model::rounded([1.0, bad, 1.0], 0.1, 4),
            Model::cylinder(bad, 1.0, 8),
            Model::cylinder(1.0, bad, 8),
            Model::cone(bad, 1.0, 8),
            Model::cone(1.0, bad, 8),
            Model::capsule(bad, 1.0, 8, 8),
            Model::stairs([1.0, 1.0, bad], 3),
            Model::ramp([bad, 1.0, 1.0]),
        ] {
            assert_eq!(model, Model::default());
        }
        let straight = Model::capsule(1.0, bad, 8, 8);
        assert_eq!(straight, Model::capsule(1.0, 0.0, 8, 8));
    }
    // More than there can be is as much as there can be.
    assert_eq!(
        Model::stairs([1.0; 3], 1_000_000),
        Model::stairs([1.0; 3], 1024)
    );
    assert_eq!(Model::cylinder(1.0, 1.0, 0), Model::cylinder(1.0, 1.0, 3));
    // The outermost points of a box with round corners are where those of any box are.
    let corner = Model::rounded([2.0; 3], 0.5, 1).points[0].map(f64::from);
    let round = 0.5 - 0.5 / sqrt(3.0) - 1.0;
    assert!(corner.iter().all(|x| (x - round).abs() < 1e-6));
}
