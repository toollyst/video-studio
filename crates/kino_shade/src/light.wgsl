// What a surface sends to the camera. All directions have length 1 and point away from it.
// `sun` and `around` are what a white, matte surface that faces the light would send.
//
// Reflections: GGX with the height-correlated term of Smith. What bounces more than once is
// given back as in Turquin, "Practical multiple scattering compensation for microfacet models"
// (2019). Matte surfaces: Portsmouth, Kutz and Hill, "EON: A practical energy-preserving rough
// diffuse BRDF" (2024). How the layers lie on each other: OpenPBR Surface 1.1.

const kino_PI: f32 = 3.14159265358979;

// How much of the light from all around GGX sends back: x times the reflection straight on and
// y times the one at the edge. A column has one angle, a row one roughness.
@group(0) @binding(2) var kino_split: texture_2d<f32>;

// The cosines between the surface, the camera, the sun and the direction halfway to the sun.
struct kino_Angles {
    nv: f32,
    nl: f32,
    nh: f32,
    vh: f32,
    lv: f32,
    // The square of the sine between the surface and halfway, which stays exact when it is small.
    across: f32,
}

fn kino_sent_back(mu: f32, r: f32) -> vec2f {
    // The first column is at 0.0001, which is the least that `mu` is.
    let at = vec2f((sqrt(mu) - 0.01) / 0.99, r) * 31.0;
    let low = min(vec2i(at), vec2i(30));
    let part = at - vec2f(low);
    let a = textureLoad(kino_split, low, 0).xy;
    let b = textureLoad(kino_split, low + vec2i(1, 0), 0).xy;
    let c = textureLoad(kino_split, low + vec2i(0, 1), 0).xy;
    let d = textureLoad(kino_split, low + vec2i(1, 1), 0).xy;
    return mix(mix(a, b, part.x), mix(c, d, part.x), part.y);
}

fn kino_fifth(x: f32) -> f32 {
    let two = x * x;
    return two * two * x;
}

// A mirror of one roughness, without what it is made of. All that is the same for metal and for
// something clear is in here, because looking into the table is slow.
struct kino_Mirror {
    // What comes back from all around, see `kino_split`, and how much of it bounces again.
    around: vec2f,
    again: f32,
    // The same for the sun.
    sun: f32,
    sun_again: f32,
}

fn kino_mirror(r: f32, is: kino_Angles) -> kino_Mirror {
    var mirror: kino_Mirror;
    mirror.around = kino_sent_back(is.nv, r);
    mirror.again = 1.0 / (mirror.around.x + mirror.around.y) - 1.0;
    if is.nl > 0.0 {
        // The sun is a point here, and in a perfect mirror it would be brighter than any number.
        let blurred = max(r, 0.045);
        mirror.sun_again = mirror.again;
        if r < blurred {
            let split = kino_sent_back(is.nv, blurred);
            mirror.sun_again = 1.0 / (split.x + split.y) - 1.0;
        }
        let a = blurred * blurred;
        let two = a * a;
        let k = a / (is.across + is.nh * is.nh * two);
        let g = is.nl * sqrt(is.nv * is.nv * (1.0 - two) + two)
            + is.nv * sqrt(is.nl * is.nl * (1.0 - two) + two);
        mirror.sun = k * k * 0.5 / g * is.nl;
    }
    return mirror;
}

// What it sends back when straight on and at the edge it reflects so much. Four at a time, so
// that three can be a metal and the fourth something clear.
fn kino_mirror_around(f0: vec4f, f90: vec4f, split: vec2f, again: f32) -> vec4f {
    return (split.x * f0 + split.y * f90) * (1.0 + f0 * again);
}

fn kino_mirror_sun(f0: vec4f, f90: vec4f, mirror: kino_Mirror, is: kino_Angles) -> vec4f {
    let f = f0 + (f90 - f0) * kino_fifth(1.0 - is.vh);
    return mirror.sun * f * (1.0 + f0 * mirror.sun_again);
}

// A matte surface of one roughness.
struct kino_Matte {
    r: f32,
    // How much a white one sends back at once, straight on and as the mean of all angles.
    once: f32,
    mean: f32,
    // The colors of what bounces once and of what bounces again.
    rho: vec3f,
    again: vec3f,
}

fn kino_matte(rho: vec3f, r: f32) -> kino_Matte {
    let once = 1.0 / (1.0 + (0.5 - 2.0 / (3.0 * kino_PI)) * r);
    let mean = (1.0 + (2.0 / 3.0 - 28.0 / (15.0 * kino_PI)) * r) * once;
    return kino_Matte(r, once, mean, rho, rho * rho * mean / (1.0 - rho * (1.0 - mean)));
}

// How much a white one sends back at once at this angle.
fn kino_matte_once(is: kino_Matte, mu: f32) -> f32 {
    let x = 1.0 - mu;
    let g = x * (0.0571085289 + x * (0.491881867 + x * (-0.332181442 + x * 0.0714429953)));
    return (1.0 + is.r * g) * is.once;
}

