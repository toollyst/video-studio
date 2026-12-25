use crate::{atan2, cos, sin, sqrt};

/// `a` and `b` together.
#[must_use]
pub fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The way from `b` to `a`.
#[must_use]
pub fn subtract(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// How far `a` reaches along `b`, times the length of `b`.
#[must_use]
pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// At right angles to both. When `a` points right and `b` up, it points at the viewer.
#[must_use]
pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// How long `a` is.
#[must_use]
pub fn length(a: [f64; 3]) -> f64 {
    sqrt(dot(a, a))
}

/// The direction of `a`, with length 1. `None` when it has none.
#[must_use]
pub fn unit(a: [f64; 3]) -> Option<[f64; 3]> {
    let length = length(a);
    (length > 0.0 && length.is_finite()).then(|| a.map(|x| x / length))
}

/// A cubic Bézier curve: where it begins, its two handles, and where it ends.
pub type Bezier = [[f64; 3]; 4];

/// The place on a curve at `u`, from 0 at its beginning to 1 at its end.
#[must_use]
pub fn on_curve([a, b, c, d]: &Bezier, u: f64) -> [f64; 3] {
    let v = 1.0 - u;
    [0, 1, 2].map(|i| {
        v * v * v * a[i] + 3.0 * v * v * u * b[i] + 3.0 * v * u * u * c[i] + u * u * u * d[i]
    })
}

/// The two parts of a curve before and after `u`. Together they are the same one (de Casteljau).
#[must_use]
pub fn split([a, b, c, d]: Bezier, u: f64) -> [Bezier; 2] {
    let between = |a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * u);
    let (ab, bc, cd) = (between(a, b), between(b, c), between(c, d));
    let (abc, bcd) = (between(ab, bc), between(bc, cd));
    let middle = between(abc, bcd);
    [[a, ab, abc, middle], [middle, bcd, cd, d]]
}

/// A turn in space: `[x, y, z, w]`. Its length does not matter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quat(pub [f64; 4]);

impl Quat {
    /// A turn around `axis` by `angle`, counterclockwise when the axis points at the viewer.
    /// `None` when the axis has no direction.
    #[must_use]
    pub fn about(axis: [f64; 3], angle: f64) -> Option<Self> {
        let [x, y, z] = unit(axis)?;
        let s = sin(angle / 2.0);
        Some(Self([x * s, y * s, z * s, cos(angle / 2.0)]))
    }

    /// The turn back.
    #[must_use]
    pub fn back(self) -> Self {
        let [x, y, z, w] = self.0;
        Self([-x, -y, -z, w])
    }

    /// The same turn `much` times as far, the nearer way around. All of it is 1, and none is 0.
    #[must_use]
    pub fn times(self, much: f64) -> Self {
        let Some(Self([x, y, z, w])) = self.unit() else {
            return self;
        };
        let sign = if w < 0.0 { -1.0 } else { 1.0 };
        let axis = [x, y, z].map(|x| x * sign);
        let Some([x, y, z]) = unit(axis) else {
            return Self([0.0, 0.0, 0.0, 1.0]);
        };
        let half = atan2(length(axis), w * sign) * much;
        let s = sin(half);
        Self([x * s, y * s, z * s, cos(half)])
    }

    /// The same turn with length 1. `None` when its length is zero.
    #[must_use]
    pub fn unit(self) -> Option<Self> {
        let largest = self
            .0
            .iter()
            .fold(0.0_f64, |most, part| most.max(part.abs()));
        // First about 1, so that the squares neither vanish nor overflow.
        let near = self.0.map(|part| part / largest);
        let length = sqrt(near.iter().map(|part| part * part).sum());
        (largest > 0.0 && length.is_finite()).then(|| Self(near.map(|part| part / length)))
    }

    /// Where `v` is after the turn, as exact as `v` itself. It stays when the length is zero.
    #[must_use]
    pub fn turn(self, v: [f64; 3]) -> [f64; 3] {
        let Some(Self([x, y, z, w])) = self.unit() else {
            return v;
        };
        let axis = [x, y, z];
        let side = cross(axis, v);
        add(
            v,
            add(side.map(|x| x * w), cross(axis, side)).map(|x| x * 2.0),
        )
    }

    /// Where the three axes point after the turn. `None` when its length is zero.
    #[must_use]
    pub fn to_mat3(self) -> Option<Mat3> {
        Some(Mat3(self.to_axes()?.map(|column| column.map(|x| x as f32))))
    }

    /// The same, for calculating further.
    #[must_use]
    pub fn to_axes(self) -> Option<[[f64; 3]; 3]> {
        let length = sqrt(self.0.iter().map(|part| part * part).sum());
        if !(length > 0.0 && length.is_finite()) {
            return None;
        }
        let [x, y, z, w] = self.0.map(|part| part / length);
        Some([
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y + w * z),
                2.0 * (x * z - w * y),
            ],
            [
                2.0 * (x * y - w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z + w * x),
            ],
            [
                2.0 * (x * z + w * y),
                2.0 * (y * z - w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ])
    }

    /// The turn after which the three axes point there: what [`Quat::to_axes`] is the way back
    /// of. `None` when that is no turn.
    #[must_use]
    pub fn from_axes([x, y, z]: [[f64; 3]; 3]) -> Option<Self> {
        // Each row is the turn times one of its own parts. The one with the largest is exact.
        let [xy, xz, yz] = [x[1] + y[0], x[2] + z[0], y[2] + z[1]];
        let [wx, wy, wz] = [y[2] - z[1], z[0] - x[2], x[1] - y[0]];
        let rows = [
            [1.0 + x[0] - y[1] - z[2], xy, xz, wx],
            [xy, 1.0 - x[0] + y[1] - z[2], yz, wy],
            [xz, yz, 1.0 - x[0] - y[1] + z[2], wz],
            [wx, wy, wz, 1.0 + x[0] + y[1] + z[2]],
        ];
        let largest = (1..4).fold(0, |best, i| {
            if rows[i][i] > rows[best][best] {
                i
            } else {
                best
            }
        });
        Self(rows[largest]).unit()
    }
}

