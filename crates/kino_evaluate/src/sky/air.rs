//! What light becomes on its way through the air (Hillaire, "A Scalable and Production Ready Sky
//! and Atmosphere Rendering Technique", 2020). All of it is calculated here and not on the card,
//! so that a sky has the same bits everywhere. Lengths are in kilometers.

use std::f64::consts::PI;
use std::sync::Arc;

use kino_document::World;
use kino_math::{atan2, exp, sqrt};

pub(super) type Rgb = [f64; 3];

/// What air there is, and what is below it. Without any all is 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirIs {
    /// From the middle of the world to the ground, and to where the air ends.
    ground: f64,
    top: f64,
    /// What one kilometer of air at the ground scatters: the air itself, what floats in it, and
    /// how much of that is lost altogether. Then what a band high up, such as ozone, takes at most.
    air: Rgb,
    dust: [Rgb; 2],
    band: Rgb,
    /// After how many kilometers up there is a third as much, of the air and of what floats in it.
    less: [f64; 2],
    /// Where the band is, and how far up and down it goes.
    middle: f64,
    wide: f64,
    /// How much more of the light goes on ahead that meets something that floats in the air.
    ahead: Rgb,
    /// How much of the light the ground far away sends back.
    pub color: Rgb,
    /// How high the one stands who looks.
    eyes: f64,
}

impl AirIs {
    /// Numbers with which nothing can be calculated are what is nearest to them.
    pub fn of(world: &World) -> Self {
        let fine = |x: f64, least: f64| if x.is_finite() { x.max(least) } else { least };
        let some = |all: [f64; 3]| all.map(|x| fine(x, 0.0));
        let ground = fine(world.ground.radius, 1.0).min(1e6);
        let air = world.air.as_ref();
        let height = air.map_or(1.0, |is| fine(is.height, 0.1).min(1e6));
        let dust = air.and_then(|is| is.dust.as_ref());
        let band = air.and_then(|is| is.band.as_ref());
        Self {
            ground,
            top: ground + height,
            air: air.map_or([0.0; 3], |is| some(is.scatters)),
            dust: dust.map_or([[0.0; 3]; 2], |is| [some(is.scatters), some(is.takes)]),
            band: band.map_or([0.0; 3], |is| some(is.takes)),
            less: [
                air.map_or(1.0, |is| fine(is.falloff, 1e-3)),
                dust.map_or(1.0, |is| fine(is.falloff, 1e-3)),
            ],
            middle: band.map_or(0.0, |is| fine(is.middle, 0.0)),
            wide: band.map_or(1.0, |is| fine(is.wide, 1e-3)),
            ahead: dust.map_or([0.0; 3], |is| is.ahead.map(|x| fine(x, -0.99).min(0.99))),
            color: some(world.ground.color),
            eyes: fine(world.ground.eyes, 1e-4).min(height * 0.5),
        }
    }

    /// How far below the horizon the first of all ways is that surely ends on the ground, as an
    /// angle. In between nothing is calculated, because there the world is round.
    pub fn dip(&self) -> f64 {
        let is = self.ground / (self.ground + self.eyes);
        let angle = atan2(sqrt((1.0 - is * is).max(0.0)), is);
        (angle * 1e4).ceil() / 1e4
    }
}

/// How many ways, and how many heights.
const REACH: [usize; 2] = [128, 32];
const MORE: [usize; 2] = [32, 16];

/// The air, and all about it that does not depend on where a sun is.
#[derive(Debug)]
pub(super) struct Air {
    is: AirIs,
    /// The sine of half of what a sun takes up of the sky.
    sun: f64,
    /// How many times as much floats in it as on a clear day.
    haze: f64,
    /// How much light comes in from without, by how high something is and where it comes from.
    reach: Arc<Vec<Rgb>>,
    /// How much of the light of the sun is there after it was scattered more than once.
    more: Vec<Rgb>,
}

/// What a kilometer does at a height.
struct Here {
    air: Rgb,
    dust: Rgb,
    lost: Rgb,
}

