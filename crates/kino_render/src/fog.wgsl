// A fog over everything that is drawn. How much of it lies before a point follows from how far
// away that is, and what is behind everything is as far away as it can be.

struct kino_Input {
    // The axes of the camera in the world. Then what one metre, one metre ahead, takes up of half
    // the picture, across and up, and the nearest distance that is seen.
    right: vec4f,
    up: vec4f,
    back: vec4f,
    // Which part of the light gets lost on each metre, how high above the camera that begins to
    // be less, 1 over how much higher it is only 1/e of that, and where the fog begins.
    thick: vec4f,
    // The light from all around, where 1 is white, and the most that is hidden of anything.
    around: vec4f,
    // The cosine and the sine of how far to the right the light from all around is turned, and
    // whether that is another one in each direction.
    turn: vec4f,
    // How much of the light of the suns goes straight on, how many there are, and how straight.
    glow: vec4f,
    // For each the way to it, and what a white surface sends of its light.
    suns: array<array<vec4f, 2>, kino_MOST>,
}

const kino_MOST = 64;

@group(0) @binding(0) var<uniform> kino_input: kino_Input;
@group(0) @binding(1) var kino_depth: texture_depth_2d;
@group(0) @binding(2) var kino_mirrors: texture_cube<f32>;
@group(0) @binding(3) var kino_evenly: sampler;

// Which sample of the point is drawn, when it has several.
var<private> kino_which: i32 = 0;

struct kino_Point {
    @builtin(position) position: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn kino_corner(@builtin(vertex_index) n: u32) -> kino_Point {
    let at = vec2f(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0;
    return kino_Point(vec4f(at, 0.0, 1.0), at);
}

// The same without an end. Whoever looks down or straight ahead sees nothing but fog then.
fn kino_in_all(high: f32, up: f32) -> f32 {
    let below = max(-high, 0.0);
    let least = kino_input.thick.z;
    let above = exp(-max(high, 0.0) * least) / max(up * least, 1e-12);
    let all = kino_input.thick.x * (below / max(up, 1e-12) + above);
    return select(1e9, all, up > 0.0);
}

// The light that comes from the fog this way.
fn kino_from_fog(way: vec3f) -> vec3f {
    let to = kino_dim_sky(way);
    let turn = kino_input.turn.xy;
    let there = vec3f(dot(to.xz, turn), to.y, dot(to.zx, vec2f(turn.x, -turn.y)));
    let level = f32(textureNumLevels(kino_mirrors) - 1u);
    let light = textureSampleLevel(kino_mirrors, kino_evenly, there, level).rgb;
    var all = kino_input.around.rgb * mix(vec3f(1.0), light, kino_input.turn.z);
    for (var n = 0u; n < u32(kino_input.glow.y); n++) {
        let sun = kino_input.suns[n];
        let ahead = kino_ahead(kino_input.glow.z, dot(way, sun[0].xyz));
        all += sun[1].rgb * 0.25 * mix(1.0, ahead, kino_input.glow.x);
    }
    return all;
}

// How much of a point is hidden, and `way` how it is seen in the world.
fn kino_hidden(point: kino_Point, way: vec3f, long: f32) -> f32 {
    let deep = textureLoad(kino_depth, vec2u(point.position.xy), kino_which);
    let start = kino_input.thick.w;
    let high = way.y * start - kino_input.thick.y;
    let far = kino_input.back.w / max(deep, 1e-30) * long - start;
    let before = select(
        kino_before(kino_input.thick, high, way.y, max(far, 0.0)), kino_in_all(high, way.y), deep == 0.0,
    );
    return min(1.0 - exp(-before), kino_input.around.w);
}

fn kino_along(point: kino_Point) -> vec3f {
    let aside = point.at / vec2f(kino_input.right.w, kino_input.up.w);
    return kino_input.right.xyz * aside.x + kino_input.up.xyz * aside.y - kino_input.back.xyz;
}

fn kino_drawn(point: kino_Point) -> vec4f {
    let along = kino_along(point);
    let long = length(along);
    let way = along / long;
    let hidden = kino_hidden(point, way, long);
    return vec4f(min(kino_from_fog(way), vec3f(65504.0)) * hidden, hidden);
}

@fragment
fn kino_seen(point: kino_Point) -> @location(0) vec4f {
    return kino_drawn(point);
}

@fragment
fn kino_seen_often(
    point: kino_Point, @builtin(sample_index) which: u32,
) -> @location(0) vec4f {
    kino_which = i32(which);
    return kino_drawn(point);
}

// How many samples there are.
override kino_samples = 1;

// How much is left of what is behind everything, where nothing else is.
@fragment
fn kino_left(point: kino_Point) -> @location(0) vec4f {
    let along = kino_along(point);
    let long = length(along);
    var left = 0.0;
    for (var n = 0; n < kino_samples; n++) {
        kino_which = n;
        let is_there = textureLoad(kino_depth, vec2u(point.position.xy), n) != 0.0;
        left += select(1.0 - kino_hidden(point, along / long, long), 0.0, is_there);
    }
    return vec4f(left / f32(kino_samples));
}
