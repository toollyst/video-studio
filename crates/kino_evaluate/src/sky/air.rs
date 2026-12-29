//! What light becomes on its way through the air (Hillaire, "A Scalable and Production Ready Sky
//! and Atmosphere Rendering Technique", 2020). All of it is calculated here and not on the card,
//! so that a sky has the same bits everywhere. Lengths are in kilometers.

use std::f64::consts::PI;

use kino_math::{exp, sqrt};

pub(super) type Rgb = [f64; 3];

/// From the middle of the earth to the ground, and to where the air ends.
const GROUND: f64 = 6360.0;
const TOP: f64 = 6460.0;
/// What one kilometer of air at the ground scatters: the air itself, what floats in it, and how
/// much of that is lost altogether. Then what ozone takes at most.
const AIR: Rgb = [0.005_802, 0.013_558, 0.033_1];
const DUST: [f64; 2] = [0.003_996, 0.0044];
const OZONE: Rgb = [0.000_650, 0.001_881, 0.000_085];
/// How much more of the light goes on ahead that meets something that floats in the air.
const AHEAD: f64 = 0.8;
/// How much of the light the ground far away sends back.
pub(super) const EARTH: Rgb = [0.24, 0.26, 0.2];
/// How high the one stands who looks.
const EYE: f64 = 0.1;
/// The sine of half of what the sun takes up of the sky.
pub(super) const RADIUS: f64 = 0.004_65;

/// How many ways, and how many heights.
const REACH: [usize; 2] = [128, 32];
const MORE: [usize; 2] = [32, 16];

/// The air, and all about it that does not depend on where the sun is.
#[derive(Debug)]
pub(super) struct Air {
    /// How many times as much floats in it as on a clear day.
    haze: f64,
    /// How much light comes in from without, by how high something is and where it comes from.
    reach: Vec<Rgb>,
    /// How much of the light of the sun is there after it was scattered more than once.
    more: Vec<Rgb>,
}

/// What a kilometer does at a height.
struct Here {
    air: Rgb,
    dust: f64,
    lost: Rgb,
}

/// How far something is from the middle of the earth, and what follows from it.
struct Height {
    r: f64,
    /// The sine of how low the ground ends there.
    horizon: f64,
    /// How far it is at least to where the air ends, and at most.
    least: f64,
    most: f64,
    /// Where that is in the table.
    up: f64,
}

impl Height {
    fn of(r: f64) -> Self {
        let whole = sqrt(TOP * TOP - GROUND * GROUND);
        let rho = sqrt((r * r - GROUND * GROUND).max(0.0));
        Self {
            r,
            horizon: -sqrt((1.0 - (GROUND / r) * (GROUND / r)).max(0.0)),
            least: TOP - r,
            most: rho + whole,
            up: rho / whole,
        }
    }
}

/// A piece of a way: how far away it is and what is there, and how much of the light that is
/// scattered in it gets back.
struct Step {
    d: f64,
    at: Height,
    here: Here,
    part: Rgb,
}

struct Way {
    /// Where it begins.
    r: f64,
    steps: Vec<Step>,
    /// How far away the ground is, when it ends there, and what comes back from it.
    ground: Option<(f64, Rgb)>,
}

impl Air {
    pub fn new(haze: f64) -> Self {
        let mut is = Self {
            haze,
            reach: Vec::new(),
            more: Vec::new(),
        };
        let [wide, high] = REACH;
        for at in 0..wide * high {
            let (r, mu) = is.at_reach(at % wide, at / wide);
            is.reach.push(is.reached(r, mu));
        }
        let [wide, high] = MORE;
        for at in 0..wide * high {
            // Most changes while the sun goes down.
            let mu = part(at % wide, wide) * 2.0 - 1.0;
            let mu = mu * mu.abs();
            let r = GROUND + 0.001 + part(at / wide, high) * (TOP - GROUND - 0.002);
            is.more.push(is.scattered(r, mu));
        }
        is
    }

    fn here(&self, r: f64) -> Here {
        let h = (r - GROUND).max(0.0);
        let air = exp(-h / 8.0);
        let dust = exp(-h / 1.2) * self.haze;
        let ozone = (1.0 - (h - 25.0).abs() / 15.0).max(0.0);
        Here {
            air: AIR.map(|x| x * air),
            dust: DUST[0] * dust,
            lost: [0, 1, 2].map(|i| AIR[i] * air + DUST[1] * dust + OZONE[i] * ozone),
        }
    }

