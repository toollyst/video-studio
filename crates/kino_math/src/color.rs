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

/// The XYZ of what glows at this temperature, in kelvins. With a `tint` above 0 it is greener, and
/// with one below more magenta.
#[must_use]
pub fn white_of(kelvin: f64, tint: f64) -> [f64; 3] {
    let ([u, v], [a, b]) = (glow(kelvin), glow(kelvin + 1.0));
    // Colder is to the left, so this points up.
    let (across, up) = (b - v, u - a);
    // The hottest are all at the same place.
    let far = crate::sqrt(across * across + up * up);
    let by = if far > 0.0 { tint / 3000.0 / far } else { 0.0 };
    let (u, v) = (u + across * by, v + up * by);
    let all = 2.0 * u - 8.0 * v + 4.0;
    white([3.0 * u / all, 2.0 * v / all])
}

/// Where the light of something that glows is, as u and v of 1960. The formula is from M.
/// Krystek, "An algorithm to calculate correlated colour temperature", 1985.
fn glow(t: f64) -> [f64; 2] {
    let u = (0.860_117_757 + 1.541_182_54e-4 * t + 1.286_412_12e-7 * t * t)
        / (1.0 + 8.424_202_35e-4 * t + 7.081_451_63e-7 * t * t);
    let v = (0.317_398_726 + 4.228_062_45e-5 * t + 4.204_816_91e-8 * t * t)
        / (1.0 - 2.897_418_16e-5 * t + 1.614_560_53e-7 * t * t);
    [u, v]
}

/// How much of red, green and blue a light has that glows at this temperature, in ACEScg and with
/// a brightness of 1. At 6500 it is white, as for whoever sets what is to look white. It is exact
/// from 1000 to 20000, and a little off for what is colder or hotter.
#[must_use]
pub fn warm(kelvin: f64) -> [f64; 3] {
    let (own, own_to_xyz) = ([1.0; 3], to_xyz(AP1));
    let [is, white] = [kelvin, 6500.0].map(|t| through(&CONES, white_of(t, 0.0)));
    let to_cones = after(&CONES, &own_to_xyz);
    let cones = through(&to_cones, own);
    let light = [0, 1, 2].map(|i| cones[i] * is[i] / white[i]);
    let light = through(&back(&to_cones), light).map(|x| x.max(0.0));
    let bright = crate::dot(own_to_xyz[1], light);
    light.map(|x| x / bright)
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

    /// Where the light of black bodies is, from Planck's law and the observer of 1931, by steps of
    /// one nanometer. Within how much of these the formula is that everybody uses for it.
    #[test]
    fn a_warm_light_is_where_a_black_body_is() {
        for (kelvin, x, y, by) in [
            (1000.0, 0.6528, 0.3445, 0.001),
            (1500.0, 0.5857, 0.3931, 0.001),
            (2000.0, 0.5267, 0.4133, 0.001),
            (2700.0, 0.4599, 0.4106, 0.001),
            (3200.0, 0.4234, 0.3990, 0.001),
            (4000.0, 0.3804, 0.3767, 0.001),
            (5000.0, 0.3451, 0.3516, 0.001),
            (6500.0, 0.3135, 0.3236, 0.001),
            (10000.0, 0.2806, 0.2883, 0.001),
            (20000.0, 0.2565, 0.2576, 0.001),
        ] {
            let [a, b, c] = white_of(kelvin, 0.0);
            let all = a + b + c;
            let off = (a / all - x).abs().max((b / all - y).abs());
            assert!(off < by, "{kelvin}: {} {}, not {x} {y}", a / all, b / all);
            // As bright as a white one, and nothing below 0.
            let is = warm(kelvin);
            assert!((crate::dot(to_xyz(AP1)[1], is) - 1.0).abs() < 1e-9);
            assert!(is.iter().all(|x| *x >= 0.0), "{is:?}");
        }
        near(warm(6500.0), [1.0; 3], 1e-9);
        // What nobody has ever seen is a light too.
        for kelvin in [1.0, 300.0, 999.0, 1e5, 1e9, 1e30] {
            let is = warm(kelvin);
            assert!(
                is.iter().all(|x| (0.0..100.0).contains(x)),
                "{kelvin}: {is:?}"
            );
        }
        // Warm is red and cold is blue.
        let [warm, cold] = [warm(2700.0), warm(12_000.0)];
        assert!(warm[0] > 1.4 && warm[2] < 0.4, "{warm:?}");
        assert!(cold[0] < 0.9 && cold[2] > 1.3, "{cold:?}");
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
