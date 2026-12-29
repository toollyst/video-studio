//! All sizes of a picture, down to a single point. Light is averaged as light, colors with how
//! opaque they are, and ways that a surface faces so that it is known how far they were apart.

use std::sync::LazyLock;

use kino_frame::{PictureKind, PictureShape};
use kino_math::color::light;
use kino_media::Points;

/// The light of each byte along the curve of sRGB, and from where on the next byte is nearer.
static CURVE: LazyLock<([f32; 256], [f32; 255], [u8; 4097])> = LazyLock::new(|| {
    let lights = std::array::from_fn(|x| light(x as f64 / 255.0) as f32);
    let next: [f32; 255] = std::array::from_fn(|x| light((x as f64 + 0.5) / 255.0) as f32);
    let first = |i: usize| next.partition_point(|x| *x <= i as f32 / 4096.0) as u8;
    (lights, next, std::array::from_fn(first))
});

/// The byte for so much light.
fn curved(light: f32) -> u8 {
    let (_, next, first) = &*CURVE;
    let light = light.clamp(0.0, 1.0);
    let mut byte = first[(light * 4096.0) as usize];
    while next.get(usize::from(byte)).is_some_and(|x| *x <= light) {
        byte += 1;
    }
    byte
}

/// The levels of a picture, the largest first. Only one and the next are there at a time. Colors
/// are multiplied with how opaque they are, so whoever reads them has to divide. In a picture of
/// normals the last number is how far those were apart that it stands for: √(1 − L), where L is
/// how long their average is.
pub struct Levels {
    shape: PictureShape,
    normals: bool,
    level: u32,
    next: Option<Vec<u8>>,
}

impl Levels {
    /// Those of light that is written by [`shared`] already.
    pub(crate) fn of_light(shape: PictureShape, bytes: Vec<u8>) -> Self {
        Self {
            shape,
            normals: false,
            level: 0,
            next: Some(bytes),
        }
    }

    /// The same picture from its second level on.
    pub(crate) fn without_first(mut self) -> Self {
        self.next();
        self.shape.size = self.shape.level(1);
        self.level = 0;
        self
    }

    /// `curved` is whether the numbers go along the curve of sRGB.
    pub(crate) fn new(shape: PictureShape, points: Points, curved: bool, normals: bool) -> Self {
        let mut levels = Self {
            shape,
            normals,
            level: 0,
            next: None,
        };
        levels.next = Some(levels.first(points, curved));
        levels
    }

    /// The picture itself. What is opaque keeps its bytes.
    fn first(&self, points: Points, curved: bool) -> Vec<u8> {
        let lights = &CURVE.0;
        match points {
            Points::Eight(mut bytes) => {
                for point in bytes.as_chunks_mut::<4>().0 {
                    let [.., a] = *point;
                    let is = |x: u8| {
                        if curved {
                            lights[usize::from(x)]
                        } else {
                            f32::from(x) / 255.0
                        }
                    };
                    if self.normals {
                        let to = facing([0, 1, 2].map(|i| 2.0 * is(point[i]) - 1.0), false);
                        *point = to.map(|x| (x * 255.0).round() as u8);
                    } else if self.shape.space.is_some() && a < 255 {
                        let through = f32::from(a) / 255.0;
                        for x in &mut point[..3] {
                            let light = is(*x) * through;
                            *x = if curved {
                                self::curved(light)
                            } else {
                                (light * 255.0).round() as u8
                            };
                        }
                    }
                }
                bytes
            }
            Points::Light(points) => {
                let one = |point: [f32; 3]| {
                    let [r, g, b] = if self.normals {
                        facing(point.map(|x| 2.0 * x - 1.0), false)[..3]
                            .try_into()
                            .unwrap_or(point)
                    } else {
                        point
                    };
                    let a = if self.normals { 0.0 } else { 1.0 };
                    [r, g, b, a].map(half)
                };
                points.into_iter().flat_map(one).flatten().collect()
            }
            Points::Sixteen(numbers) => {
                let lights: Vec<f32> = (0..=65535)
                    .map(|x| f64::from(x) / 65535.0)
                    .map(|x| if curved { light(x) } else { x } as f32)
                    .collect();
                let mut bytes = Vec::with_capacity(numbers.len() * 2);
                for [r, g, b, a] in numbers.as_chunks::<4>().0 {
                    let is = [r, g, b].map(|x| lights[usize::from(*x)]);
                    let a = f32::from(*a) / 65535.0;
                    let point = if self.normals {
                        facing(is.map(|x| 2.0 * x - 1.0), false)
                    } else {
                        let through = if self.shape.space.is_some() { a } else { 1.0 };
                        let [r, g, b] = is.map(|x| x * through);
                        [r, g, b, a]
                    };
                    bytes.extend(point.map(half).as_flattened());
                }
                bytes
            }
        }
    }

