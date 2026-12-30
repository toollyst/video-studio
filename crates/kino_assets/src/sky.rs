//! A picture of everything that is around, as the light that comes from there.
//!
//! No two of them agree on how bright 1 is. So all of them are made to give a level floor one lux,
//! and a project says how many it gets. They stand as they are taken: the middle is ahead, the
//! left and right edges are behind, and the upper one is straight up.

use std::f64::consts::PI;

use kino_frame::{PictureKind, PictureShape};
use kino_math::color::{AP1, Primaries, Rows, Space, between, light, through};
use kino_math::{add, atan2, cos, dot, sin, sqrt, unit};
use kino_media::{AboutPicture, Points};

use crate::cache::{Found, Sun};
use crate::levels::{Levels, shared};

/// What light surfaces needs no more points than this, from left to right.
const WIDE: u32 = 1024;
/// What is taken for a sun.
pub(crate) struct Finds {
    /// How far around the sun its light is that a lens spreads, in degrees, and how far from there
    /// the sky is as it would be without it.
    glare: f64,
    beside: f64,
    /// It is a sun when it is so many times as bright as that, and gives what faces it at least
    /// this part of what the floor gets.
    brighter: f64,
    part: f64,
}

impl Finds {
    /// Four numbers with `-` between them, or none for what files without them mean.
    pub(crate) fn read(text: &str) -> Option<Self> {
        let text = if text.is_empty() {
            "3-4.5-10-0.1"
        } else {
            text
        };
        let all: Vec<f64> = text.split('-').map_while(|x| x.parse().ok()).collect();
        let [glare, beside, brighter, part] = all[..] else {
            return None;
        };
        let fine = all.iter().all(|x| x.is_finite());
        fine.then_some(Self {
            glare,
            beside,
            brighter,
            part,
        })
    }
}

/// Nothing is as bright as that: in cd/m² the sun has less than a fifth of it. Files write numbers
/// without an end as one like this.
const TOO_BRIGHT: f32 = 1e10;

type Rgb = [f64; 3];

/// How bright eyes see it.
fn bright(c: Rgb) -> f64 {
    dot(c, [0.272_228_7, 0.674_081_8, 0.053_689_5])
}

impl Sun {
    /// How much light that is, and its color, which is as bright as white.
    #[must_use]
    pub fn split(&self) -> (f32, [f32; 3]) {
        let much = bright(self.light.map(f64::from)) as f32;
        (much, self.light.map(|x| x / much.max(1e-30)))
    }
}

/// The points of such a picture, and which part of all around each of them is.
struct Sky {
    size: [usize; 2],
    points: Vec<[f32; 3]>,
}

impl Sky {
    /// How high the upper edge of a row is.
    fn edge(&self, row: usize) -> f64 {
        PI * (0.5 - row as f64 / self.size[1] as f64)
    }

    /// How much of all around a point of this row is.
    fn covers(&self, row: usize) -> f64 {
        let across = 2.0 * PI / self.size[0] as f64;
        across * (sin(self.edge(row)) - sin(self.edge(row + 1)))
    }

    /// Where the middle of a row is: how high, and how far out from the middle.
    fn high(&self, row: usize) -> [f64; 2] {
        let high = f64::midpoint(self.edge(row), self.edge(row + 1));
        [sin(high), cos(high)]
    }

    fn row(&self, row: usize) -> &[[f32; 3]] {
        &self.points[row * self.size[0]..][..self.size[0]]
    }

    /// All points that are at most so many degrees from there: which one, how much of all around
    /// it is, and the cosine between.
    fn near(&self, toward: Rgb, far: f64) -> Vec<(usize, f64, Rgb)> {
        let [width, height] = self.size;
        let far = far.to_radians();
        let row = |high: f64| (0.5 - high / PI) * height as f64;
        let high = atan2(
            toward[1],
            sqrt(toward[0] * toward[0] + toward[2] * toward[2]),
        );
        let first = row(high + far).floor().max(0.0) as usize;
        let last = (row(high - far).ceil().max(0.0) as usize).min(height);
        // Around the middle of the picture, to its right.
        let ways: Vec<_> = (0..width)
            .map(|at| 2.0 * PI * ((at as f64 + 0.5) / width as f64 - 0.5))
            .map(|turn| [sin(turn), -cos(turn)])
            .collect();
        let least = cos(far);
        let mut all = Vec::new();
        for row in first..last {
            let (covers, [y, flat]) = (self.covers(row), self.high(row));
            for (at, [x, z]) in ways.iter().enumerate() {
                let way = [x * flat, y, z * flat];
                if dot(way, toward) >= least {
                    all.push((row * width + at, covers, way));
                }
            }
        }
        all
    }

