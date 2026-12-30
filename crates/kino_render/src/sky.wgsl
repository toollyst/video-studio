// What is seen of the sky, behind everything. The light from each direction stands in a table,
// and the sun and the stars are made here.

struct kino_Input {
    // The axes of the camera in the world. Then what one metre, one metre ahead, takes up of half
    // the picture, across and up, and by how much to multiply light.
    right: vec4f,
    up: vec4f,
    back: vec4f,
    // How wide a point of the picture is, as an angle, how much of the sky is clear, how many
    // suns there are, and where the rows of a table begin that go down.
    point: vec4f,
    // What is right, up and back is so among the stars. Then how bright those are.
    stars_x: vec4f,
    stars_y: vec4f,
    stars_z: vec4f,
    suns: array<kino_Sun, kino_MOST>,
}

// The way to a sun, and half of what it takes up. Then how bright it is.
struct kino_Sun {
    toward: vec4f,
    disc: vec4f,
}

const kino_MOST = 64;

@group(0) @binding(0) var<uniform> kino_input: kino_Input;
@group(0) @binding(1) var kino_light: texture_2d<f32>;

// Without them, what draws knows it from the start.
override kino_has_stars = true;

// How many rows of a table there are, and how many of them go up. Each sun has one, and they
// lie one below the other.
override kino_rows = 80.0;
override kino_above = 64.0;

const kino_QUARTER = 1.5707964;

struct kino_Point {
    @builtin(position) position: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn kino_corner(@builtin(vertex_index) n: u32) -> kino_Point {
    // One triangle over all of it, without end behind everything else.
    let at = vec2f(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0;
    return kino_Point(vec4f(at, 0.0, 1.0), at);
}

fn kino_load(x: i32, y: i32) -> vec3f {
    return textureLoad(kino_light, vec2i(x, y), 0).rgb;
}

// What the table of a sun says about a direction. Between its places it goes evenly.
fn kino_sky(way: vec3f, n: u32) -> vec3f {
    let size = vec2f(f32(textureDimensions(kino_light).x), kino_rows);
    let sun = kino_input.suns[n].toward;
    let kino_dip = kino_input.point.w;
    let flat = length(way.xz);
    // How far around from the sun. Straight above there is no such thing, and all is the same.
    let across = vec2f(dot(way.xz, sun.xz), way.x * sun.z - way.z * sun.x);
    let turn = select(abs(atan2(across.y, across.x)), 0.0, dot(across, across) == 0.0);
    let high = atan2(way.y, flat);
    let x = sqrt(saturate(turn / (2.0 * kino_QUARTER))) * (size.x - 1.0);
    let up = sqrt(saturate(high / kino_QUARTER)) * (kino_above - 1.0);
    let below = saturate((-high - kino_dip) / (kino_QUARTER - kino_dip));
    let down = kino_above + sqrt(below) * (size.y - kino_above - 1.0);
    let y = select(up, down, high < 0.0);
    // Nothing is mixed across the horizon.
    let last = select(kino_above, size.y, high < 0.0) - 2.0;
    let corner = min(floor(vec2f(x, y)), vec2f(size.x - 2.0, last));
    let part = vec2f(x, y) - corner;
    let at = vec2i(corner) + vec2i(0, i32(n) * i32(kino_rows));
    return mix(
        mix(kino_load(at.x, at.y), kino_load(at.x + 1, at.y), part.x),
        mix(kino_load(at.x, at.y + 1), kino_load(at.x + 1, at.y + 1), part.x),
        part.y,
    );
}

// Three numbers from 0 to 1 that look like chance (Jarzynski and Olano, 2020).
fn kino_chance(cell: vec3u) -> vec3f {
    var v = cell * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v = v ^ (v >> vec3u(16u));
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3f(v >> vec3u(8u)) / 16777216.0;
}

// Six squares around everything, each with as many cells, and in some of them there is a star. It
// is far enough from the edge of its cell to be seen without looking at the others.
fn kino_star(way: vec3f) -> f32 {
    const CELLS = 64.0;
    let size = abs(way);
    var face = 0u;
    var on = way.yz / size.x;
    var ahead = way.x;
    if size.y >= size.x && size.y >= size.z {
        face = 1u;
        on = way.zx / size.y;
        ahead = way.y;
    } else if size.z >= size.x {
        face = 2u;
        on = way.xy / size.z;
        ahead = way.z;
    }
    let cell = floor((on * 0.5 + 0.5) * CELLS);
    let id = vec3u(vec2u(cell), face * 2u + u32(ahead > 0.0));
    let is = kino_chance(id);
    let more = kino_chance(id + vec3u(977u));
    if more.x > 0.25 {
        return 0.0;
    }
    let star = (cell + 0.2 + 0.6 * is.xy) / CELLS * 2.0 - 1.0;
    // How far beside it that is, as an angle.
    let side = (on - star) / (1.0 + dot(star, star));
    let far = length(vec2f(side.x, side.y) * vec2f(sqrt(1.0 + star.y * star.y), sqrt(1.0 + star.x * star.x)));
    // There are three times as many of those that are one magnitude fainter. In lux, and three
    // times as much as really comes from them: so they look in films, where nobody waits until
    // the eyes are used to the dark.
    let bright = 7.5e-6 * pow(10.0, -0.4 * max(6.0 + 2.0 * log2(max(is.z, 1e-5)) / log2(10.0), -1.0));
    let wide = min(1.4 * kino_input.point.x, 0.25 / CELLS);
    return bright * max(1.0 - far / wide, 0.0) * 3.0 / (kino_QUARTER * 2.0 * wide * wide);
}

@fragment
fn kino_seen(point: kino_Point) -> @location(0) vec4f {
    let aside = point.at / vec2f(kino_input.right.w, kino_input.up.w);
    let way = normalize(
        kino_input.right.xyz * aside.x + kino_input.up.xyz * aside.y - kino_input.back.xyz,
    );
    let wide = kino_input.point.x;
    let suns = u32(kino_input.point.z);
    var light = kino_sky(way, 0u);
    for (var n = 1u; n < suns; n++) {
        light += kino_sky(way, n);
    }
    let open = saturate(way.y / wide + 0.5);
    let edge = 0.5 * wide;
    for (var n = 0u; n < suns; n++) {
        let sun = kino_input.suns[n];
        let far = distance(way, sun.toward.xyz);
        light += sun.disc.rgb * open * (1.0 - smoothstep(sun.toward.w - edge, sun.toward.w + edge, far));
    }
    if kino_has_stars {
        let among = way.x * kino_input.stars_x.xyz + way.y * kino_input.stars_y.xyz
            + way.z * kino_input.stars_z.xyz;
        light += kino_star(among) * open * kino_input.point.y * kino_input.stars_x.w;
    }
    return vec4f(min(light * kino_input.back.w, vec3f(65504.0)), 1.0);
}
