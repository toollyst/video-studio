//! What the colors of a file are, going by what the file says.

use kino_math::color::{Space, light};
use kino_math::pow;
use kino_media::Marks;

/// How far a primary can be from where it should be, and light from what the curve makes of it.
/// A plain exponent of 2.2 is 0.0085 away from the curve of sRGB.
const NEAR: f64 = 0.002;

/// Red, green and blue of sRGB and of Display P3 in XYZ, for a white of D50 as in every profile.
const PRIMARIES: [(Space, [[f64; 3]; 3]); 2] = [
    (
        Space::Srgb,
        [
            [0.436_04, 0.222_44, 0.013_90],
            [0.385_10, 0.716_93, 0.097_08],
            [0.143_07, 0.060_62, 0.713_93],
        ],
    ),
    (
        Space::P3,
        [
            [0.515_12, 0.241_20, -0.001_05],
            [0.291_98, 0.692_25, 0.041_89],
            [0.157_10, 0.066_56, 0.784_07],
        ],
    ),
];

/// White, red, green and blue of sRGB as a PNG writes them.
const REC709: [u32; 8] = [
    31_270, 32_900, 64_000, 33_000, 30_000, 60_000, 15_000, 6_000,
];

/// What the colors of a file are, and whether that is only guessed. Of several marks the first one
/// that is known counts, in the order of the third edition of PNG. This order never changes: a
/// project does not write down what was guessed.
#[must_use]
pub fn said(marks: &Marks) -> (Space, bool) {
    let is = match marks.cicp {
        Some([1, 13, 0, 1]) => Some(Space::Srgb),
        Some([12, 13, 0, 1]) => Some(Space::P3),
        Some([1, 8, 0, 1]) => Some(Space::Linear),
        _ => match &marks.icc {
            // What comes after it is there for those who cannot read it.
            Some(icc) => profile(icc),
            None => simple(marks),
        },
    };
    (is.unwrap_or(Space::Srgb), is.is_none())
}

fn simple(marks: &Marks) -> Option<Space> {
    if marks.srgb {
        return Some(Space::Srgb);
    }
    // Light that comes from colors of its own is taken for the nearest that is known here.
    let same = |all: [u32; 8]| all.iter().zip(REC709).all(|(a, b)| a.abs_diff(b) <= 100);
    match marks.gamma {
        _ if !marks.primaries.is_none_or(same) => None,
        Some(100_000) => Some(Space::Linear),
        Some(45_455) => Some(Space::Srgb),
        _ => None,
    }
}

/// Which of ours a color profile is. Whatever else it does is not calculated.
fn profile(icc: &[u8]) -> Option<Space> {
    let tag = |name: &[u8; 4]| {
        let count = u32::from_be_bytes(*icc.get(128..)?.first_chunk()?) as usize;
        let mut all = icc.get(132..)?.as_chunks::<12>().0.iter().take(count);
        let row = all.find(|row| row.starts_with(name))?;
        let at = |i: usize| Some(u32::from_be_bytes(*row.get(i..)?.first_chunk()?) as usize);
        icc.get(at(4)?..at(4)?.checked_add(at(8)?)?)
    };
    let curves = |names: &[&[u8; 4]]| {
        let is = |light: fn(f64) -> f64| {
            let all = names.iter().map(|name| tag(name).and_then(Curve::read));
            all.into_iter()
                .all(|curve| curve.is_some_and(|curve| curve.is(light)))
        };
        match (is(light), is(|x| x)) {
            (true, _) => Some(true),
            (_, true) => Some(false),
            _ => None,
        }
    };
    if icc.get(16..20)? == b"GRAY" {
        let curved = curves(&[b"kTRC"])?;
        return Some(if curved { Space::Srgb } else { Space::Linear });
    }
    let color = |name: &[u8; 4]| {
        let numbers = tag(name)?.get(8..20)?.as_chunks::<4>().0;
        Some([0, 1, 2].map(|i| fixed(numbers[i])))
    };
    let colors = [color(b"rXYZ")?, color(b"gXYZ")?, color(b"bXYZ")?];
    let near = |wanted: &[[f64; 3]; 3]| {
        let mut all = colors.as_flattened().iter().zip(wanted.as_flattened());
        all.all(|(a, b)| (a - b).abs() <= NEAR)
    };
    let (space, _) = PRIMARIES.iter().find(|(_, wanted)| near(wanted))?;
    match (space, curves(&[b"rTRC", b"gTRC", b"bTRC"])?) {
        (space, true) => Some(*space),
        (Space::Srgb, false) => Some(Space::Linear),
        _ => None,
    }
}

fn fixed(bytes: [u8; 4]) -> f64 {
    f64::from(i32::from_be_bytes(bytes)) / 65536.0
}

/// How much light a number of a profile is.
enum Curve {
    Table(Vec<u16>),
    /// An exponent, and then a, b, c, d, e and f as the format calls them.
    Formula([f64; 7]),
}

impl Curve {
    fn read(tag: &[u8]) -> Option<Self> {
        let numbers = tag.get(12..)?;
        let exponent = |g| Self::Formula([g, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0]);
        if tag.starts_with(b"curv") {
            let count = u32::from_be_bytes(*tag.get(8..)?.first_chunk()?) as usize;
            let numbers = numbers.as_chunks::<2>().0.get(..count)?;
            let numbers: Vec<_> = numbers.iter().map(|x| u16::from_be_bytes(*x)).collect();
            return Some(match numbers[..] {
                [] => exponent(1.0),
                [g] => exponent(f64::from(g) / 256.0),
                _ => Self::Table(numbers),
            });
        }
        if !tag.starts_with(b"para") {
            return None;
        }
        let kind = u16::from_be_bytes(*tag.get(8..)?.first_chunk()?);
        let count = *[1, 3, 4, 5, 7].get(usize::from(kind))?;
        let is = numbers.as_chunks::<4>().0.get(..count)?;
        let is = |i: usize| is.get(i).map_or(0.0, |x| fixed(*x));
        let [g, a, b, c, d] = [0, 1, 2, 3, 4].map(is);
        Some(match kind {
            0 => exponent(g),
            1 => Self::Formula([g, a, b, 0.0, -b / a, 0.0, 0.0]),
            2 => Self::Formula([g, a, b, 0.0, -b / a, c, c]),
            _ => Self::Formula([g, a, b, c, d, is(5), is(6)]),
        })
    }

    fn at(&self, x: f64) -> f64 {
        match self {
            Self::Table(all) => {
                let at = x * (all.len() - 1) as f64;
                let below = (at as usize).min(all.len() - 2);
                let [a, b] = [all[below], all[below + 1]].map(|y| f64::from(y) / 65535.0);
                a + (b - a) * (at - below as f64)
            }
            Self::Formula([g, a, b, c, d, e, f]) => {
                if x >= *d {
                    pow((a * x + b).max(0.0), *g) + e
                } else {
                    c * x + f
                }
            }
        }
    }

    fn is(&self, light: fn(f64) -> f64) -> bool {
        let mut all = (0..=255).map(|x| f64::from(x) / 255.0);
        all.all(|x| (self.at(x) - light(x)).abs() <= NEAR)
    }
}