    /// The height and the way of a place in the table (Bruneton, 2008).
    fn at_reach(&self, x: usize, y: usize) -> (f64, f64) {
        let whole = sqrt(TOP * TOP - GROUND * GROUND);
        let rho = whole * part(y, REACH[1]);
        let r = sqrt(rho * rho + GROUND * GROUND);
        let [least, most] = [TOP - r, rho + whole];
        let d = least + part(x, REACH[0]) * (most - least);
        let mu = if d == 0.0 {
            1.0
        } else {
            (whole * whole - rho * rho - d * d) / (2.0 * r * d)
        };
        (r, mu.clamp(-1.0, 1.0))
    }

    fn reached(&self, r: f64, mu: f64) -> Rgb {
        const STEPS: usize = 40;
        let long = to_top(r, mu);
        let mut lost = [0.0; 3];
        for n in 0..STEPS {
            let d = long * (n as f64 + 0.5) / STEPS as f64;
            let here = self.here(further(r, mu, d));
            lost = [0, 1, 2].map(|i| lost[i] + here.lost[i]);
        }
        lost.map(|x| exp(-x * long / STEPS as f64))
    }

    /// How much of the light of a sun arrives at a height that is seen in this way. The ground
    /// covers it little by little.
    fn of_sun(&self, at: &Height, mu: f64) -> Rgb {
        let seen = smooth((mu - at.horizon) / RADIUS * 0.5 + 0.5);
        if seen == 0.0 {
            return [0.0; 3];
        }
        let x = (to_top(at.r, mu.max(at.horizon)) - at.least) / (at.most - at.least);
        look_up(&self.reach, REACH, [x, at.up]).map(|x| x * seen)
    }

    fn scattered_more(&self, r: f64, mu: f64) -> Rgb {
        let y = (r - GROUND) / (TOP - GROUND);
        let x = sqrt(mu.abs()) * mu.signum();
        look_up(&self.more, MORE, [x * 0.5 + 0.5, y])
    }

    /// What of the light of a sun of 1 lux is at such a place after any number of times, on the
    /// assumption that it comes from everywhere the same.
    fn scattered(&self, r: f64, sun: f64) -> Rgb {
        const WAYS: [usize; 2] = [8, 4];
        let (mut light, mut again) = ([0.0; 3], [0.0; 3]);
        for n in 0..WAYS[0] {
            let mu = (n as f64 + 0.5) / WAYS[0] as f64 * 2.0 - 1.0;
            let way = self.way(r, mu, 16);
            for k in 0..WAYS[1] {
                let turn = (k as f64 + 0.5) / WAYS[1] as f64 * PI;
                let flat = sqrt((1.0 - mu * mu) * (1.0 - sun * sun));
                let angle = mu * sun + flat * kino_math::cos(turn);
                let (is, back) = self.along(&way, sun, angle, true);
                light = [0, 1, 2].map(|i| light[i] + is[i]);
                again = [0, 1, 2].map(|i| again[i] + back[i]);
            }
        }
        let all = (WAYS[0] * WAYS[1]) as f64;
        [0, 1, 2].map(|i| light[i] / all / (1.0 - again[i] / all))
    }

    /// What is on the way of somebody who looks from a height to where `mu` is the sine of. It is
    /// the same wherever the sun is.
    fn way(&self, r: f64, mu: f64, steps: usize) -> Way {
        let ground = to_ground(r, mu);
        let long = ground.unwrap_or_else(|| to_top(r, mu));
        let mut through = [1.0; 3];
        let mut from = 0.0;
        let mut all = Vec::with_capacity(steps);
        for n in 0..steps {
            // Most of the air is near.
            let to = (n as f64 + 1.0) / steps as f64;
            let to = long * to * to;
            let step = to - from;
            let d = from + step * 0.5;
            let at = Height::of(further(r, mu, d));
            let here = self.here(at.r);
            let mut part = [0.0; 3];
            for i in 0..3 {
                let left = exp(-here.lost[i] * step);
                part[i] = (1.0 - left) / here.lost[i].max(1e-12) * through[i];
                through[i] *= left;
            }
            all.push(Step { d, at, here, part });
            from = to;
        }
        Way {
            r,
            steps: all,
            ground: ground.map(|d| (d, through)),
        }
    }

