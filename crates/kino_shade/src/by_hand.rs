//! The light of a surface once more, for the tests of several crates: in 64 bits, with nothing
//! taken from the shader. Colors are grey here, because each of the three numbers is by itself.

// Each crate needs another part of it.
#![allow(dead_code, clippy::disallowed_methods)]

use std::collections::BTreeMap;
use std::f64::consts::PI;

/// So many directions on each side of the square that is added up.
const FINE: usize = 128;

/// What GGX sends back at this cosine and roughness, worked out over the normals that are seen
/// from there (Heitz, "Sampling the GGX distribution of visible normals", 2018).
pub fn sent_back(mu: f64, r: f64) -> [f64; 2] {
    let (a, side) = (r * r, (1.0 - mu * mu).sqrt());
    let hidden = |z: f64| ((1.0 + a * a * (1.0 / (z * z) - 1.0)).sqrt() - 1.0) / 2.0;
    let long = (a * a * side * side + mu * mu).sqrt();
    let (vx, vz) = (a * side / long, mu / long);
    let (mut straight, mut edge) = (0.0, 0.0);
    for i in 0..FINE {
        for j in 0..FINE {
            let [i, j] = [i, j].map(|x| (x as f64 + 0.5) / FINE as f64);
            let (out, around) = (i.sqrt(), 2.0 * PI * j);
            let p = out * around.cos();
            let q = (1.0 - vz) / 2.0 * (1.0 - p * p).sqrt() + (1.0 + vz) / 2.0 * out * around.sin();
            let up = (1.0 - p * p - q * q).max(0.0).sqrt();
            // Across is y, and what is left lies in the plane of the view and the normal.
            let h = [a * (up * vx - q * vz), a * p, (up * vz + q * vx).max(0.0)];
            let long = h.iter().map(|x| x * x).sum::<f64>().sqrt();
            let h = h.map(|x| x / long);
            let vh = side * h[0] + mu * h[2];
            let lz = 2.0 * vh * h[2] - mu;
            if lz > 0.0 && vh > 0.0 {
                let sent = (1.0 + hidden(mu)) / (1.0 + hidden(mu) + hidden(lz));
                let fifth = (1.0 - vh).powi(5);
                straight += sent * (1.0 - fifth);
                edge += sent * fifth;
            }
        }
    }
    [straight, edge].map(|sum| sum / (FINE * FINE) as f64)
}

/// A surface, as the graphics card gets it: base color, metalness, roughness, diffuse roughness,
/// specular weight, ior, the weight, roughness, ior and darkening of its coat, emission, opacity.
/// Of the colors only red counts.
pub type Is = [f64; 16];

/// What it has worked out so far of what GGX sends back.
#[derive(Default)]
pub struct Known(BTreeMap<[u64; 2], [f64; 2]>);

impl Known {
    fn sent(&mut self, mu: f64, r: f64) -> [f64; 2] {
        let is = self.0.entry([mu, r].map(f64::to_bits));
        *is.or_insert_with(|| sent_back(mu, r))
    }

    /// One layer of mirrors in the light of the sun and in that from all around.
    fn mirror(&mut self, f0: f64, f90: f64, r: f64, to: &Angles) -> [f64; 2] {
        let mut sent = |r| {
            let [a, b] = self.sent(to.nv, r);
            (a * f0 + b * f90, 1.0 + f0 * (1.0 - a - b) / (a + b))
        };
        let (around, more) = sent(r);
        let around = around * more;
        if to.nl <= 0.0 {
            return [0.0, around];
        }
        let r = r.max(0.045);
        let two = r.powi(4);
        let d = two / (PI * (to.nh * to.nh * (two - 1.0) + 1.0).powi(2));
        let long = |x: f64| (x * x + two * (1.0 - x * x)).sqrt();
        let g = 0.5 / (to.nl * long(to.nv) + to.nv * long(to.nl));
        let f = f0 + (f90 - f0) * (1.0 - to.vh).powi(5);
        [PI * d * g * f * sent(r).1 * to.nl, around]
    }

