// Values of a surface that come from pictures, before a paint gets it.

struct kino_Take {
    // What the value is without the picture.
    instead: vec3f,
    // Bits, from the lowest on: 4 for the value (see `kino_put`), 4 for the picture, 3 for the
    // channel (4 is all), and one each for: from three sides, green points down, mirrored across
    // and down, multiplied with the opacity. Then 2 for the primaries: ours, `kino_SRGB`,
    // `kino_P3`. Then 2 for what is there: the picture, `instead`, or squares.
    bits: u32,
    // From the middle of the surface to that of the picture.
    across: vec3f,
    down: vec3f,
}

@group(0) @binding(3) var<storage, read> kino_takes: array<kino_Take>;
@group(1) @binding(0) var kino_p0: texture_2d<f32>;
@group(1) @binding(1) var kino_p1: texture_2d<f32>;
@group(1) @binding(2) var kino_p2: texture_2d<f32>;
@group(1) @binding(3) var kino_p3: texture_2d<f32>;
@group(1) @binding(4) var kino_p4: texture_2d<f32>;
@group(1) @binding(5) var kino_p5: texture_2d<f32>;
@group(1) @binding(6) var kino_p6: texture_2d<f32>;
@group(1) @binding(7) var kino_p7: texture_2d<f32>;
@group(1) @binding(8) var kino_s0: sampler;
@group(1) @binding(9) var kino_s1: sampler;
@group(1) @binding(10) var kino_s2: sampler;
@group(1) @binding(11) var kino_s3: sampler;
@group(1) @binding(12) var kino_s4: sampler;
@group(1) @binding(13) var kino_s5: sampler;
@group(1) @binding(14) var kino_s6: sampler;
@group(1) @binding(15) var kino_s7: sampler;

// A point of the surface in the space of the thing, and how much each of that changes to the next
// point of the picture that is drawn.
struct kino_Spot {
    place: vec3f,
    place_x: vec3f,
    place_y: vec3f,
    normal: vec3f,
    uv: vec2f,
    uv_x: vec2f,
    uv_y: vec2f,
}

fn kino_sample(picture: u32, at: vec2f, x: vec2f, y: vec2f) -> vec4f {
    switch picture {
        case 0u: { return textureSampleGrad(kino_p0, kino_s0, at, x, y); }
        case 1u: { return textureSampleGrad(kino_p1, kino_s1, at, x, y); }
        case 2u: { return textureSampleGrad(kino_p2, kino_s2, at, x, y); }
        case 3u: { return textureSampleGrad(kino_p3, kino_s3, at, x, y); }
        case 4u: { return textureSampleGrad(kino_p4, kino_s4, at, x, y); }
        case 5u: { return textureSampleGrad(kino_p5, kino_s5, at, x, y); }
        case 6u: { return textureSampleGrad(kino_p6, kino_s6, at, x, y); }
        default: { return textureSampleGrad(kino_p7, kino_s7, at, x, y); }
    }
}

// What the picture has at a place in it.
fn kino_seen(take: kino_Take, at: vec2f, x: vec2f, y: vec2f) -> vec4f {
    if extractBits(take.bits, 17u, 2u) == 2u {
        let square = floor(at * 8.0);
        return vec4f(vec3f(select(0.2, 0.4, fract((square.x + square.y) / 2.0) < 0.25)), 1.0);
    }
    return kino_sample(extractBits(take.bits, 4u, 4u), at, x, y);
}

// The way that a picture of normals says, where the picture goes to `right` and `down`. Neither
// has to have any length.
fn kino_facing(take: kino_Take, at: vec2f, is: vec4f, normal: vec3f, right: vec3f, down: vec3f) -> vec3f {
    let long = vec2f(length(right), length(down));
    if !(min(long.x, long.y) > 0.0) {
        return normal;
    }
    // Every other one is mirrored.
    let mirrored = (take.bits & (1u << 13u)) != 0u;
    let flip = select(vec2f(1.0), 1.0 - 2.0 * (floor(at) - 2.0 * floor(at / 2.0)), mirrored);
    let green = select(-1.0, 1.0, (take.bits & (1u << 12u)) != 0u);
    let way = is.xyz * 2.0 - 1.0;
    return normalize(normal * way.z + right * (flip.x * way.x / long.x)
        + down * (flip.y * green * way.y / long.y));
}

fn kino_no_steeper(x: vec3f) -> vec3f {
    let largest = max(abs(x.x), max(abs(x.y), abs(x.z)));
    return select(vec3f(), x / largest, largest > 0.0);
}

