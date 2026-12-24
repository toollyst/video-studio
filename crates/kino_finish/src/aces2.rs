// SPDX-License-Identifier: Apache-2.0
// Copyright Contributors to the ACES Project.
// Ported and modified from aces-core 069b0bc (Lib.Academy.OutputTransform.ctl,
// Lib.Academy.Tonescale.ctl).

//! The output transform of ACES 2.0 for one kind of screen: sRGB with a white of 100 nits. Only
//! the way from light to colours is here, and `aces2.wgsl` is the same once more for the card.
//!
//! It thinks in lightness J, colourfulness M and hue h, as an eye would. J is 100 for the white
//! of the screen.

use std::sync::LazyLock;

use kino_math::color::{AP0, AP1, Primaries, REC709, Rows, after, back, between, scaled};
use kino_math::color::{through, to_xyz, white};
use kino_math::{atan2, cos, log2, pow, sin, sqrt};

type Three = [f64; 3];

/// The cones of the model of the eye (CAM16), as primaries.
const CONES: Primaries = [
    [0.8336, 0.1735],
    [2.3854, -1.4659],
    [0.087, -0.125],
    [0.333, 0.333],
];

/// One row for every degree, and one more at each end that goes around.
pub const ROWS: usize = 362;
/// Brighter light than this is cut off, in each of the three numbers of ACEScg.
const MOST: f64 = 1024.0;
/// The lightness of the brightest white.
const TOP: f64 = 100.0;
const GAMMA: f64 = 1.15;
const TOE: f64 = 0.04;
/// Where middle grey ends up, as a part of white.
const MIDDLE: f64 = 0.100_13;
/// How far the middle is from the axis where colours are pulled to.
const FOCUS: f64 = 1.35 * TOP;
const LOWER_GAMMA: f64 = 1.14;

/// Goes from light with some primaries to J, M and h, and back.
pub struct Eye {
    pub cones: Rows,
    pub axes: Rows,
    pub cones_back: Rows,
    pub axes_back: Rows,
    /// The exponent between lightness and light.
    pub lightness: f64,
    /// How strongly the cones answer to white, and to how much light they are used.
    pub white: f64,
    pub level: f64,
}

/// How strongly a cone answers.
fn squeeze(x: f64) -> f64 {
    let x_ = pow(x.abs(), 0.42);
    (x_ / (27.13 + x_)).copysign(x)
}

