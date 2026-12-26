use kino_math::{cross, dot, length, pow, subtract, unit};

use crate::{Bounds, Model, Side, Solid, Tree};

/// The same numbers every time.
struct Dice(u64);

impl Dice {
    /// From -1 to 1.
    fn roll(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1_u64 << 52) as f64 - 1.0
    }

    fn below(&mut self, count: usize) -> usize {
        ((self.roll() + 1.0) / 2.0 * count as f64) as usize % count
    }

    fn way(&mut self) -> [f64; 3] {
        loop {
            let way = [self.roll(), self.roll(), self.roll()];
            if let Some(way) = unit(way).filter(|_| length(way) <= 1.0) {
                return way;
            }
        }
    }
}

fn closed() -> Vec<Model> {
    vec![
        Model::block([1.4, 0.3, 7.0]),
        Model::rounded([1.0, 2.0, 3.0], 0.2, 3),
        Model::ball(1.5, 12, 8),
        Model::cylinder(0.5, 2.0, 17),
        Model::cone(0.5, 2.0, 16),
        Model::capsule(0.3, 1.2, 12, 6),
        Model::stairs([1.0, 2.0, 3.0], 9),
        Model::ramp([1.0, 2.0, 3.0]).on_floor(),
    ]
}

/// The corners of every triangle.
fn corners(model: &Model) -> Vec<[[f64; 3]; 3]> {
    let mesh = model.draw(0).mesh;
    let triangles = mesh.triangles.iter();
    let corner = |at: u32| mesh.points[at as usize].map(f64::from);
    triangles.map(|three| three.map(corner)).collect()
}

fn on([a, b, c]: [[f64; 3]; 3], [u, v]: [f64; 2]) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * u + (c[i] - a[i]) * v)
}

/// How far away a triangle is, and how near its edge the ray meets it, as Möller and Trumbore
/// calculate it.
fn met([a, b, c]: [[f64; 3]; 3], from: [f64; 3], way: [f64; 3]) -> Option<(f64, f64)> {
    let (ab, ac) = (subtract(b, a), subtract(c, a));
    let p = cross(way, ac);
    let over = 1.0 / dot(ab, p);
    let q = subtract(from, a);
    let u = dot(q, p) * over;
    let q = cross(q, ab);
    let v = dot(way, q) * over;
    let edge = u.min(v).min(1.0 - u - v);
    Some((dot(ac, q) * over, edge)).filter(|(far, edge)| *edge >= -1e-9 && *far >= 0.0)
}

#[test]
fn a_ray_meets_the_same_with_a_tree_and_without() {
    let mut dice = Dice(1);
    let (mut hits, mut edges) = (0, 0);
    for model in closed().into_iter().chain([Model::plane([2.0, 3.0])]) {
        let (solid, all) = (Solid::new(model.draw(0)), corners(&model));
        for _ in 0..4000 {
            let from = [0; 3].map(|_| dice.roll() * 4.0);
            let to = on(all[dice.below(all.len())], [dice.roll(), dice.roll()]);
            let way = subtract(to, from);
            let mut met: Vec<_> = all.iter().filter_map(|one| met(*one, from, way)).collect();
            met.sort_by(|a, b| a.0.total_cmp(&b.0));
            let is = solid.first(from, way, 0.0, f64::INFINITY);
            if met.iter().any(|(_, edge)| edge.abs() < 1e-9) {
                edges += 1;
                continue;
            }
            hits += usize::from(is.is_some());
            let (far, expected) = (is.map(|is| is.far), met.first().map(|is| is.0));
            let same = match (far, expected) {
                (Some(far), Some(expected)) => (far - expected).abs() < 1e-9,
                (far, expected) => far == expected,
            };
            assert!(same, "{far:?} {expected:?}");
            // Behind that is the next one, and in between nothing.
            let Some(far) = far else { continue };
            assert_eq!(solid.first(from, way, 0.0, far), None);
            let next = solid.first(from, way, far + 1e-6, f64::INFINITY);
            let expected = met.iter().find(|is| is.0 > far + 1e-6);
            assert_eq!(next.is_some(), expected.is_some());
            let (is, model) = (is.unwrap(), &model);
            let face = model.faces().nth(is.face as usize).unwrap();
            let looks = model.face_normal(face).map(f64::from);
            // Not every face of round edges is quite flat.
            assert!(dot(unit(is.normal).unwrap(), looks) > 0.99);
        }
    }
    assert!(hits > 15_000 && edges < 100, "{hits} {edges}");
}

