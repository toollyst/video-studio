//! Shapes: points in space and the faces between them.
//!
//! [`Model`] is a shape as it was made and as it is kept. [`Mesh`] is what a graphics card can
//! draw, and is made from it.

mod draw;
mod file;
mod model;
#[cfg(test)]
mod model_tests;
mod split;

use std::f64::consts::PI;

use kino_math::{cos, cross, sin};

pub use draw::{Bounds, Drawn};
pub use file::{Unreadable, pieces};
pub use model::{Bones, Broken, Colors, Column, Edge, Groups, HARD, Model, Moved, SEAM, Uv};
pub use split::split;

/// A shape as it is drawn. The first three lists are equally long: one entry for every point.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// Where each point is, in metres.
    pub points: Vec<[f32; 3]>,
    /// Which way the surface faces there, with length 1.
    pub normals: Vec<[f32; 3]>,
    /// Which point of a flat picture belongs there. (0, 0) is its top left.
    pub uvs: Vec<[f32; 2]>,
    /// Three points each, counterclockwise when seen from outside.
    pub triangles: Vec<[u32; 3]>,
}

/// The box of [`Model::block`] as it is drawn.
#[must_use]
pub fn block(size: [f32; 3]) -> Mesh {
    Model::block(size).draw(0).mesh
}

/// The flat piece of [`Model::plane`] as it is drawn.
#[must_use]
pub fn plane(size: [f32; 2]) -> Mesh {
    Model::plane(size).draw(0).mesh
}

/// The ball of [`Model::ball`] as it is drawn.
#[must_use]
pub fn ball(radius: f32, around: u32, up: u32) -> Mesh {
    Model::ball(radius, around, up).draw(0).mesh
}

/// The corners of a face that takes a whole picture, from its top left on.
const WHOLE: [[f32; 2]; 4] = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];

impl Model {
    /// A box around the origin: width, height and depth. Every side takes a whole picture.
    /// Empty when a size is not above zero.
    #[must_use]
    pub fn block(size: [f32; 3]) -> Self {
        if !size.iter().all(|x| usable(*x)) {
            return Self::default();
        }
        // The number of a point says on which side it is: 1 for right, 2 for up, 4 for front.
        let half = |on: bool, size: f32| if on { size / 2.0 } else { -size / 2.0 };
        let points = (0..8).map(|at| [0, 1, 2].map(|i| half(at >> i & 1 == 1, size[i])));
        let mut corners = Vec::new();
        for side in 0..6 {
            let mut normal = [0.0; 3];
            normal[side / 2] = if side % 2 == 0 { 1.0 } else { -1.0 };
            let up = if normal[1] == 0.0 {
                [0.0, 1.0, 0.0]
            } else {
                [0.0, 0.0, -normal[1]]
            };
            let right = cross(up, normal);
            corners.extend(WHOLE.map(|[u, v]| {
                let (x, y) = (2.0 * f64::from(u) - 1.0, 1.0 - 2.0 * f64::from(v));
                let on = |i: usize| normal[i] + right[i] * x + up[i] * y > 0.0;
                u32::from(on(0)) | u32::from(on(1)) << 1 | u32::from(on(2)) << 2
            }));
        }
        let edges = (0..8).flat_map(|at| [1, 2, 4].map(|other| [at, at | other]));
        let edges = edges.filter(|[a, b]| a != b).map(|points| Edge {
            points,
            mark: HARD,
            ..Edge::default()
        });
        Self {
            points: points.collect(),
            sizes: vec![4; 6],
            corners,
            edges: edges.collect(),
            uvs: flat(WHOLE.repeat(6)),
            ..Self::default()
        }
    }

    /// A flat piece that lies around the origin and faces up: from left to right and from back
    /// to front. Empty when a size is not above zero.
    #[must_use]
    pub fn plane(size: [f32; 2]) -> Self {
        if !size.iter().all(|x| usable(*x)) {
            return Self::default();
        }
        let [x, z] = size.map(|x| x / 2.0);
        Self {
            points: vec![[-x, 0.0, -z], [-x, 0.0, z], [x, 0.0, z], [x, 0.0, -z]],
            sizes: vec![4],
            corners: vec![0, 1, 2, 3],
            uvs: flat(WHOLE.to_vec()),
            ..Self::default()
        }
    }