/// How far something is from the middle of the world, and what follows from it.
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
    fn of(is: &AirIs, r: f64) -> Self {
        let AirIs { ground, top, .. } = *is;
        let whole = sqrt(top * top - ground * ground);
        let rho = sqrt((r * r - ground * ground).max(0.0));
        Self {
            r,
            horizon: -sqrt((1.0 - (ground / r) * (ground / r)).max(0.0)),
            least: top - r,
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
    /// `sun` is how large the sun is. `before` is the same air for a sun of another size: only
    /// what is scattered more than once depends on that.
    pub fn new(of: AirIs, haze: f64, sun: f64, before: Option<&Self>) -> Self {
        let mut is = Self {
            is: of,
            sun,
            haze,
            reach: Arc::default(),
            more: Vec::new(),
        };
        is.reach = match before {
            Some(before) => Arc::clone(&before.reach),
            None => {
                let [wide, high] = REACH;
                let all = (0..wide * high).map(|at| {
                    let (r, mu) = is.at_reach(at % wide, at / wide);
                    is.reached(r, mu)
                });
                Arc::new(all.collect())
            }
        };
        let AirIs { ground, top, .. } = of;
        let [wide, high] = MORE;
        for at in 0..wide * high {
            // Most changes while the sun goes down.
            let mu = part(at % wide, wide) * 2.0 - 1.0;
            let mu = mu * mu.abs();
            let r = ground + 0.001 + part(at / wide, high) * (top - ground - 0.002);
            is.more.push(is.scattered(r, mu));
        }
        is
    }

    fn here(&self, r: f64) -> Here {
        let is = &self.is;
        let h = (r - is.ground).max(0.0);
        let air = exp(-h / is.less[0]);
        let dust = exp(-h / is.less[1]) * self.haze;
        let band = (1.0 - (h - is.middle).abs() / is.wide).max(0.0);
        let [scatters, takes] = is.dust;
        Here {
            air: is.air.map(|x| x * air),
            dust: scatters.map(|x| x * dust),
            lost: [0, 1, 2].map(|i| is.air[i] * air + takes[i] * dust + is.band[i] * band),
        }
    }

    /// The height and the way of a place in the table (Bruneton, 2008).
    fn at_reach(&self, x: usize, y: usize) -> (f64, f64) {
        let AirIs { ground, top, .. } = self.is;
        let whole = sqrt(top * top - ground * ground);
        let rho = whole * part(y, REACH[1]);
        let r = sqrt(rho * rho + ground * ground);
        let [least, most] = [top - r, rho + whole];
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
        let long = self.to_top(r, mu);
        let mut lost = [0.0; 3];
        for n in 0..STEPS {
            let d = long * (n as f64 + 0.5) / STEPS as f64;
            let here = self.here(self.further(r, mu, d));
            lost = [0, 1, 2].map(|i| lost[i] + here.lost[i]);
        }
        lost.map(|x| exp(-x * long / STEPS as f64))
    }

    /// How much of the light of a sun arrives at a height that is seen in this way. The ground
    /// covers it little by little.
    fn of_sun(&self, at: &Height, mu: f64) -> Rgb {
        let seen = smooth((mu - at.horizon) / self.sun * 0.5 + 0.5);
        if seen == 0.0 {
            return [0.0; 3];
        }
        let x = (self.to_top(at.r, mu.max(at.horizon)) - at.least) / (at.most - at.least);
        look_up(&self.reach, REACH, [x, at.up]).map(|x| x * seen)
    }

    fn scattered_more(&self, r: f64, mu: f64) -> Rgb {
        let y = (r - self.is.ground) / (self.is.top - self.is.ground);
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
        let ground = self.to_ground(r, mu);
        let long = ground.unwrap_or_else(|| self.to_top(r, mu));
        let mut through = [1.0; 3];
        let mut from = 0.0;
        let mut all = Vec::with_capacity(steps);
        for n in 0..steps {
            // Most of the air is near.
            let to = (n as f64 + 1.0) / steps as f64;
            let to = long * to * to;
            let step = to - from;
            let d = from + step * 0.5;
            let at = Height::of(&self.is, self.further(r, mu, d));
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
        let dust = match even {
            true => [air; 3],
            false => self.is.ahead.map(|g| ahead(g, angle)),
        };
        let (mut light, mut again) = ([0.0; 3], [0.0; 3]);
        for Step { d, at, here, part } in &way.steps {
            let high = (way.r * sun + d * angle) / at.r;
            let arrives = self.of_sun(at, high);
            let more = match even {
                true => [0.0; 3],
                false => self.scattered_more(at.r, high),
            };
            for i in 0..3 {
                let all = here.air[i] + here.dust[i];
                let sent = here.air[i] * air + here.dust[i] * dust[i];
                let sends = arrives[i] * sent + all * more[i];
                light[i] += part[i] * sends;
                again[i] += part[i] * all;
            }
        }
        if let Some((d, through)) = way.ground {
            let high = (way.r * sun + d * angle) / self.is.ground;
            let arrives = self.of_sun(&Height::of(&self.is, self.is.ground), high);
            for i in 0..3 {
                light[i] += through[i] * arrives[i] * high.max(0.0) * self.is.color[i] / PI;
            }
        }
        (light, again)
    }

    /// The same for somebody who stands on the ground and looks up by an angle with this sine,
    /// for each of the cosines between that and the sun.
    pub fn seen(&self, high: f64, sun: f64, angles: impl Iterator<Item = f64>, to: &mut Vec<Rgb>) {
        let way = self.way(self.is.ground + self.is.eyes, high, 24);
        for angle in angles {
            to.push(self.along(&way, sun, angle, false).0);
        }
    }

    /// How much of the sun arrives at the ground.
    pub fn arrives(&self, sun: f64) -> Rgb {
        self.of_sun(&Height::of(&self.is, self.is.ground + 0.001), sun)
    }

    fn further(&self, r: f64, mu: f64, d: f64) -> f64 {
        sqrt((d * d + 2.0 * r * mu * d + r * r).max(self.is.ground * self.is.ground))
    }

    fn to_top(&self, r: f64, mu: f64) -> f64 {
        let is = r * r * (mu * mu - 1.0) + self.is.top * self.is.top;
        (-r * mu + sqrt(is.max(0.0))).max(0.0)
    }

    fn to_ground(&self, r: f64, mu: f64) -> Option<f64> {
        let is = r * r * (mu * mu - 1.0) + self.is.ground * self.is.ground;
        (mu < 0.0 && is >= 0.0).then(|| (-r * mu - sqrt(is)).max(0.0))
    }
}

/// How much is scattered to an angle by what floats in the air (Cornette and Shanks, 1992).
fn ahead(g: f64, angle: f64) -> f64 {
    let under = 1.0 + g * g - 2.0 * g * angle;
    3.0 / (8.0 * PI) * (1.0 - g * g) * (1.0 + angle * angle) / ((2.0 + g * g) * under * sqrt(under))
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
