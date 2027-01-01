//! How different two pictures look to somebody who sees one right after the other.
//!
//! This is FLIP, written after the paper: Andersson, Nilsson, Akenine-Möller, Oskarsson, Åström,
//! Fairchild, "FLIP: A Difference Evaluator for Alternating Images", 2020. It sees colors as
//! blurred as an eye does from so far away, and counts more where an edge or a point comes or goes.

use std::f64::consts::PI;

use kino_gpu::Picture;
use kino_math::{exp, pow, sqrt};

type Three = [f64; 3];

/// From light in the primaries of sRGB to XYZ, and from there back. These are the numbers of the
/// paper.
const XYZ: [Three; 3] = [
    [
        10_135_552.0 / 24_577_794.0,
        8_788_810.0 / 24_577_794.0,
        4_435_075.0 / 24_577_794.0,
    ],
    [
        2_613_072.0 / 12_288_897.0,
        8_788_810.0 / 12_288_897.0,
        887_015.0 / 12_288_897.0,
    ],
    [
        1_425_312.0 / 73_733_382.0,
        8_788_810.0 / 73_733_382.0,
        70_074_185.0 / 73_733_382.0,
    ],
];

/// How an eye blurs what is bright, what is red or green, and what is blue or yellow: twice how
/// high and how wide.
const EYE: [[[f64; 2]; 2]; 3] = [
    [[1.0, 0.0047], [0.0, 1e-5]],
    [[1.0, 0.0053], [0.0, 1e-5]],
    [[34.1, 0.04], [13.5, 0.025]],
];
/// How wide in degrees what is that an eye finds at an edge.
const EDGE: f64 = 0.082;
/// How steep differences of colors count, and where the small ones end that count nearly all.
const STEEP: f64 = 0.7;
const SMALL: [f64; 2] = [0.4, 0.95];

/// How different they look, as the mean of all points: 0 is the same, and 1 as much as can be.
/// One degree of what somebody sees has so many points. They have to be of the same size.
pub fn difference(one: &Picture, other: &Picture, per_degree: f64) -> f64 {
    if one == other || one.rgba.is_empty() {
        return 0.0;
    }
    let (wide, high) = (one.width as usize, one.height as usize);
    let [a, b] = [one, other].map(|picture| Seen::of(picture, [wide, high], per_degree));
    let most = pow(far(hunted([0.0, 1.0, 0.0]), hunted([0.0, 0.0, 1.0])), STEEP);
    let [end, much] = [SMALL[0] * most, SMALL[1]];
    let mut sum = 0.0;
    for i in 0..wide * high {
        let color = pow(far(a.colors[i], b.colors[i]), STEEP);
        let color = match color < end {
            true => color * much / end,
            false => much + (color - end) / (most - end) * (1.0 - much),
        };
        let other = |of: fn(&Seen) -> &Vec<f64>| (of(&a)[i] - of(&b)[i]).abs();
        let found = other(|is| &is.edges).max(other(|is| &is.points));
        let found = sqrt(found / sqrt(2.0)).min(1.0);
        sum += pow(color.clamp(0.0, 1.0), 1.0 - found);
    }
    sum / (wide * high) as f64
}

/// What an eye makes of a picture.
struct Seen {
    /// L*, a* and b*, as blurred as an eye sees them.
    colors: Vec<Three>,
    /// How much of an edge there is at each point, and how much of a point.
    edges: Vec<f64>,
    points: Vec<f64>,
}

