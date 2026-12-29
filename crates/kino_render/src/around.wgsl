// Blurs the light that comes from all around, as rough surfaces of any kind see it. It stands in
// a cube, and each face of each size of that is drawn once.

struct kino_Input {
    // The way through the middle of the picture, and those to its right and to its upper edge.
    right: vec4f,
    up: vec4f,
    ahead: vec4f,
}

@group(0) @binding(0) var<uniform> kino_input: kino_Input;
@group(0) @binding(1) var kino_open: texture_cube<f32>;
@group(0) @binding(2) var kino_evenly: sampler;
// From where the light comes, as somebody sees it who looks along `z`: `x` and `y`, from which size
// of the cube, and how much of it. After the last one there is none. Where the first has less than
// none, all ways count: with `x` it is for something matte, and `y` is how many points of the
// cube to look at along the side of a face.
@group(0) @binding(3) var<uniform> kino_ways: array<vec4f, 1024>;

struct kino_Point {
    @builtin(position) position: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn kino_corner(@builtin(vertex_index) n: u32) -> kino_Point {
    let at = vec2f(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0;
    return kino_Point(vec4f(at, 0.0, 1.0), at);
}

fn kino_way(at: vec2f) -> vec3f {
    return normalize(
        kino_input.right.xyz * at.x + kino_input.up.xyz * at.y + kino_input.ahead.xyz,
    );
}

// Half as fine: each point is the mean of four.
@fragment
fn kino_halved(point: kino_Point) -> @location(0) vec4f {
    return textureSampleLevel(kino_open, kino_evenly, kino_way(point.at), 0.0);
}

// What comes from everywhere, and from each side as much as something wide open to it sees. A sun
// between two ways would be missed, or count twice.
fn kino_summed(z: vec3f, whole: vec4f) -> vec3f {
    var all = vec3f(0.0);
    var sum = 0.0;
    let side = i32(whole.y);
    for (var i = 0; i < side * side; i++) {
        let on = (vec2f(vec2i(i % side, i / side)) + 0.5) * 2.0 / whole.y - 1.0;
        let far = 1.0 + dot(on, on);
        let part = 1.0 / (far * sqrt(far));
        let ways = array(vec3f(1.0, on), vec3f(on.y, 1.0, on.x), vec3f(on, 1.0));
        for (var k = 0; k < 6; k++) {
            let way = ways[k % 3] * select(1.0, -1.0, k > 2);
            let along = dot(way, z) / sqrt(far);
            if along <= 0.0 {
                continue;
            }
            // Something matte, or a mirror as rough as it can be (see `spread`).
            let more = part * select(along / (1.0 + along), along, whole.x > 0.0);
            all += more * textureSampleLevel(kino_open, kino_evenly, way, whole.z).rgb;
            sum += more;
        }
    }
    return all / sum;
}

// What comes from all ways around the one that this point stands for.
@fragment
fn kino_blurred(point: kino_Point) -> @location(0) vec4f {
    let z = kino_way(point.at);
    let first = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(z.y) > 0.9);
    let x = normalize(cross(first, z));
    let y = cross(z, x);
    var all = vec3f(0.0);
    let whole = kino_ways[0];
    if whole.w < 0.0 {
        return vec4f(kino_summed(z, whole), 1.0);
    }
    for (var i = 0u; i < 1024u; i++) {
        let one = kino_ways[i];
        if one.w == 0.0 {
            break;
        }
        let way = x * one.x + y * one.y + z * sqrt(max(1.0 - dot(one.xy, one.xy), 0.0));
        all += one.w * textureSampleLevel(kino_open, kino_evenly, way, one.z).rgb;
    }
    return vec4f(all, 1.0);
}