/// `a * b` turns by `b` first, then by `a`.
impl std::ops::Mul for Quat {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        let ([ax, ay, az, aw], [bx, by, bz, bw]) = (self.0, other.0);
        Self([
            aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz,
        ])
    }
}

/// Turning and size in one: where a thing's own x, y and z axes point and how long they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat3(pub [[f32; 3]; 3]);

impl Mat3 {
    /// Changes nothing.
    pub const IDENTITY: Self = Self([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);

    /// The three axes, for calculating further.
    #[must_use]
    pub fn columns(self) -> [[f64; 3]; 3] {
        self.0.map(|column| column.map(f64::from))
    }

    /// How many times larger the volume gets. Zero when it is flat, below zero when mirrored.
    #[must_use]
    pub fn determinant(self) -> f64 {
        let [x, y, z] = self.columns();
        dot(x, cross(y, z))
    }

    /// What directions at right angles to a surface are multiplied by, so that they stay so.
    /// The lengths they get mean nothing.
    #[must_use]
    pub fn cofactors(self) -> [[f64; 3]; 3] {
        let [x, y, z] = self.columns();
        [cross(y, z), cross(z, x), cross(x, y)]
    }

    /// Rows and columns swapped. For a turn without size, that is the turn back.
    #[must_use]
    pub fn transposed(self) -> Self {
        let [x, y, z] = self.0;
        Self([[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]])
    }
}

impl Default for Mat3 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// `a * b` does `b` first, then `a`.
impl std::ops::Mul for Mat3 {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        let rows = self.transposed().columns();
        let columns = other.columns();
        Self(columns.map(|column| rows.map(|row| dot(row, column) as f32)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{atan, atan2, tan};
    use proptest::prelude::*;
    use std::f64::consts::PI;

    fn close(a: Mat3, b: Mat3) -> bool {
        let pairs = a.0.into_iter().flatten().zip(b.0.into_iter().flatten());
        pairs.into_iter().all(|(a, b)| (a - b).abs() < 1e-5)
    }

    #[test]
    fn a_quarter_turn_around_y_brings_z_to_x() {
        let turn = Quat::about([0.0, 2.0, 0.0], PI / 2.0).unwrap();
        let expected = Mat3([[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]]);
        assert!(close(turn.to_mat3().unwrap(), expected));
    }

    #[test]
    fn nothing_comes_from_no_direction() {
        assert_eq!(Quat::about([0.0; 3], 1.0), None);
        assert_eq!(Quat([0.0; 4]).to_mat3(), None);
        assert_eq!(Quat([0.0; 4]).unit(), None);
        assert_eq!(Quat([0.0, f64::NAN, 0.0, 1.0]).unit(), None);
        assert_eq!(
            Quat([0.0, 1e-200, 0.0, 0.0]).unit(),
            Some(Quat([0., 1., 0., 0.]))
        );
        assert_eq!(unit([f64::NAN, 0.0, 1.0]), None);
    }

    #[test]
    fn a_mirrored_size_is_below_zero() {
        let size = Mat3([[-2.0, 0.0, 0.0], [0.0, 3.0, 0.0], [0.0, 0.0, 4.0]]);
        assert_eq!(size.determinant(), -24.0);
        assert_eq!(
            size.cofactors(),
            [[12., 0., 0.], [0., -8., 0.], [0., 0., -6.]]
        );
    }

    proptest! {
        #[test]
        fn angles_come_back(angle in -1.5_f64..1.5) {
            prop_assert!((atan(tan(angle)) - angle).abs() < 1e-12);
            prop_assert!((atan2(sin(angle), cos(angle)) - angle).abs() < 1e-12);
        }

        #[test]
        fn turning_twice_is_the_product(
            a in prop::array::uniform3(-1.0_f64..1.0), b in prop::array::uniform3(-1.0_f64..1.0),
            by in prop::array::uniform2(-7.0_f64..7.0),
        ) {
            prop_assume!(length(a) > 0.01 && length(b) > 0.01);
            let (a, b) = (Quat::about(a, by[0]).unwrap(), Quat::about(b, by[1]).unwrap());
            let (one, two) = (a.to_mat3().unwrap(), b.to_mat3().unwrap());
            prop_assert!(close((a * b).to_mat3().unwrap(), one * two));
            prop_assert!(close(one * one.transposed(), Mat3::IDENTITY));
            // A point turned by itself, and by a turn of another length, is where the axes say.
            let v = [3.0, -700.0, 20.0];
            let there = Quat((a * b).0.map(|part| part * 5.0)).turn(v);
            let same = a.turn(b.turn(v));
            prop_assert!(length(subtract(there, same)) < 1e-11);
            let [x, y, z] = (a * b).to_mat3().unwrap().columns();
            let axes = [0, 1, 2].map(|i| x[i] * v[0] + y[i] * v[1] + z[i] * v[2]);
            prop_assert!(length(subtract(there, axes)) < 1e-3);
            prop_assert!(length(subtract(a.back().turn(a.turn(v)), v)) < 1e-11);
            prop_assert!((one.determinant() - 1.0).abs() < 1e-6);
            let axes = a.to_axes().unwrap();
            let again = Quat::from_axes(axes).unwrap().to_axes().unwrap();
            let other = axes.iter().flatten().zip(again.iter().flatten());
            prop_assert!(other.into_iter().all(|(a, b)| (a - b).abs() < 1e-14));
        }
    }
}