impl Seen {
    fn of(picture: &Picture, size: [usize; 2], per_degree: f64) -> Self {
        let light: Vec<f64> = (0..=255).map(|x| light(f64::from(x) / 255.0)).collect();
        let points = picture.rgba.as_chunks::<4>().0.iter();
        let opponent: Vec<Three> = points
            .map(|[r, g, b, _]| opponent(xyz([r, g, b].map(|x| light[usize::from(*x)]))))
            .collect();
        let plane = |i: usize| opponent.iter().map(|point| point[i]).collect::<Vec<_>>();
        let widest = EYE
            .iter()
            .flatten()
            .fold(0.0, |most: f64, of| most.max(of[1]));
        let reach = (3.0 * sqrt(widest / (2.0 * PI * PI)) * per_degree).ceil() as i64;
        let blurred = [0, 1, 2].map(|i| {
            let plane = plane(i);
            let (mut all, mut sum) = (vec![0.0; plane.len()], 0.0);
            for [high, wide] in EYE[i].into_iter().filter(|[high, _]| *high > 0.0) {
                let bell: Vec<_> = (-reach..=reach)
                    .map(|x| {
                        let x = x as f64 / per_degree;
                        exp(-PI * PI * x * x / wide)
                    })
                    .collect();
                // The two of one color are added as they are, and only then is all of it 1.
                let (height, own) = (high * sqrt(PI / wide), bell.iter().sum::<f64>());
                let part = over(&plane, size, [&bell, &bell]);
                sum += height * own * own;
                all.iter_mut()
                    .zip(part)
                    .for_each(|(all, x)| *all += height * x);
            }
            all.iter_mut().for_each(|x| *x /= sum);
            all
        });
        let colors = (0..opponent.len())
            .map(|i| {
                let light = rgb(from_opponent([0, 1, 2].map(|at| blurred[at][i])));
                hunted(light.map(|x| x.clamp(0.0, 1.0)))
            })
            .collect();
        // What is bright from 0 to 1.
        let bright: Vec<_> = plane(0).iter().map(|y| (y + 16.0) / 116.0).collect();
        let wide = 0.5 * EDGE * per_degree;
        let reach = (3.0 * wide).ceil() as i64;
        let along: Vec<_> = (-reach..=reach).map(|x| x as f64).collect();
        let bell: Vec<_> = along
            .iter()
            .map(|x| exp(-x * x / (2.0 * wide * wide)))
            .collect();
        let with = |by: &dyn Fn(f64) -> f64| -> Vec<f64> {
            along
                .iter()
                .zip(&bell)
                .map(|(x, bell)| by(*x) * bell)
                .collect()
        };
        let edge = evened(&with(&|x| -x));
        let point = evened(&with(&|x| x * x / (wide * wide) - 1.0));
        let bell = evened(&bell);
        let found = |way: &[f64]| -> Vec<f64> {
            let [x, y] = [[way, &*bell], [&*bell, way]].map(|both| over(&bright, size, both));
            x.iter().zip(y).map(|(x, y)| sqrt(x * x + y * y)).collect()
        };
        Self {
            colors,
            edges: found(&edge),
            points: found(&point),
        }
    }
}

/// What is above 0 is together 1, and what is below -1.
fn evened(all: &[f64]) -> Vec<f64> {
    let sum = |sign: f64| all.iter().map(|x| (x * sign).max(0.0)).sum::<f64>();
    let [more, less] = [1.0, -1.0].map(sum);
    all.iter()
        .map(|x| x / if *x > 0.0 { more } else { less })
        .collect()
}

/// Every point as the sum of those around it, each as much as the two lists say: along the rows,
/// and then along the columns. Beyond an edge there is what is at it.
fn over(plane: &[f64], [wide, high]: [usize; 2], [across, down]: [&[f64]; 2]) -> Vec<f64> {
    let at = |i: usize, k: usize, reach: usize, end: usize| (i + k).saturating_sub(reach).min(end);
    let mut rows = Vec::with_capacity(plane.len());
    let reach = across.len() / 2;
    for row in plane.chunks_exact(wide) {
        rows.extend((0..wide).map(|x| {
            let all = across.iter().enumerate();
            all.map(|(k, much)| much * row[at(x, k, reach, wide - 1)])
                .sum::<f64>()
        }));
    }
    let reach = down.len() / 2;
    let mut all = vec![0.0; plane.len()];
    for (y, to) in all.chunks_exact_mut(wide).enumerate() {
        for (k, much) in down.iter().enumerate() {
            let from = at(y, k, reach, high - 1) * wide;
            to.iter_mut()
                .zip(&rows[from..from + wide])
                .for_each(|(to, x)| *to += much * x);
        }
    }
    all
}