// What a picture says at this point. Of one with normals that is the way, with length 1, and how
// far those were apart that it stands for.
fn kino_look(take: kino_Take, spot: kino_Spot, normals: bool) -> vec4f {
    let turn = transpose(mat2x2f(take.across.xy, take.down.xy));
    let moved = vec2f(take.across.z, take.down.z);
    if (take.bits & (1u << 11u)) == 0u {
        let at = turn * (spot.uv - 0.5) + moved + 0.5;
        let x = turn * spot.uv_x;
        let y = turn * spot.uv_y;
        let is = kino_seen(take, at, x, y);
        if !normals {
            return is;
        }
        // Where to go so that only one of the two becomes larger.
        let along_x = cross(spot.place_y, spot.normal);
        let along_y = cross(spot.normal, spot.place_x);
        let front = select(-1.0, 1.0, dot(spot.place_x, along_x) >= 0.0);
        let right = kino_no_steeper(along_x * x.x + along_y * y.x) * front;
        let down = kino_no_steeper(along_x * x.y + along_y * y.y) * front;
        return vec4f(kino_facing(take, at, is, spot.normal, right, down), is.a);
    }
    var all = vec4f();
    let part = pow(abs(spot.normal), vec3f(4.0));
    let parts = part / (part.x + part.y + part.z);
    let s = select(vec3f(-1.0), vec3f(1.0), spot.normal >= vec3f());
    for (var side = 0; side < 3; side += 1) {
        if parts[side] < 0.001 {
            continue;
        }
        // To the right and down on the picture, seen from this side.
        var right = vec3f(0.0, 0.0, -s.x);
        var down = vec3f(0.0, -1.0, 0.0);
        if side == 1 {
            right = vec3f(1.0, 0.0, 0.0);
            down = vec3f(0.0, 0.0, s.y);
        } else if side == 2 {
            right = vec3f(s.z, 0.0, 0.0);
        }
        let flat = transpose(mat2x3f(right, down));
        let at = turn * (flat * spot.place) + moved;
        var is = kino_seen(take, at, turn * (flat * spot.place_x), turn * (flat * spot.place_y));
        if normals {
            let across = right * take.across.x + down * take.across.y;
            let below = right * take.down.x + down * take.down.y;
            is = vec4f(kino_facing(take, at, is, spot.normal, across, below), is.a);
        }
        all += parts[side] * is;
    }
    // Those that were left out.
    all /= dot(parts, step(vec3f(0.001), parts));
    return select(all, vec4f(normalize(all.xyz), all.a), normals);
}

// The surface with what the pictures say at this point of it. `takes` are the first row and how
// many.
fn kino_pictured(is: Surface, takes: vec2u, place: vec3f, uv: vec2f) -> Surface {
    var own = is;
    // How much something changes to the next point can only be said here, where all come by.
    let spot = kino_Spot(place, dpdx(place), dpdy(place), is.normal, uv, dpdx(uv), dpdy(uv));
    var apart = 0.0;
    for (var i = takes.x; i < takes.x + takes.y; i += 1u) {
        let take = kino_takes[i];
        let slot = extractBits(take.bits, 0u, 4u);
        let seen = extractBits(take.bits, 17u, 2u) != 1u;
        var value = vec4f(take.instead, 1.0);
        // Only here, because a card without real branches does all of it for every point.
        if seen {
            value = kino_look(take, spot, slot == 13u);
        }
        if slot == 13u {
            own.normal = value.xyz;
            apart = value.a;
            continue;
        }
        if seen {
            if (take.bits & (1u << 14u)) != 0u {
                value = vec4f(select(vec3f(), value.rgb / value.a, value.a > 0.0), value.a);
            }
            let primaries = extractBits(take.bits, 15u, 2u);
            if primaries == 1u {
                value = vec4f(kino_SRGB * value.rgb, value.a);
            } else if primaries == 2u {
                value = vec4f(kino_P3 * value.rgb, value.a);
            }
            let channel = extractBits(take.bits, 8u, 3u);
            if channel < 4u {
                value = vec4f(value[channel]);
            }
            value = clamp(value, vec4f(), vec4f(1.0));
        }
        switch slot {
            case 0u: { own.base_color *= value.x; }
            case 1u: { own.base_color *= value.rgb; }
            case 2u: { own.diffuse_roughness = value.x; }
            case 3u: { own.metalness = value.x; }
            case 4u: { own.specular_weight = value.x; }
            case 5u: { own.roughness = value.x; }
            case 6u: { own.ior = max(value.x, 0.001); }
            case 7u: { own.coat_weight = value.x; }
            case 8u: { own.coat_roughness = value.x; }
            case 9u: { own.coat_ior = max(value.x, 0.001); }
            case 10u: { own.coat_darkening = value.x; }
            case 11u: { own.emission *= value.x; }
            case 14u: { own.opacity = value.x; }
            default: { own.emission *= value.rgb; }
        }
    }
    // Small bumps that are too far away to be seen make it rough, twice as much as they spread.
    let long = 1.0 - apart * apart;
    let spread = 2.0 * (1.0 - long) / max(long, 0.0001);
    if spread > 0.0 {
        own.roughness = sqrt(sqrt(min(1.0, pow(own.roughness, 4.0) + spread)));
    }
    return own;
}