fn kino_matte_around(matte: kino_Matte, once: f32) -> vec3f {
    return matte.rho * once + matte.again * (1.0 - once);
}

fn kino_matte_sun(matte: kino_Matte, once: f32, is: kino_Angles) -> vec3f {
    if is.nl <= 0.0 {
        return vec3f(0.0);
    }
    let s = is.lv - is.nl * is.nv;
    let st = select(s, s / max(is.nl, is.nv), s > 0.0);
    let more = max(1e-7, 1.0 - once) * max(1e-7, 1.0 - kino_matte_once(matte, is.nl))
        / max(1e-7, 1.0 - matte.mean);
    return (matte.rho * matte.once * (1.0 + matte.r * st) + matte.again * more) * is.nl;
}

// The reflection straight on between two that slow light down by so much.
fn kino_straight_on(ior: f32) -> f32 {
    let x = (ior - 1.0) / (ior + 1.0);
    return x * x;
}

fn kino_light(
    s: Surface, n: vec3f, v: vec3f, toward_sun: vec3f, sun: vec3f, around: vec3f, at: vec2f,
) -> vec3f {
    let both = toward_sun + v;
    let h = both / max(length(both), 1e-6);
    let side = cross(n, h);
    let is = kino_Angles(
        max(dot(n, v), 1e-4), dot(n, toward_sun), dot(n, h), clamp(dot(v, h), 0.0, 1.0),
        dot(toward_sun, v), dot(side, side),
    );
    let c = s.coat_weight;
    let one = vec3f(1.0);

    // What is below: something matte with a clear surface, or metal. A rough coat blurs it.
    let four = s.roughness * s.roughness * s.roughness * s.roughness;
    let coat_two = s.coat_roughness * s.coat_roughness;
    let r = mix(s.roughness, sqrt(sqrt(min(1.0, four + 2.0 * coat_two * coat_two))), c);
    var under = s.ior / s.coat_ior;
    under = select(under, 1.0 / under, under < 1.0);
    let clear = min(s.specular_weight * kino_straight_on(mix(s.ior, under, c)), 1.0);
    // Metal in the first three, and what is clear in the last. Of that the edge is close to the
    // exact formula, in which only the edge itself reflects everything.
    let f0 = vec4f(s.base_color, clear);
    let f90 = vec4f(one, min(1.0, 10.0 * sqrt(clear)));
    let mirror = kino_mirror(r, is);
    let mirror_sun = kino_mirror_sun(f0, f90, mirror, is);
    let mirror_around = kino_mirror_around(f0, f90, mirror.around, mirror.again);
    let matte = kino_matte(s.base_color, s.diffuse_roughness);
    let once = kino_matte_once(matte, is.nv);
    let strong = min(s.specular_weight, 1.0);
    let through = 1.0 - mirror_around.w;
    var from_sun = mix(
        mirror_sun.w + through * kino_matte_sun(matte, once, is), strong * mirror_sun.xyz,
        s.metalness,
    );
    var from_around = mix(
        mirror_around.w + through * kino_matte_around(matte, once), strong * mirror_around.xyz,
        s.metalness,
    );
    var glow = s.emission;

    if c > 0.0 {
        let edge = kino_straight_on(s.coat_ior);
        let film = kino_mirror(s.coat_roughness, is);
        let coat_sun = kino_mirror_sun(vec4f(edge), vec4f(1.0), film, is).x;
        let coat_around = kino_mirror_around(vec4f(edge), vec4f(1.0), film.around, film.again).x;
        // Light that comes back from below is partly thrown down again, and some of it stays.
        let mean = (s.coat_ior - 1.0) / (4.08567 + 1.00071 * s.coat_ior);
        let rough = 1.0 - (1.0 - mean) / (s.coat_ior * s.coat_ior);
        let clean = edge + (1.0 - edge) * kino_fifth(1.0 - is.nv);
        let blur = mix(mix(1.0, s.roughness, clear), s.roughness, s.metalness);
        let kept = clamp(mix(clean, rough, blur), 0.0, 1.0);
        let split = kino_sent_back(1.0, r);
        let below_1 = kino_mirror_around(f0, f90, split, 1.0 / (split.x + split.y) - 1.0);
        let below = mix(
            below_1.w + (1.0 - below_1.w) * kino_matte_around(matte, matte.once),
            strong * below_1.xyz, s.metalness,
        );
        let dark = mix(
            one, (1.0 - kept) / max(one - below * kept, vec3f(1e-6)), c * s.coat_darkening,
        );
        let reaches = 1.0 - c * coat_around;
        from_sun = c * coat_sun + reaches * dark * from_sun;
        from_around = c * coat_around + reaches * dark * from_around;
        glow = reaches * glow;
    }
    return from_sun * sun + from_around * around + glow;
}