    /// What it sends to the camera. `n`, `v` and `l` point away from it and have length 1.
    pub fn light(
        &mut self,
        is: &Is,
        n: [f64; 3],
        v: [f64; 3],
        l: [f64; 3],
        light: [f64; 2],
    ) -> f64 {
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let half = [0, 1, 2].map(|i| v[i] + l[i]);
        let half = half.map(|x| x / dot(half, half).sqrt());
        let to = Angles {
            nv: dot(n, v).max(1e-4),
            nl: dot(n, l),
            nh: dot(n, half),
            vh: dot(v, half),
        };
        let facing = Angles {
            nv: 1.0,
            nl: 0.0,
            ..to
        };
        let mix = |a: f64, b: f64, part: f64| a * (1.0 - part) + b * part;
        let straight = |ior: f64| ((ior - 1.0) / (ior + 1.0)).powi(2);

        let [
            rho,
            _,
            _,
            metalness,
            roughness,
            rough_below,
            weight,
            ior,
            ..,
        ] = *is;
        let [
            ..,
            c,
            coat_roughness,
            coat_ior,
            darkening,
            emission,
            _,
            _,
            _,
        ] = *is;
        let wide = roughness.powi(4) + 2.0 * coat_roughness.powi(4);
        let wide = wide.min(1.0).powf(0.25);
        let r = mix(roughness, wide, c);
        let under = ior / coat_ior;
        let under = mix(ior, under.max(1.0 / under), c);
        let f0 = (weight * straight(under)).min(1.0);
        let f90 = (10.0 * f0.sqrt()).min(1.0);
        let strong = weight.min(1.0);
        let mut base = |to: &Angles| {
            let [sun, around] = self.mirror(f0, f90, r, to);
            let matte = matte(rho, rough_below, to, dot(l, v));
            let metal = self.mirror(rho, 1.0, r, to);
            let clear = [sun, around];
            let clear = [0, 1].map(|i| clear[i] + (1.0 - around) * matte[i]);
            [0, 1].map(|i| mix(clear[i], strong * metal[i], metalness))
        };
        let below = base(&to);
        let back = base(&facing)[1];

        let coat_0 = straight(coat_ior);
        let coat = self.mirror(coat_0, 1.0, coat_roughness, &to);
        let clean = coat_0 + (1.0 - coat_0) * (1.0 - to.nv).powi(5);
        let mean = (coat_ior - 1.0) / (4.08567 + 1.00071 * coat_ior);
        let blurred = 1.0 - (1.0 - mean) / coat_ior.powi(2);
        let blur = mix(mix(1.0, roughness, f0), roughness, metalness);
        let kept = mix(clean, blurred, blur);
        let dark = mix(1.0, (1.0 - kept) / (1.0 - back * kept), c * darkening);
        let through = 1.0 - c * coat[1];
        let sent = [0, 1].map(|i| light[i] * (c * coat[i] + through * dark * below[i]));
        sent[0] + sent[1] + through * emission
    }
}

struct Angles {
    nv: f64,
    nl: f64,
    nh: f64,
    vh: f64,
}

/// EON, as its authors write it.
fn matte(rho: f64, r: f64, to: &Angles, lv: f64) -> [f64; 2] {
    let (c1, c2) = (0.5 - 2.0 / (3.0 * PI), 2.0 / 3.0 - 28.0 / (15.0 * PI));
    let af = 1.0 / (1.0 + c1 * r);
    let once = |mu: f64| {
        let g = [0.0571085289, 0.491881867, -0.332181442, 0.0714429953];
        let g = g.iter().zip(1..).map(|(x, i)| x * (1.0 - mu).powi(i));
        af * (1.0 + r * g.sum::<f64>())
    };
    let mean = af * (1.0 + c2 * r);
    let many = rho * rho * mean / (1.0 - rho * (1.0 - mean));
    let around = rho * once(to.nv) + many * (1.0 - once(to.nv));
    if to.nl <= 0.0 {
        return [0.0, around];
    }
    let s = lv - to.nl * to.nv;
    let s = if s > 0.0 { s / to.nl.max(to.nv) } else { s };
    let left = |x: f64| (1.0 - x).max(1e-7);
    let again = many * left(once(to.nv)) * left(once(to.nl)) / left(mean);
    [(rho * af * (1.0 + r * s) + again) * to.nl, around]
}

