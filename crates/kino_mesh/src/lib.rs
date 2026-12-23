//! Shapes: points in space and the triangles between them.

use std::f64::consts::PI;

use kino_math::{cos, cross, sin};

/// A shape. The first three lists are equally long: one entry for every point.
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

/// A box around the origin: width, height and depth. Every side takes a whole picture.
/// Empty when a size is not above zero.
#[must_use]
pub fn block(size: [f32; 3]) -> Mesh {
    let mut mesh = Mesh::default();
    if size.iter().all(|x| usable(*x)) {
        for side in 0..6 {
            let mut normal = [0.0; 3];
            normal[side / 2] = if side % 2 == 0 { 1.0 } else { -1.0 };
            mesh.add_side(size, normal);
        }
    }
    mesh
}

/// A flat piece that lies around the origin and faces up: from left to right and from back to
/// front. Empty when a size is not above zero.
#[must_use]
pub fn plane(size: [f32; 2]) -> Mesh {
    let mut mesh = Mesh::default();
    if size.iter().all(|x| usable(*x)) {
        mesh.add_side([size[0], 0.0, size[1]], [0.0, 1.0, 0.0]);
    }
    mesh
}

/// A ball around the origin, made of `around` pieces around (3 to 1024) and `up` from bottom
/// to top (2 to 1024). The middle of a picture on it faces the front, +z. Empty when the
/// radius is not above zero.
#[must_use]
pub fn ball(radius: f32, around: u32, up: u32) -> Mesh {
    let mut mesh = Mesh::default();
    if !usable(radius) {
        return mesh;
    }
    let (around, up) = (around.clamp(3, 1024), up.clamp(2, 1024));
    for row in 0..=up {
        let down = PI * f64::from(row) / f64::from(up);
        // Exactly zero at both ends, so that all points there are one.
        let wide = if row % up == 0 { 0.0 } else { sin(down) };
        for column in 0..=around {
            // The last column is the first again, only with the other edge of the picture.
            let turn = 2.0 * PI * f64::from(column % around) / f64::from(around);
            let normal = [-wide * sin(turn), cos(down), -wide * cos(turn)];
            let uv = [column as f32 / around as f32, row as f32 / up as f32];
            mesh.add_point(normal.map(|x| x * f64::from(radius)), normal, uv);
        }
    }
    for row in 0..up {
        for column in 0..around {
            let top = row * (around + 1) + column;
            let bottom = top + around + 1;
            if row + 1 < up {
                mesh.triangles.push([top, bottom, bottom + 1]);
            }
            if row > 0 {
                mesh.triangles.push([top, bottom + 1, top + 1]);
            }
        }
    }
    mesh
}

fn usable(size: f32) -> bool {
    size.is_finite() && size > 0.0
}

impl Mesh {
    /// The side of a box of this size that faces `normal`.
    fn add_side(&mut self, size: [f32; 3], normal: [f64; 3]) {
        let first = self.points.len() as u32;
        let up = if normal[1] == 0.0 {
            [0.0, 1.0, 0.0]
        } else {
            [0.0, 0.0, -normal[1]]
        };
        let right = cross(up, normal);
        for [u, v] in [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]] {
            let (x, y) = (2.0 * u - 1.0, 1.0 - 2.0 * v);
            let point = [0, 1, 2]
                .map(|i| f64::from(size[i]) / 2.0 * (normal[i] + right[i] * x + up[i] * y));
            self.add_point(point, normal, [u as f32, v as f32]);
        }
        let corner = |i| first + i;
        self.triangles.push([corner(0), corner(1), corner(2)]);
        self.triangles.push([corner(0), corner(2), corner(3)]);
    }

    fn add_point(&mut self, point: [f64; 3], normal: [f64; 3], uv: [f32; 2]) {
        self.points.push(point.map(|x| x as f32));
        self.normals.push(normal.map(|x| x as f32));
        self.uvs.push(uv);
    }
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