    /// The light that comes from a way in cd/m², when the sun has 1 lux outside of the air, by the
    /// sine of how high the sun is and the cosine between it and the way. With `even` it is
    /// scattered everywhere the same and only once, and the second is what a light of 1 from all
    /// around becomes.
    fn along(&self, way: &Way, sun: f64, angle: f64, even: bool) -> (Rgb, Rgb) {
        let air = match even {
            true => 0.25 / PI,
            false => 3.0 / (16.0 * PI) * (1.0 + angle * angle),
        };
        let dust = if even { air } else { ahead(angle) };
        let (mut light, mut again) = ([0.0; 3], [0.0; 3]);
        for Step { d, at, here, part } in &way.steps {
            let high = (way.r * sun + d * angle) / at.r;
            let arrives = self.of_sun(at, high);
            let more = match even {
                true => [0.0; 3],
                false => self.scattered_more(at.r, high),
            };
            for i in 0..3 {
                let all = here.air[i] + here.dust;
                let sends = arrives[i] * (here.air[i] * air + here.dust * dust) + all * more[i];
                light[i] += part[i] * sends;
                again[i] += part[i] * all;
            }
        }
        if let Some((d, through)) = way.ground {
            let high = (way.r * sun + d * angle) / GROUND;
            let arrives = self.of_sun(&Height::of(GROUND), high);
            for i in 0..3 {
                light[i] += through[i] * arrives[i] * high.max(0.0) * EARTH[i] / PI;
            }
        }
        (light, again)
    }

    /// The same for somebody who stands on the ground and looks up by an angle with this sine,
    /// for each of the cosines between that and the sun.
    pub fn seen(&self, high: f64, sun: f64, angles: impl Iterator<Item = f64>, to: &mut Vec<Rgb>) {
        let way = self.way(GROUND + EYE, high, 24);
        for angle in angles {
            to.push(self.along(&way, sun, angle, false).0);
        }
    }

    /// How much of the sun arrives at the ground.
    pub fn arrives(&self, sun: f64) -> Rgb {
        self.of_sun(&Height::of(GROUND + 0.001), sun)
    }
}

/// How much is scattered to an angle by what floats in the air (Cornette and Shanks, 1992).
fn ahead(angle: f64) -> f64 {
    let g = AHEAD;
    let under = 1.0 + g * g - 2.0 * g * angle;
    3.0 / (8.0 * PI) * (1.0 - g * g) * (1.0 + angle * angle) / ((2.0 + g * g) * under * sqrt(under))
}

fn further(r: f64, mu: f64, d: f64) -> f64 {
    sqrt((d * d + 2.0 * r * mu * d + r * r).max(GROUND * GROUND))
}

fn to_top(r: f64, mu: f64) -> f64 {
    let is = r * r * (mu * mu - 1.0) + TOP * TOP;
    (-r * mu + sqrt(is.max(0.0))).max(0.0)
}

fn to_ground(r: f64, mu: f64) -> Option<f64> {
    let is = r * r * (mu * mu - 1.0) + GROUND * GROUND;
    (mu < 0.0 && is >= 0.0).then(|| (-r * mu - sqrt(is)).max(0.0))
}

/// How far the `n`th of so many is from the first to the last.
pub(super) fn part(n: usize, all: usize) -> f64 {
    n as f64 / (all - 1) as f64
}

pub(super) fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn look_up(table: &[Rgb], [wide, high]: [usize; 2], at: [f64; 2]) -> Rgb {
    let place = |x: f64, all: usize| {
        let x = x.clamp(0.0, 1.0) * (all - 1) as f64;
        let first = (x as usize).min(all - 2);
        (first, x - first as f64)
    };
    let ((x, f), (y, g)) = (place(at[0], wide), place(at[1], high));
    let row = |y: usize| {
        let (a, b) = (table[y * wide + x], table[y * wide + x + 1]);
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * f)
    };
    let (a, b) = (row(y), row(y + 1));
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * g)
}