    /// A ball around the origin, made of `around` pieces around (3 to 1024) and `up` from bottom
    /// to top (2 to 1024). The middle of a picture on it faces the front, +z. Empty when the
    /// radius is not above zero.
    #[must_use]
    pub fn ball(radius: f32, around: u32, up: u32) -> Self {
        if !usable(radius) {
            return Self::default();
        }
        let (around, up) = (around.clamp(3, 1024), up.clamp(2, 1024));
        let toward = |row: u32, column: u32| {
            let down = PI * f64::from(row) / f64::from(up);
            // Exactly zero at both ends, so that all points there are one.
            let wide = if row.is_multiple_of(up) {
                0.0
            } else {
                sin(down)
            };
            let turn = 2.0 * PI * f64::from(column % around) / f64::from(around);
            [-wide * sin(turn), cos(down), -wide * cos(turn)]
        };
        let last = 1 + (up - 1) * around;
        let number = |row: u32, column: u32| match row {
            0 => 0,
            _ if row == up => last,
            _ => 1 + (row - 1) * around + column % around,
        };
        let rows = (1..up).flat_map(|row| (0..around).map(move |column| (row, column)));
        let points = std::iter::once((0, 0)).chain(rows).chain([(up, 0)]);
        let points = points.map(|(row, column)| {
            let toward = toward(row, column);
            toward.map(|x| (x * f64::from(radius)) as f32)
        });
        let mut ball = Self {
            points: points.collect(),
            ..Self::default()
        };
        let mut uvs = Vec::new();
        for row in 0..up {
            for column in 0..around {
                // The last column is the first again, only with the other edge of the picture.
                let mut face = vec![(row, column), (row + 1, column)];
                face.extend((row + 1 < up).then_some((row + 1, column + 1)));
                if row + 1 == up {
                    face[1].1 += 1;
                }
                face.extend((row > 0).then_some((row, column + 1)));
                ball.sizes.push(face.len() as u32);
                for (row, column) in face {
                    ball.corners.push(number(row, column));
                    ball.normals.push(toward(row, column).map(|x| x as f32));
                    uvs.push([column as f32 / around as f32, row as f32 / up as f32]);
                }
            }
        }
        ball.uvs = flat(uvs);
        ball
    }
}

fn flat(at: Vec<[f32; 2]>) -> Vec<Uv> {
    let name = "uv".into();
    vec![Uv { name, at }]
}

fn usable(size: f32) -> bool {
    size.is_finite() && size > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use kino_math::{dot, length, subtract};

    /// Everything that has to be true of any shape. Gives the volume inside.
    fn volume(mesh: &Mesh) -> f64 {
        assert!(!mesh.points.is_empty());
        assert_eq!(mesh.normals.len(), mesh.points.len());
        assert_eq!(mesh.uvs.len(), mesh.points.len());
        let wide = |list: &[[f32; 3]], i: u32| list[i as usize].map(f64::from);
        for normal in &mesh.normals {
            assert!((length(normal.map(f64::from)) - 1.0).abs() < 1e-6);
        }
        for uv in mesh.uvs.iter().flatten() {
            assert!((0.0..=1.0).contains(uv));
        }
        let mut six = 0.0;
        for triangle in &mesh.triangles {
            let [a, b, c] = triangle.map(|i| wide(&mesh.points, i));
            let front = cross(subtract(b, a), subtract(c, a));
            for corner in triangle {
                assert!(
                    dot(front, wide(&mesh.normals, *corner)) > 0.0,
                    "{triangle:?}"
                );
            }
            six += dot(a, cross(b, c));
        }
        six / 6.0
    }

    #[test]
    fn a_box_is_as_large_as_it_says() {
        for size in [[1.0, 1.0, 1.0], [0.01, 2.0, 300.0], [1.4, 0.3, 7.0]] {
            let mesh = block(size);
            assert_eq!((mesh.points.len(), mesh.triangles.len()), (24, 12));
            let expected: f64 = size.map(f64::from).iter().product();
            assert!((volume(&mesh) / expected - 1.0).abs() < 1e-6, "{size:?}");
        }
    }

    #[test]
    fn a_ball_is_nearly_as_large_as_a_round_one() {
        for (radius, around, up) in [(0.001, 256, 128), (1.0, 64, 200), (50.0, 100, 64)] {
            let mesh = ball(radius, around, up);
            assert_eq!(mesh.triangles.len() as u32, 2 * around * (up - 1));
            let round = 4.0 / 3.0 * PI * f64::from(radius) * f64::from(radius) * f64::from(radius);
            let part = volume(&mesh) / round;
            assert!((0.99..1.0).contains(&part), "{part}");
        }
        assert_eq!(ball(1.0, 0, 0), ball(1.0, 3, 2));
        assert_eq!(ball(1.0, 5000, 3), ball(1.0, 1024, 3));
        volume(&ball(1.0, 3, 2));
    }

    #[test]
    fn a_plane_faces_up_and_shows_a_picture_the_right_way_round() {
        let mesh = plane([4.0, 2.0]);
        volume(&mesh);
        assert_eq!(mesh.triangles.len(), 2);
        let corners: Vec<_> = mesh.points.iter().zip(&mesh.uvs).collect();
        assert!(corners.contains(&(&[-2.0, 0.0, -1.0], &[0.0, 0.0])));
        assert!(corners.contains(&(&[2.0, 0.0, 1.0], &[1.0, 1.0])));
    }

    #[test]
    fn a_size_that_is_none_gives_an_empty_shape() {
        for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(block([1.0, bad, 1.0]), Mesh::default());
            assert_eq!(ball(bad, 8, 8), Mesh::default());
            assert_eq!(plane([bad, 1.0]), Mesh::default());
        }
    }
}