/// The way a surface faces in some tests.
pub const UP: [f64; 3] = [0.0, 0.0, 1.0];

/// White surfaces and the angle they are seen at: every roughness, plastic and metal, without a
/// coat and with two sorts of it.
pub fn white() -> Vec<(Is, [f64; 3])> {
    let mut all = Vec::new();
    for rough in 0..=10 {
        for (c, coat_r) in [(0.0, 0.0), (1.0, 0.0), (1.0, 0.5)] {
            for metalness in [0.0, 1.0] {
                for angle in [0.0, 30.0, 60.0, 75.0, 85.0_f64] {
                    let r = f64::from(rough) / 10.0;
                    let is = [
                        [1.0, 1.0, 1.0, metalness],
                        [r, 0.0, 1.0, 1.5],
                        [c, coat_r, 1.6, 1.0],
                        [0.0, 0.0, 0.0, 1.0],
                    ];
                    let is = std::array::from_fn(|i| is[i / 4][i % 4]);
                    let (sin, cos) = angle.to_radians().sin_cos();
                    all.push((is, [sin, 0.0, cos]));
                }
            }
        }
    }
    all
}

/// Whether it gives back what it got, and not more.
pub fn is_white(is: &Is, sent: f64, most: f64) {
    assert!(sent <= most, "{sent} {is:?}");
    let metal = is[3] == 1.0 && is[8] == 0.0;
    assert!(!metal || sent >= 0.98, "{sent} {is:?}");
}

/// Paints that want more than to say what a surface is like, and the line where they do. Of the
/// first six, somebody could think that the shader that draws has it.
pub fn wrong_paints() -> [(String, u32); 8] {
    let inside = |line: &str| {
        format!(
            "fn surface(at: Point, own: Surface) -> Surface {{\n    var s = own;\n    {line}\n    return s;\n}}\n"
        )
    };
    let nothing = inside("");
    [
        (inside("s.base_color *= sun;"), 3),
        (inside("s.base_color *= around;"), 3),
        (inside("s.base_color.x = lens.x;"), 3),
        (inside("s.base_color = kino_rows[0].base_color;"), 3),
        (inside("s.base_color.x = kino_fifth(1.0);"), 3),
        (
            format!("\n@group(0) @binding(0) var<uniform> x: vec4f;\n{nothing}"),
            2,
        ),
        (
            format!("{nothing}fn max(a: f32, b: f32) -> f32 {{ return a; }}"),
            6,
        ),
        (inside("s = Surface(vec3f(), 1.0);"), 3),
    ]
}

/// Random numbers that are the same every time.
pub struct Dice(pub u64);

impl Dice {
    pub fn between(&mut self, least: f64, most: f64) -> f64 {
        self.0 = self.0.wrapping_mul(0x5851_f42d_4c95_7f2d).wrapping_add(1);
        least + (most - least) * (self.0 >> 33) as f64 / f64::from(1_u32 << 31)
    }

    /// A way that points out of a surface that faces `n`.
    pub fn out_of(&mut self, n: [f64; 3]) -> [f64; 3] {
        loop {
            let way = [0; 3].map(|_| self.between(-1.0, 1.0));
            let long = way.iter().map(|x| x * x).sum::<f64>().sqrt();
            let faces: f64 = way.iter().zip(n).map(|(a, b)| a * b).sum();
            if (0.1..1.0).contains(&long) && faces > 0.0 {
                return way.map(|x| x / long);
            }
        }
    }
}