/// How much light a number of a picture is.
fn light(x: f64) -> f64 {
    match x <= 0.04045 {
        true => x / 12.92,
        false => pow((x + 0.055) / 1.055, 2.4),
    }
}

fn xyz(rgb: Three) -> Three {
    kino_math::color::through(&XYZ, rgb)
}

fn rgb(xyz: Three) -> Three {
    static BACK: std::sync::LazyLock<[Three; 3]> =
        std::sync::LazyLock::new(|| kino_math::color::back(&XYZ));
    kino_math::color::through(&BACK, xyz)
}

/// The white that all colors are seen against.
fn white() -> Three {
    xyz([1.0; 3])
}

/// How bright it is, how red instead of green, and how yellow instead of blue.
fn opponent(xyz: Three) -> Three {
    let white = white();
    let [x, y, z] = [0, 1, 2].map(|i| xyz[i] / white[i]);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}

fn from_opponent([bright, red, yellow]: Three) -> Three {
    let y = (bright + 16.0) / 116.0;
    let (all, white) = ([y + red / 500.0, y, y - yellow / 200.0], white());
    [0, 1, 2].map(|i| all[i] * white[i])
}

/// CIE L*a*b*, where colors count less the darker it is.
fn hunted(rgb: Three) -> Three {
    let (xyz, white) = (xyz(rgb), white());
    let [x, y, z] = [0, 1, 2].map(|i| {
        let t = xyz[i] / white[i];
        let small = 6.0 / 29.0;
        match t > small * small * small {
            true => pow(t, 1.0 / 3.0),
            false => t / (3.0 * small * small) + 4.0 / 29.0,
        }
    });
    let bright = 116.0 * y - 16.0;
    let less = 0.01 * bright;
    [bright, less * 500.0 * (x - y), less * 200.0 * (y - z)]
}

/// How far two colors are from each other: in brightness, and then in the rest.
fn far(a: Three, b: Three) -> f64 {
    let [bright, red, yellow] = [0, 1, 2].map(|i| a[i] - b[i]);
    bright.abs() + sqrt(red * red + yellow * yellow)
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::BufReader;

    use super::*;

    fn read(name: &str) -> Picture {
        let path = format!(
            "{}/../../tests/images/{name}.png",
            env!("CARGO_MANIFEST_DIR")
        );
        let (width, height, rgba) =
            kino_media::read_png(BufReader::new(File::open(path).unwrap())).unwrap();
        Picture {
            width,
            height,
            rgba,
        }
    }

    /// The numbers are those of the program that the authors of the paper gave out.
    #[test]
    fn it_finds_what_the_program_of_its_authors_finds() {
        for (one, other, per_degree, is) in [
            ("fog-evening", "fog-morning", 67.0206, 0.378_509),
            ("fog-evening", "fog-morning", 30.0, 0.367_275),
            ("export/46", "export/50", 67.0206, 0.011_921),
            ("export/62", "export/63", 30.0, 0.020_599),
            ("sky-noon", "sky-night", 67.0206, 0.461_493),
        ] {
            let [a, b] = [one, other].map(read);
            let found = difference(&a, &b, per_degree);
            assert!(
                (found - is).abs() < 1e-4,
                "{one} {other}: {found}, not {is}"
            );
        }
    }

    #[test]
    fn it_does_not_matter_which_comes_first_and_the_same_is_no_difference() {
        let [a, b] = ["fog-evening", "fog-morning"].map(read);
        let [there, back] = [(&a, &b), (&b, &a)].map(|(a, b)| difference(a, b, 30.0));
        assert!((there - back).abs() < 1e-12);
        assert_eq!(difference(&a, &a.clone(), 30.0), 0.0);
        // Black instead of white is as much as there can be.
        let all = |x| Picture {
            width: 9,
            height: 5,
            rgba: vec![x; 180],
        };
        assert!((difference(&all(0), &all(255), 30.0) - 1.0).abs() < 0.05);
    }
}