    /// The next level after `from`: each point is the average of all that it covers.
    fn smaller(&self, from: &[u8]) -> Vec<u8> {
        let [size, next] = [self.level, self.level + 1].map(|level| self.shape.level(level));
        let (across, down) = (parts(size[0], next[0]), parts(size[1], next[1]));
        let row = self.shape.row(self.level);
        let point = row / size[0] as usize;
        let mut to = Vec::with_capacity(self.shape.row(self.level + 1) * next[1] as usize);
        for (top, weights) in down {
            let mut sums = vec![[0.0_f32; 4]; across.len()];
            for (y, weight) in weights
                .iter()
                .enumerate()
                .filter(|(_, weight)| **weight > 0.0)
            {
                let from = &from[(top + y) * row..][..row];
                for (sum, (left, parts)) in sums.iter_mut().zip(&across) {
                    for (x, part) in parts.iter().enumerate().filter(|(_, part)| **part > 0.0) {
                        let is = self.read(&from[(left + x) * point..][..point]);
                        for (sum, x) in sum.iter_mut().zip(is) {
                            *sum += x * (weight * part);
                        }
                    }
                }
            }
            for sum in sums {
                self.write(sum, &mut to);
            }
        }
        to
    }

    /// The numbers of a point as they are averaged.
    fn read(&self, point: &[u8]) -> [f32; 4] {
        let is: [f32; 4] = std::array::from_fn(|i| match self.shape.kind {
            PictureKind::Curved8 if i < 3 => CURVE.0[usize::from(point[i])],
            PictureKind::Curved8 | PictureKind::Flat8 => f32::from(point[i]) / 255.0,
            PictureKind::Light16f => whole([point[2 * i], point[2 * i + 1]]),
            PictureKind::Light9e5 if i < 3 => apart([point[0], point[1], point[2], point[3]])[i],
            PictureKind::Light9e5 => 1.0,
        });
        if !self.normals {
            return is;
        }
        let [x, y, z, apart] = is;
        let way = [x, y, z].map(|x| 2.0 * x - 1.0);
        let long = way.iter().map(|x| x * x).sum::<f32>().sqrt();
        let [x, y, z] = way.map(|x| x / long * (1.0 - apart * apart));
        [x, y, z, 0.0]
    }

    fn write(&self, is: [f32; 4], to: &mut Vec<u8>) {
        let is = if self.normals {
            facing([is[0], is[1], is[2]], true)
        } else {
            is
        };
        let byte = |x: f32| (x * 255.0).round() as u8;
        match self.shape.kind {
            PictureKind::Curved8 => {
                let [r, g, b, a] = is;
                to.extend([curved(r), curved(g), curved(b), byte(a)]);
            }
            PictureKind::Flat8 => to.extend(is.map(byte)),
            PictureKind::Light16f => to.extend(is.map(half).as_flattened()),
            PictureKind::Light9e5 => to.extend(shared([is[0], is[1], is[2]])),
        }
    }
}

impl Iterator for Levels {
    type Item = Vec<u8>;