    /// The mean of some points.
    fn mean(&self, all: &[(usize, f64, Rgb)]) -> Rgb {
        let (mut sum, mut covers) = ([0.0; 3], 0.0);
        for (at, part, _) in all {
            sum = add(sum, self.points[*at].map(|x| f64::from(x) * part));
            covers += part;
        }
        sum.map(|x| x / covers.max(1e-30))
    }

    /// Where it is brightest above the ground, by parts that are a degree or two wide.
    fn brightest(&self) -> Rgb {
        let [width, height] = self.size;
        let parts = [width.min(256), height.min(128)];
        let mut sums = vec![(0.0, 0.0); parts[0] * parts[1]];
        for row in 0..height {
            for (at, point) in self.row(row).iter().enumerate() {
                let part = row * parts[1] / height * parts[0] + at * parts[0] / width;
                sums[part].0 += bright(point.map(f64::from));
                sums[part].1 += 1.0;
            }
        }
        let mean = |at: usize| sums[at].0 / sums[at].1;
        let above = 0..parts[0] * parts[1].div_ceil(2);
        let most = above.fold(0, |most, at| if mean(at) > mean(most) { at } else { most });
        let turn = 2.0 * PI * (((most % parts[0]) as f64 + 0.5) / parts[0] as f64 - 0.5);
        let high = PI * (0.5 - ((most / parts[0]) as f64 + 0.5) / parts[1] as f64);
        [sin(turn) * cos(high), sin(high), -cos(turn) * cos(high)]
    }

    /// The sun, when there is one: from where it comes and how much of its light is on what faces
    /// it. With `out` there is only sky where it was.
    fn sun(&mut self, floor: f64, out: bool, finds: &Finds) -> Option<Sun> {
        let mut toward = self.brightest();
        let mut found = None;
        // What was the brightest part becomes the middle of the light.
        for _ in 0..4 {
            let (near, beside) = {
                let all = self.near(toward, finds.beside);
                let least = cos(finds.glare.to_radians());
                all.into_iter()
                    .partition::<Vec<_>, _>(|(.., way)| dot(*way, toward) >= least)
            };
            let sky = self.mean(&beside);
            let (mut sum, mut middle) = ([0.0; 3], [0.0; 3]);
            for (at, part, way) in &near {
                let more: Rgb = [0, 1, 2].map(|i| f64::from(self.points[*at][i]) - sky[i]);
                sum = add(sum, more.map(|x| x * part));
                let much = bright(more).max(0.0) * part;
                middle = add(middle, way.map(|x| x * much));
            }
            toward = unit(middle)?;
            found = Some((near, sky, sum));
        }
        let (near, sky, sum) = found?;
        let most = near
            .iter()
            .map(|(at, ..)| bright(self.points[*at].map(f64::from)));
        let is_sun = most.fold(0.0, f64::max) >= finds.brighter * bright(sky).max(1e-30)
            && bright(sum) >= finds.part * floor
            && toward[1] > 0.0;
        if !is_sun {
            return None;
        }
        if out {
            for (at, ..) in near {
                self.points[at] = sky.map(|x| x as f32);
            }
        }
        Some(Sun {
            toward: toward.map(|x| x as f32),
            light: sum.map(|x| (x / floor).max(0.0) as f32),
        })
    }

    /// How much light comes onto a level floor. When nothing does, as much as if all of it were
    /// as bright as it is on average.
    fn floor(&self) -> f64 {
        let across = 2.0 * PI / self.size[0] as f64;
        let (mut floor, mut all) = (0.0, 0.0);
        for row in 0..self.size[1] {
            let sum = self.row(row).iter();
            let sum = sum.fold(0.0, |sum, point| sum + bright(point.map(f64::from)));
            let [top, below] = [row, row + 1].map(|row| sin(self.edge(row)).max(0.0));
            floor += sum * across * (top * top - below * below) / 2.0;
            all += sum * self.covers(row) / 4.0;
        }
        [floor, all].into_iter().find(|x| *x > 0.0).unwrap_or(1.0)
    }
}

