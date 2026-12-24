//! Colours in different spaces. In between they are how much light that is, in the primaries of
//! ACEScg.

use std::sync::LazyLock;

use crate::pow;

/// Three rows of a matrix.
pub type Rows = [[f64; 3]; 3];

/// Where red, green, blue and white are, as CIE x and y.
pub type Primaries = [[f64; 2]; 4];

const D65: [f64; 2] = [0.3127, 0.3290];
const ACES_WHITE: [f64; 2] = [0.321_68, 0.337_67];
/// Those of sRGB as well.
pub const REC709: Primaries = [[0.64, 0.33], [0.3, 0.6], [0.15, 0.06], D65];
const P3: Primaries = [[0.68, 0.32], [0.265, 0.69], [0.15, 0.06], D65];
/// Those of ACEScg.
pub const AP1: Primaries = [[0.713, 0.293], [0.165, 0.83], [0.128, 0.044], ACES_WHITE];
/// Those of files made by the rules of ACES, which hold every colour there is.
pub const AP0: Primaries = [[0.7347, 0.2653], [0.0, 1.0], [0.0001, -0.077], ACES_WHITE];

/// From XYZ to what the three cones of an eye see, sharpened (Bradford).
pub const CONES: Rows = [
    [0.8951, 0.2664, -0.1614],
    [-0.7502, 1.7135, 0.0367],
    [0.0389, -0.0685, 1.0296],
];

/// `v` after it went through the matrix.
#[must_use]
pub fn through(m: &Rows, v: [f64; 3]) -> [f64; 3] {
    m.map(|row| crate::dot(row, v))
}

/// Both matrices in one: first `b` and then `a`.
#[must_use]
pub fn after(a: &Rows, b: &Rows) -> Rows {
    let columns = [0, 1, 2].map(|i| through(a, b.map(|row| row[i])));
    [0, 1, 2].map(|i| columns.map(|column| column[i]))
}

/// The matrix that undoes `m`.
#[must_use]
pub fn back(m: &Rows) -> Rows {
    let [a, b, c] = *m;
    let columns = [crate::cross(b, c), crate::cross(c, a), crate::cross(a, b)];
    let all = crate::dot(a, columns[0]);
    [0, 1, 2].map(|i| columns.map(|column| column[i] / all))
}

/// The matrix that only makes every row so many times larger.
#[must_use]
pub fn scaled(m: &Rows, by: [f64; 3]) -> Rows {
    [0, 1, 2].map(|i| m[i].map(|x| x * by[i]))
}

/// The XYZ of a white with a brightness of 1.
#[must_use]
pub fn white([x, y]: [f64; 2]) -> [f64; 3] {
    [x / y, 1.0, (1.0 - x - y) / y]
}

/// From a colour with these primaries to XYZ.
#[must_use]
pub fn to_xyz([r, g, b, w]: Primaries) -> Rows {
    let all = [r, g, b].map(|[x, y]| [x, y, 1.0 - x - y]);
    let rows: Rows = [0, 1, 2].map(|i| all.map(|one| one[i]));
    let each = through(&back(&rows), white(w));
    rows.map(|row| [row[0] * each[0], row[1] * each[1], row[2] * each[2]])
}

/// From one set of primaries to another. White stays white.
#[must_use]
pub fn between(from: Primaries, to: Primaries) -> Rows {
    let [a, b] = [from, to].map(|one| through(&CONES, white(one[3])));
    let adapt = scaled(&CONES, [b[0] / a[0], b[1] / a[1], b[2] / a[2]]);
    let adapt = after(&back(&CONES), &adapt);
    after(&back(&to_xyz(to)), &after(&adapt, &to_xyz(from)))
}

/// How much light that is which a screen makes of `x`: the curve of sRGB (IEC 61966-2-1).
#[must_use]
pub fn light(x: f64) -> f64 {
    if x <= 0.040_45 {
        x / 12.92
    } else {
        pow((x + 0.055) / 1.055, 2.4)
    }
}

/// What a screen needs to make that much light.
#[must_use]
pub fn on_screen(light: f64) -> f64 {
    // Where `light` changes over, so that there and back is always the same.
    if light <= 0.040_45 / 12.92 {
        12.92 * light
    } else {
        1.055 * pow(light, 1.0 / 2.4) - 0.055
    }
}

/// What the three numbers of a colour mean.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    /// What an ordinary screen gets, from 0 to 1.
    Srgb,
    /// The same for a screen with stronger red and green (Display P3).
    P3,
    /// How much light, in the primaries of sRGB.
    Linear,
    /// How much light, in the primaries that everything is calculated in.
    Acescg,
}

/// To ACEScg and back, from the primaries of sRGB and of P3.
static WAYS: LazyLock<[[Rows; 2]; 2]> =
    LazyLock::new(|| [REC709, P3].map(|one| [between(one, AP1), between(AP1, one)]));

impl Space {
    /// All of them, with the names they have in files.
    pub const ALL: [(&str, Self); 4] = [
        ("srgb", Self::Srgb),
        ("p3", Self::P3),
        ("acescg", Self::Acescg),
        ("linear", Self::Linear),
    ];

    /// The one with this name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let mut all = Self::ALL.into_iter();
        all.find(|(is, _)| *is == name).map(|(_, space)| space)
    }

    /// Whether the numbers are how much light that is, and not what a screen gets.
    #[must_use]
    pub fn is_light(self) -> bool {
        matches!(self, Self::Linear | Self::Acescg)
    }

    /// A colour in this space as ACEScg.
    #[must_use]
    pub fn to_acescg(self, v: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Srgb => through(&WAYS[0][0], v.map(light)),
            Self::P3 => through(&WAYS[1][0], v.map(light)),
            Self::Linear => through(&WAYS[0][0], v),
            Self::Acescg => v,
        }
    }

    /// ACEScg as a colour in this space. What does not fit in is below 0 or above 1.
    #[must_use]
    pub fn from_acescg(self, v: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Srgb => through(&WAYS[0][1], v).map(on_screen),
            Self::P3 => through(&WAYS[1][1], v).map(on_screen),
            Self::Linear => through(&WAYS[0][1], v),
            Self::Acescg => v,
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn near(a: [f64; 3], b: [f64; 3], by: f64) {
        assert!(
            a.iter().zip(b).all(|(a, b)| (a - b).abs() <= by),
            "{a:?} {b:?}"
        );
    }

    #[test]
    fn white_is_white_and_red_is_where_others_have_it() {
        for (_, space) in Space::ALL {
            near(space.to_acescg([1.0; 3]), [1.0; 3], 1e-6);
        }
        // CSS Color 4 has these for `color(display-p3 1 0 0)`, and OpenColorIO for ACEScg.
        let red = Space::Linear.from_acescg(Space::P3.to_acescg([1.0, 0.0, 0.0]));
        near(red, [1.224_94, -0.042_057, -0.019_638], 1e-4);
        let red = Space::Srgb.to_acescg([1.0, 0.0, 0.0]);
        near(red, [0.613_097, 0.070_194, 0.020_616], 1e-4);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(10_000))]
        #[test]
        fn there_and_back_is_the_same(v in prop::array::uniform3(0.0..1.0), at in 0_usize..4) {
            let space = Space::ALL[at].1;
            near(space.from_acescg(space.to_acescg(v)), v, 1e-9);
        }
    }
}