/// From inside of something closed there is no way out, however exactly one aims at an edge.
fn nothing_gets_out(rounds: usize) {
    let mut dice = Dice(2);
    for model in closed() {
        let (solid, all) = (Solid::new(model.draw(0)), corners(&model));
        for round in 0..rounds {
            // From right behind one of the faces, or a bit further in.
            let one = all[dice.below(all.len())];
            let inwards = unit(cross(subtract(one[2], one[0]), subtract(one[1], one[0]))).unwrap();
            let far = pow(10.0, dice.roll() * 3.0 - 4.0);
            let start = on(one, [0.3, 0.3]);
            let from = [0, 1, 2].map(|i| start[i] + inwards[i] * far);
            // It is not outside again there.
            if solid
                .first(from, inwards, 0.0, f64::INFINITY)
                .is_none_or(|is| !is.is_out(inwards))
            {
                continue;
            }
            let aim = all[dice.below(all.len())];
            let way = match round % 4 {
                0 => dice.way(),
                1 => subtract(aim[dice.below(3)], from),
                2 => subtract(on(aim, [(dice.roll() + 1.0) / 2.0, 0.0]), from),
                // Along an axis there is nothing at all to the side.
                _ => {
                    let mut way = [0.0; 3];
                    way[dice.below(3)] = dice.roll().signum();
                    way
                }
            };
            if way != [0.0; 3] {
                assert!(
                    solid.first(from, way, 0.0, f64::INFINITY).is_some(),
                    "{from:?} {way:?}"
                );
            }
        }
    }
}

#[test]
fn no_ray_gets_out_between_two_triangles() {
    nothing_gets_out(10_000);
}

#[test]
#[ignore = "takes long"]
fn no_ray_gets_out_of_millions() {
    nothing_gets_out(2_000_000);
}

#[test]
fn however_boxes_lie_each_is_found_and_nothing_breaks() {
    let point = |x: f32| -> Bounds { [[x, 0.0, 0.0], [x, 1.0, 1.0]] };
    let same = vec![point(3.0); 1000];
    // Whoever cuts these in slices only ever gets one of them off.
    let apart: Vec<_> = (0..250).map(|n| point(1.17_f32.powi(n))).collect();
    let row: Vec<_> = (0..1000).map(|n| point(n as f32)).collect();
    for boxes in [vec![], vec![point(1.0)], same, apart, row] {
        let tree = Tree::new(&boxes);
        for (at, [least, _]) in boxes.iter().enumerate() {
            let mut found = Vec::new();
            let from = [f64::from(least[0]), 0.5, -1.0];
            tree.along(from, [0.0, 0.0, 1.0], f64::INFINITY, |one, far| {
                found.push(one as usize);
                far
            });
            assert!(found.contains(&at) && found.len() <= boxes.len());
        }
        let mut found = vec![false; boxes.len()];
        tree.along(
            [-1.0, 0.5, 0.5],
            [1.0, 0.0, 0.0],
            f64::INFINITY,
            |one, far| {
                found[one as usize] = true;
                far
            },
        );
        assert!(found.into_iter().all(|is| is));
    }
    _ = Tree::new(&vec![[[f32::NAN; 3], [f32::INFINITY; 3]]; 99]);
}

/// What is cut off by flat sides is told as looking at many points of every triangle tells it.
#[test]
fn a_shape_is_within_sides_when_any_of_it_is() {
    let mut dice = Dice(11);
    let (mut within, mut near) = (0, 0);
    for model in closed() {
        let triangles = corners(&model);
        let solid = Solid::new(model.draw(0));
        for _ in 0..150 {
            // Four sides through a point, as a part of a picture has, and one across.
            let at = [0; 3].map(|_| dice.roll() * 6.0);
            let middle = [0; 3].map(|_| dice.roll() * 2.0);
            let Some(ahead) = unit(subtract(middle, at)) else {
                continue;
            };
            let Some(right) = unit(cross(ahead, dice.way())) else {
                continue;
            };
            let up = cross(right, ahead);
            let size = 0.02 + 0.3 * dice.roll().abs();
            let side = |axis: [f64; 3], sign: f64| {
                let way = [0, 1, 2].map(|i| axis[i] * sign + ahead[i] * size);
                Side {
                    way,
                    far: -dot(way, at),
                }
            };
            let before = Side {
                way: ahead,
                far: -dot(ahead, at) - 1.0,
            };
            let sides = [
                side(right, 1.0),
                side(right, -1.0),
                side(up, 1.0),
                side(up, -1.0),
                before,
            ];
            // How far inside all sides the innermost of many points is.
            let inside = |p: [f64; 3]| {
                let all = sides.iter().map(|side| side.of(p) / length(side.way));
                all.fold(f64::MAX, f64::min)
            };
            let steps = 12;
            let mut most = f64::MIN;
            for three in &triangles {
                let widest =
                    length(subtract(three[1], three[0])).max(length(subtract(three[2], three[0])));
                if inside(three[0]) + 2.0 * widest < most.min(0.0) {
                    continue;
                }
                for n in 0..=steps {
                    for m in 0..=steps - n {
                        let part = [n, m].map(|x| f64::from(x) / f64::from(steps));
                        most = most.max(inside(on(*three, part)));
                    }
                }
            }
            let is = solid.is_within(&sides);
            if most >= 1e-6 {
                assert!(is, "{most}");
                within += 1;
            } else if most < -0.3 {
                assert!(!is, "{most}");
            } else {
                near += 1;
            }
        }
        assert!(solid.is_within(&[]));
    }
    assert!(within > 250 && near < 700, "{within} {near}");
}