    fn next(&mut self) -> Option<Vec<u8>> {
        let is = self.next.take()?;
        if self.level + 1 < self.shape.levels() {
            self.next = Some(self.smaller(&is));
        }
        self.level += 1;
        Some(is)
    }
}

/// A way as it is written: with length 1, and then how short it was when it is an `average`. In a
/// picture that somebody made, short ones only were rounded.
fn facing(way: [f32; 3], average: bool) -> [f32; 4] {
    let long = way.iter().map(|x| x * x).sum::<f32>().sqrt();
    let to = if long > 1e-6 {
        way.map(|x| x / long)
    } else {
        [0.0, 0.0, 1.0]
    };
    let [x, y, z] = to.map(|x| x * 0.5 + 0.5);
    let apart = if average { 1.0 - long.min(1.0) } else { 0.0 };
    [x, y, z, apart.sqrt()]
}

/// Which of `from` points in a row each of `to` covers, beginning with the first, and how much of
/// it each of them is. There are twice as many or a few more, so it is never more than three.
fn parts(from: u32, to: u32) -> Vec<(usize, [f32; 3])> {
    let (from, to) = (u64::from(from), u64::from(to));
    let one = |i: u64| {
        let (begin, end) = (i * from, (i + 1) * from);
        let first = begin / to;
        let part = |k: u64| {
            let (a, b) = ((first + k) * to, (first + k + 1) * to);
            b.min(end).saturating_sub(a.max(begin)) as f32 / from as f32
        };
        (first as usize, [part(0), part(1), part(2)])
    };
    (0..to).map(one).collect()
}

/// Light with 9 bits each and one exponent for all three, as a graphics card reads it.
pub(crate) fn shared(c: [f32; 3]) -> [u8; 4] {
    let c = c.map(|x| x.clamp(0.0, 65_408.0));
    let most = c[0].max(c[1]).max(c[2]);
    // The exponent of the largest, and at least the smallest there is.
    let two = ((most.to_bits() >> 23) as i32 - 127).max(-16);
    let by = |two: i32| f32::from_bits(((8 - two + 127) as u32) << 23);
    // Rounded up it can need one more.
    let two = two + i32::from((most * by(two)).round() >= 512.0);
    let [r, g, b] = c.map(|x| (x * by(two)).round() as u32);
    (r | g << 9 | b << 18 | ((two + 16) as u32) << 27).to_le_bytes()
}

fn apart(bytes: [u8; 4]) -> [f32; 3] {
    let is = u32::from_le_bytes(bytes);
    let by = f32::from_bits(((is >> 27) + 127 - 24) << 23);
    [is, is >> 9, is >> 18].map(|x| (x & 0x1ff) as f32 * by)
}

/// A number in 16 bits. The nearest one, and of two the even one. What is too large for that is the
/// largest there is.
fn half(x: f32) -> [u8; 2] {
    if x < 0.0 {
        let [low, high] = half(-x);
        return [low, high | 0x80];
    }
    let bits = if x.is_nan() {
        0
    } else {
        x.min(65_504.0).to_bits()
    };
    let x = f32::from_bits(bits);
    let exponent = (bits >> 23) as i32 - 112;
    if exponent <= 0 {
        return ((x * 16_777_216.0).round_ties_even() as u16).to_le_bytes();
    }
    let (is, rest) = (
        (exponent as u32) << 10 | (bits >> 13 & 0x3ff),
        bits & 0x1fff,
    );
    let up = rest > 0x1000 || rest == 0x1000 && is & 1 == 1;
    ((is + u32::from(up)) as u16).to_le_bytes()
}

fn whole(bytes: [u8; 2]) -> f32 {
    let is = u32::from(u16::from_le_bytes(bytes));
    let light = match (is >> 10 & 31, is & 0x3ff) {
        (0, part) => part as f32 / 16_777_216.0,
        (exponent, part) => f32::from_bits((exponent + 112) << 23 | part << 13),
    };
    if is >> 15 == 1 { -light } else { light }
}
