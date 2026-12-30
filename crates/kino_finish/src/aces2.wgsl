// SPDX-License-Identifier: Apache-2.0
// Copyright Contributors to the ACES Project.
// Ported and modified from aces-core 069b0bc (Lib.Academy.OutputTransform.ctl,
// Lib.Academy.Tonescale.ctl).

// The same as `aces2.rs`, which says more about it and makes the numbers.

struct Aces {
    // From ACEScg to J, M and h, and from there to the primaries of sRGB.
    cones: mat3x3f,
    axes: mat3x3f,
    axes_back: mat3x3f,
    cones_back: mat3x3f,
    lightness: f32,
    white: f32,
    level: f32,
    slope: f32,
    half: f32,
    middle: f32,
    chroma: f32,
    // The strongest colours of the screen: J, M, gamma and hue.
    cusps: array<vec4f, 362>,
    // The largest M of ACEScg at each degree, four in one.
    reach: array<vec4f, 91>,
}

@group(0) @binding(2) var<uniform> aces: Aces;

@fragment
fn aces2(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let is = textureLoad(light, vec2u(at.xy), 0);
    return shown(at, aces2_of(graded(alone(is))), is.a);
}

fn squeeze(x: vec3f) -> vec3f {
    let y = pow(abs(x), vec3f(0.42));
    return sign(x) * y / (27.13 + y);
}

fn unsqueeze(x: vec3f) -> vec3f {
    let y = min(abs(x), vec3f(0.99));
    return sign(x) * pow(27.13 * y / (1.0 - y), vec3f(1.0 / 0.42));
}

// How much light a screen should make for this much in ACEScg.
fn aces2_of(light: vec3f) -> vec3f {
    let cones = clamp(light, vec3f(0.0), vec3f(1024.0)) * aces.cones;
    let jab = squeeze(cones) * aces.axes;
    if jab.x <= 0.0 {
        return vec3f(0.0);
    }
    let m = length(jab.yz);
    // The direction of the hue. Grey has none.
    let way = select(vec2f(1.0, 0.0), jab.yz / m, m > 0.0);
    var hue = degrees(atan2(way.y, way.x));
    hue += select(0.0, 360.0, hue < 0.0);

    // The brightness, along the curve.
    let is = min(aces.white * jab.x, 0.99);
    let y = pow(27.13 * is / (1.0 - is), 1.0 / 0.42) / aces.level / 100.0;
    let s = aces.slope * pow(y / (y + aces.half), 1.15);
    let cone = pow(s * s / (s + 0.04) * 100.0 * aces.level, 0.42);
    let seen = cone / (27.13 + cone) / aces.white;
    let j = pow(seen, aces.lightness);

    // `seen / jab.x` is what the lightness became, to the power of 1 / lightness.
    var jm = vec2f(100.0 * j, compress_chroma(seen, j, m, seen / jab.x, way, hue));
    jm = compress_gamut(jm, hue);
    let axis = pow(jm.x / 100.0, 1.0 / aces.lightness);
    return unsqueeze(vec3f(axis, jm.y * way) * aces.axes_back) * aces.cones_back;
}

fn reach(hue: f32) -> f32 {
    let at = min(u32(hue), 359u) + 1u;
    let low = aces.reach[at / 4u][at % 4u];
    let high = aces.reach[(at + 1u) / 4u][(at + 1u) % 4u];
    return mix(low, high, hue - f32(at - 1u));
}

// `n` is the lightness from 0 to 1, and `seen` that to the power of 1 / lightness.
fn compress_chroma(seen: f32, n: f32, m: f32, darker: f32, way: vec2f, hue: f32) -> f32 {
    if m == 0.0 || seen <= 0.0 {
        return 0.0;
    }
    let dark = max(1.0 - n, 0.0);
    let a = way.x;
    let b = way.y;
    let norm = aces.chroma
        * (11.34072 * a + 16.46899 * (a * a - b * b) + 7.8838 * (4.0 * a * a * a - 3.0 * a)
            + 14.66441 * b - 12.74448 * a * b + 9.19364 * (3.0 * b - 4.0 * b * b * b) + 77.12896);
    let limit = seen * reach(hue) / norm;
    let less = toe(limit - m * darker / norm, limit - 0.001, dark * 1.3, sqrt(n * n + 0.005));
    return toe(limit - less, limit, n * 2.4, dark) * norm;
}