fn unsqueeze(x: f64) -> f64 {
    let x_ = x.abs().min(0.99);
    pow(27.13 * x_ / (1.0 - x_), 1.0 / 0.42).copysign(x)
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

impl Eye {
    fn new(primaries: Primaries) -> Self {
        let k = pow(1.0 / 501.0, 4.0);
        let level = 0.2 * k * 500.0 + 0.1 * pow(1.0 - k, 2.0) * pow(500.0, 1.0 / 3.0);
        let white_ = squeeze(level);
        let to_cones = after(&back(&to_xyz(CONES)), &to_xyz(primaries));
        let seen = through(&back(&to_xyz(CONES)), white(primaries[3]));
        // Whatever the white is, all cones answer to it in the same way.
        let cones = scaled(&to_cones, seen.map(|x| level / x));
        let (a, b) = (1.0 / 11.0, 1.0 / 9.0);
        let axes = [[2.0, 1.0, 0.05], [1.0, -12.0 * a, a], [b, b, -2.0 * b]];
        let far = 43.0 * 0.9 * 400.0;
        let axes = scaled(&axes, [1.0 / (3.05 * white_), far, far]);
        Self {
            cones_back: back(&cones),
            axes_back: back(&axes),
            cones,
            axes,
            lightness: 0.59 * (1.48 + sqrt(0.2)),
            white: white_,
            level: level / 100.0,
        }
    }

    fn jmh(&self, light: Three) -> Three {
        let [j, a, b] = through(&self.axes, through(&self.cones, light).map(squeeze));
        if j <= 0.0 {
            return [0.0; 3];
        }
        let hue = atan2(b, a).to_degrees();
        let hue = if hue < 0.0 { hue + 360.0 } else { hue };
        let m = sqrt(a * a + b * b);
        [100.0 * pow(j, self.lightness), m, hue]
    }

    fn light(&self, [j, m, h]: Three) -> Three {
        let h = h.to_radians();
        let j = pow(j / 100.0, 1.0 / self.lightness);
        let cones = through(&self.axes_back, [j, m * cos(h), m * sin(h)]);
        through(&self.cones_back, cones.map(unsqueeze))
    }
}

/// Everything that is worked out once.
pub struct Aces2 {
    /// From ACEScg.
    pub from: Eye,
    /// To the primaries of sRGB.
    pub to: Eye,
    /// The curve from light to light on the screen.
    pub curve: [f64; 2],
    /// The lightness of middle grey.
    pub middle: f64,
    pub chroma: f64,
    /// The strongest colour of the screen at each hue: J, M, the gamma of the line from there to
    /// white, and the hue.
    pub cusps: [[f64; 4]; ROWS],
    /// The largest M of ACEScg at each whole degree.
    pub reach: [f64; ROWS],
}

pub static ACES2: LazyLock<Aces2> = LazyLock::new(Aces2::new);

impl Aces2 {
    fn new() -> Self {
        // Through ACES2065-1, as the original does it.
        let mut from = Eye::new(AP0);
        from.cones = after(&from.cones, &between(AP1, AP0));
        let mut all = Self {
            from,
            to: Eye::new(REC709),
            curve: curve(),
            middle: 0.0,
            chroma: pow(3.379, 0.305_96) - 0.451_35,
            cusps: [[0.0; 4]; ROWS],
            reach: [0.0; ROWS],
        };
        all.middle = all.lightness(MIDDLE);
        let wide = Eye::new(AP1);
        for degree in 0..360 {
            let hue = degree as f64;
            let outside = |m: f64| {
                let light = wide.light([TOP, m, hue]);
                light.iter().any(|x| *x < 0.0)
            };
            all.reach[degree + 1] = first(0.0, 1300.0, 50.0, 1e-2, outside);
        }
        (all.reach[0], all.reach[361]) = (all.reach[360], all.reach[1]);
        all.find_cusps(&wide);
        for row in 1..=360 {
            all.cusps[row][2] = all.upper_gamma(row);
        }
        (all.cusps[0][2], all.cusps[361][2]) = (all.cusps[360][2], all.cusps[1][2]);
        all
    }

    /// The lightness of so much light, where 1 is white.
    fn lightness(&self, light: f64) -> f64 {
        let is = squeeze(light * 100.0 * self.to.level) / self.to.white;
        100.0 * pow(is, self.to.lightness)
    }

    fn light_of(&self, j: f64) -> f64 {
        let is = self.to.white * pow(j / 100.0, 1.0 / self.to.lightness);
        unsqueeze(is) / self.to.level / 100.0
    }

    /// Finds the strongest colours of the screen. The hues are chosen so that all corners of the
    /// screen and of ACEScg are among them.
    fn find_cusps(&mut self, wide: &Eye) {
        let wide = around_the_corners(|corner| {
            let bright = |t: f64| {
                let cones = through(&wide.cones, corner.map(|x| x * t)).map(squeeze);
                through(&wide.axes, cones)[0] >= 1.0
            };
            let t = first(0.0, MOST, MOST, 1e-3, bright);
            wide.jmh(corner.map(|x| x * t))
        });
        let screen = around_the_corners(|corner| self.to.jmh(corner));
        let mut corners: Vec<f64> = [&wide, &screen]
            .into_iter()
            .flat_map(|all| all[1..7].iter().map(|(_, jmh)| jmh[2]))
            .collect();
        corners.sort_by(f64::total_cmp);

        for (row, hue) in hues(&corners).into_iter().enumerate() {
            let next = (1..8).find(|i| screen[*i].1[2] > hue).unwrap_or(1);
            let ((a, from), (b, to)) = (screen[next - 1], screen[next]);
            let at = |t: f64| {
                let corner = [0, 1, 2].map(|i| mix(a[i], b[i], t));
                self.to.jmh(corner)
            };
            let beyond = |t: f64| {
                let is = at(t)[2];
                // Next to a corner the hue can jump to the other side of 0.
                is < from[2] || (is < to[2] && is > hue)
            };
            let [j, m, _] = if from[2] == hue {
                from
            } else {
                at(first(0.0, 1.0, 1.0, 1e-7, beyond))
            };
            // A bit more, because the corner is rounded off later.
            self.cusps[row + 1] = [j, m * (1.0 + 0.27 * 0.12), 0.0, hue];
        }
        self.cusps[0] = self.cusps[360];
        self.cusps[361] = self.cusps[1];
        self.cusps[0][3] -= 360.0;
        self.cusps[361][3] += 360.0;
    }

    /// The smallest gamma with which the line from the cusp to white is outside of the screen.
    fn upper_gamma(&self, row: usize) -> f64 {
        let [j, m, _, hue] = self.cusps[row];
        let lines = [0.01, 0.1, 0.5, 0.8, 0.99].map(|t| {
            let up = mix(j, TOP, t);
            Line::through([up, m], [j, m], self.middle)
        });
        let outside = |gamma: f64| {
            lines.iter().all(|line| {
                let m = line.edge([j, m], 1.0 / gamma);
                let light = self.to.light([line.at + line.slope * m, m, hue]);
                light.iter().any(|x| *x > 1.0)
            })
        };
        1.0 / first(0.0, 5.0, 0.4, 1e-5, outside)
    }

    /// From ACEScg to how much light a screen should make, in the primaries of sRGB. Some of it
    /// can still be a little outside of what the screen can do.
    pub fn linear(&self, light: Three) -> Three {
        let light = light.map(|x| x.clamp(0.0, MOST));
        let [j, m, hue] = self.from.jmh(light);
        let [slope, half] = self.curve;
        let y = self.light_of(j);
        let y = slope * pow(y / (y + half), GAMMA);
        let y = y * y / (y + TOE);
        let darker = self.lightness(y);
        let is = self.compress_chroma([darker, m, hue], j);
        self.to.light(self.compress_gamut(is))
    }

    fn reach(&self, hue: f64) -> f64 {
        let at = (hue as usize).min(359);
        mix(self.reach[at + 1], self.reach[at + 2], hue - at as f64)
    }

    /// `was` is the lightness before the curve.
    fn compress_chroma(&self, [j, m, hue]: Three, was: f64) -> Three {
        if m == 0.0 || j <= 0.0 {
            return [j, 0.0, hue];
        }
        let (n, gamma) = (j / TOP, 1.0 / self.to.lightness);
        let dark = (1.0 - n).max(0.0);
        let (a, b) = (cos(hue.to_radians()), sin(hue.to_radians()));
        let (a2, b2) = (a * a - b * b, 2.0 * a * b);
        let (a3, b3) = (4.0 * a * a * a - 3.0 * a, 3.0 * b - 4.0 * b * b * b);
        let norm = 11.340_72 * a + 16.468_99 * a2 + 7.883_8 * a3 + 14.664_41 * b - 6.372_24 * b2
            + 9.193_64 * b3
            + 77.128_96;
        let norm = norm * self.chroma;
        let limit = pow(n, gamma) * self.reach(hue) / norm;
        let m = m * pow(j / was, gamma) / norm;
        let m = limit - toe(limit - m, limit - 0.001, dark * 1.3, sqrt(n * n + 0.005));
        [j, toe(m, limit, n * 2.4, dark) * norm, hue]
    }

    /// Pulls what the screen cannot show towards the grey in the middle.
    fn compress_gamut(&self, [j, m, hue]: Three) -> Three {
        if m <= 0.0 || j <= 0.0 || j > TOP {
            return [j.max(0.0), 0.0, hue];
        }
        let after = self.cusps.partition_point(|row| row[3] < hue);
        let [low, high] = [after.clamp(1, 361) - 1, after.clamp(1, 361)].map(|i| self.cusps[i]);
        let t = (hue - low[3]) / (high[3] - low[3]);
        let [cusp_j, cusp_m, gamma] = [0, 1, 2].map(|i| mix(low[i], high[i], t));
        let line = Line::through([j, m], [cusp_j, cusp_m], self.middle);
        let edge = line.edge([cusp_j, cusp_m], gamma);
        if edge <= 0.0 {
            return [j, 0.0, hue];
        }
        let gamma = 1.0 / self.to.lightness;
        let far = estimate(line.at, line.slope, gamma, TOP, self.reach(hue), TOP);
        let part = (edge / far).max(0.75);
        let from = part * edge;
        let m = if m <= from || part >= 1.0 {
            m
        } else {
            let (edge, far) = (edge - from, far - from);
            let scale = far / (far / edge - 1.0);
            let x = (m - from) / scale;
            from + scale * x / (1.0 + x)
        };
        [line.at + m * line.slope, m, hue]
    }
}

/// The curve from light to light on the screen: how high, and where half of it is reached.
fn curve() -> [f64; 2] {
    let bend = |y: f64| 0.5 * (y + sqrt(y * (y + 4.0 * TOE)));
    let top = bend(1.0);
    let ratio = 128.0 / top;
    let first = top / pow(ratio / (ratio + 1.0), GAMMA);
    let grey = pow(bend(MIDDLE) / first, 1.0 / GAMMA);
    let grey = top * grey / (1.0 - grey);
    let half = 0.18 / grey;
    [top / pow(ratio / (ratio + half), GAMMA), half * top]
}

/// A line in J and M along which colours are pulled in. It meets the axis at `at`.
struct Line {
    at: f64,
    slope: f64,
    /// Where the one through the cusp meets it.
    cusp_at: f64,
}

impl Line {
    fn through([j, m]: [f64; 2], [cusp_j, cusp_m]: [f64; 2], middle: f64) -> Self {
        let focus = mix(cusp_j, middle, (1.3 - cusp_j / TOP).min(1.0));
        let start = mix(cusp_j, TOP, 0.3);
        let gain = if j > start {
            // log10, squared.
            let more = log2((TOP - start) / (TOP - j).max(0.0001)) / log2(10.0);
            FOCUS * (more * more + 1.0)
        } else {
            FOCUS
        };
        let at = meets(j, m, focus, gain);
        let steep = if at < focus { at } else { TOP - at };
        Self {
            at,
            slope: steep * (at - focus) / (focus * gain),
            cusp_at: meets(cusp_j, cusp_m, focus, gain),
        }
    }

    /// How large M is where the line leaves what the screen can do.
    fn edge(&self, [j, m]: [f64; 2], gamma: f64) -> f64 {
        let below = estimate(self.at, self.slope, 1.0 / LOWER_GAMMA, j, m, self.cusp_at);
        let (at, cusp_at) = (TOP - self.at, TOP - self.cusp_at);
        let above = estimate(at, -self.slope, gamma, TOP - j, m, cusp_at);
        let round = 0.12 * m;
        let h = (round - (below - above).abs()).max(0.0) / round;
        below.min(above) - h * h * h * round / 6.0
    }
}

fn meets(j: f64, m: f64, focus: f64, gain: f64) -> f64 {
    let m = m / gain;
    let a = m / focus;
    if j < focus {
        let b = 1.0 - m;
        2.0 * j / (b + sqrt(b * b + 4.0 * a * j))
    } else {
        let b = 1.0 + m + TOP * a;
        let c = TOP * m + j;
        2.0 * c / (b + sqrt(b * b - 4.0 * a * c))
    }
}

/// Where a line meets the curve from the axis to a point at `j` and `m`.
fn estimate(at: f64, slope: f64, gamma: f64, j: f64, m: f64, from: f64) -> f64 {
    from * pow(at / from, gamma) * m / (j - slope * m)
}

fn toe(x: f64, limit: f64, a: f64, b: f64) -> f64 {
    if x > limit {
        return x;
    }
    let b = b.max(0.001);
    let a = sqrt(a * a + b * b);
    let c = (limit + a) / (limit + b);
    let d = c * x - a;
    0.5 * (d + sqrt(d * d + 4.0 * b * c * x))
}

/// From where on `is` holds between `low` and `high`. Goes in steps, and then gets closer.
fn first(low: f64, high: f64, step: f64, close: f64, is: impl Fn(f64) -> bool) -> f64 {
    let (mut a, mut b) = (low, low + step);
    while b < high && !is(b) {
        (a, b) = (b, b + step);
    }
    while b - a > close {
        let middle = f64::midpoint(a, b);
        if is(middle) {
            b = middle;
        } else {
            a = middle;
        }
    }
    b
}

/// Red, yellow, green, cyan, blue and magenta with their J, M and h, from the smallest hue on
/// and with one more at each end.
fn around_the_corners(jmh: impl Fn(Three) -> Three) -> [(Three, Three); 8] {
    let on = |i: usize| if i % 6 < 3 { 1.0 } else { 0.0 };
    let mut all = [1, 2, 3, 4, 5, 6].map(|i| [on(i), on(i + 4), on(i + 2)]);
    let hue = |corner: &Three| jmh(*corner)[2];
    let least = (0..6).min_by(|a, b| hue(&all[*a]).total_cmp(&hue(&all[*b])));
    all.rotate_left(least.unwrap_or(0));
    let mut around = [5, 0, 1, 2, 3, 4, 5, 0].map(|i| (all[i], jmh(all[i])));
    around[0].1[2] -= 360.0;
    around[7].1[2] += 360.0;
    around
}

/// 360 hues from 0 on, spread evenly between the corners.
fn hues(corners: &[f64]) -> Vec<f64> {
    let mut rows: Vec<i32> = Vec::new();
    let mut least = i32::from(corners[0] != 0.0);
    for corner in corners {
        let mut row = (corner.round() as i32).max(least).min(359);
        // Two corners never share a row: one of them moves.
        if let [.., last] = rows[..]
            && last == row
        {
            let free = rows.len() > 1 && rows[rows.len() - 2] != last - 1;
            if free {
                let at = rows.len() - 1;
                rows[at] -= 1;
            } else {
                row += 1;
            }
        }
        rows.push(row.min(359));
        least = row;
    }
    let ends = rows.iter().copied().zip(corners.iter().copied());
    let mut hues = Vec::with_capacity(360);
    let mut from = (0, 0.0);
    for to in ends.chain([(360, 360.0)]) {
        let rows = to.0 - from.0;
        hues.extend((0..rows).map(|i| mix(from.1, to.1, f64::from(i) / f64::from(rows))));
        from = to;
    }
    hues
}