/// From the numbers in the file to those that everything is calculated in.
fn primaries(about: &AboutPicture, space: Space) -> Rows {
    let of = about.marks.primaries.filter(|_| about.bits == 32);
    let own = of.map(|is| is.map(|x| f64::from(x) / 1e5));
    let own = own.map(|[wx, wy, rx, ry, gx, gy, bx, by]| -> Primaries {
        [[rx, ry], [gx, gy], [bx, by], [wx, wy]]
    });
    let good = |rows: &Rows| {
        rows.as_flattened()
            .iter()
            .all(|x| x.is_finite() && x.abs() < 100.0)
    };
    let own = own.map(|own| between(own, AP1)).filter(good);
    own.unwrap_or_else(|| {
        let ones = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let columns = ones.map(|one| space.to_acescg(one));
        [0, 1, 2].map(|i| columns.map(|column| column[i]))
    })
}

/// Eight or sixteen bits, along the curve of sRGB or not.
fn from_bits<T: Copy + Into<u32>>(
    points: &[[T; 4]],
    most: u32,
    curved: bool,
    to_light: impl Fn([f32; 3]) -> [f32; 3],
) -> Vec<[f32; 3]> {
    let is = |x: u32| {
        let x = f64::from(x) / f64::from(most);
        if curved { light(x) as f32 } else { x as f32 }
    };
    let lights: Vec<f32> = (0..=most).map(is).collect();
    let one = |[r, g, b, _]: &[T; 4]| to_light([*r, *g, *b].map(|x| lights[x.into() as usize]));
    points.iter().map(one).collect()
}

/// What a sun was that did not fit into the file, where it is endless then. That is the most that
/// 16 bits can hold, or more when something else in the file is.
fn brightest_there(points: &[[f32; 3]]) -> f32 {
    let all = points.as_flattened().iter().copied();
    all.filter(|x| *x < TOO_BRIGHT).fold(65_504.0, f32::max)
}

/// Gets it ready to be seen, or to light what is there. With `out` there is no sun in it.
pub(crate) fn prepare(
    points: Points,
    (about, size): (&AboutPicture, [u32; 2]),
    (space, guessed): (Space, bool),
    (seen, out): (bool, bool),
    finds: &Finds,
) -> (Found, Levels) {
    let rows = primaries(about, space);
    let most = match &points {
        Points::Light(points) => brightest_there(points),
        _ => 1.0,
    };
    let to_light = |c: [f32; 3]| {
        let c = c.map(|x| match x {
            x if x.is_nan() => 0.0,
            x if x.abs() < TOO_BRIGHT => f64::from(x),
            x => f64::from(most.copysign(x)),
        });
        // Nothing is darker than black.
        through(&rows, c).map(|x| x.max(0.0) as f32)
    };
    let curved = !space.is_light();
    let points: Vec<[f32; 3]> = match points {
        Points::Light(mut points) => {
            points.iter_mut().for_each(|c| *c = to_light(*c));
            points
        }
        Points::Eight(points) => from_bits(points.as_chunks::<4>().0, 255, curved, to_light),
        Points::Sixteen(points) => from_bits(points.as_chunks::<4>().0, 65535, curved, to_light),
    };
    let mut sky = Sky {
        size: size.map(|side| side as usize),
        points,
    };
    let floor = sky.floor();
    let sun = sky.sun(floor, out, finds);
    let by = (1.0 / (floor * f64::from(PictureShape::SKY))) as f32;
    let mut shape = PictureShape {
        size,
        kind: PictureKind::Light9e5,
        space: Some(Space::Acescg),
    };
    let bytes = sky.points.iter().flat_map(|c| shared(c.map(|x| x * by)));
    let bytes = bytes.collect();
    let mut levels = Levels::of_light(shape, bytes);
    while !seen && shape.size[0] > WIDE {
        shape.size = shape.level(1);
        levels = levels.without_first();
    }
    (
        Found {
            shape,
            guessed,
            sun,
        },
        levels,
    )
}