fn toe(x: f32, limit: f32, first: f32, second: f32) -> f32 {
    if x > limit {
        return x;
    }
    let b = max(second, 0.001);
    let a = sqrt(first * first + b * b);
    let c = (limit + a) / (limit + b);
    let d = c * x - a;
    return 0.5 * (d + sqrt(d * d + 4.0 * b * c * x));
}

// Pulls what the screen cannot show towards the grey in the middle.
fn compress_gamut(jm: vec2f, hue: f32) -> vec2f {
    if jm.y <= 0.0 || jm.x <= 0.0 || jm.x > 100.0 {
        return vec2f(max(jm.x, 0.0), 0.0);
    }
    // The row of a degree is never further than half a degree from it.
    let near = min(u32(hue), 359u) + 1u;
    let before = select(0u, 1u, hue <= aces.cusps[near].w);
    let after = select(0u, 1u, hue > aces.cusps[near + 1u].w);
    let low = min(near + after - before, 360u);
    let a = aces.cusps[low];
    let b = aces.cusps[low + 1u];
    let cusp = mix(a.xyz, b.xyz, (hue - a.w) / (b.w - a.w));

    // The line along which it is pulled, and where that meets the axis.
    let focus = mix(cusp.x, aces.middle, min(1.3 - cusp.x / 100.0, 1.0));
    let start = mix(cusp.x, 100.0, 0.3);
    var gain = 135.0;
    if jm.x > start {
        let more = log2((100.0 - start) / max(100.0 - jm.x, 0.0001)) / log2(10.0);
        gain *= more * more + 1.0;
    }
    let at = meets(jm, focus, gain);
    let slope = select(100.0 - at, at, at < focus) * (at - focus) / (focus * gain);
    let cusp_at = meets(cusp.xy, focus, gain);

    // Where it leaves what the screen can do.
    let below = estimate(at, slope, 1.0 / 1.14, cusp.xy, cusp_at);
    let up = vec2f(100.0 - cusp.x, cusp.y);
    let above = estimate(100.0 - at, -slope, cusp.z, up, 100.0 - cusp_at);
    let round = 0.12 * cusp.y;
    let h = max(round - abs(below - above), 0.0) / round;
    let edge = min(below, above) - h * h * h * round / 6.0;
    if edge <= 0.0 {
        return vec2f(jm.x, 0.0);
    }
    let far = estimate(at, slope, 1.0 / aces.lightness, vec2f(100.0, reach(hue)), 100.0);
    let part = max(edge / far, 0.75);
    let start_m = part * edge;
    var m = jm.y;
    if m > start_m && part < 1.0 {
        let over = far - start_m;
        let scale = over / (over / (edge - start_m) - 1.0);
        let x = (m - start_m) / scale;
        m = start_m + scale * x / (1.0 + x);
    }
    return vec2f(at + m * slope, m);
}

fn meets(jm: vec2f, focus: f32, gain: f32) -> f32 {
    let m = jm.y / gain;
    let a = m / focus;
    if jm.x < focus {
        let b = 1.0 - m;
        return 2.0 * jm.x / (b + sqrt(b * b + 4.0 * a * jm.x));
    }
    let b = 1.0 + m + 100.0 * a;
    let c = 100.0 * m + jm.x;
    return 2.0 * c / (b + sqrt(b * b - 4.0 * a * c));
}

// Where a line meets the curve from the axis to a point.
fn estimate(at: f32, slope: f32, gamma: f32, point: vec2f, start: f32) -> f32 {
    return start * pow(at / start, gamma) * point.y / (point.x - slope * point.y);
}
