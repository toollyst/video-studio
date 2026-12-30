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
    // The way to the sun, and how much of its light goes straight on.
    sun: vec4f,
    // What a white surface sends of the light of the sun.
    bright: vec4f,
    // The cosine and the sine of how far to the right the light from all around is turned, and
    // whether that is another one in each direction.
    turn: vec4f,
}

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

// (1 - exp(-x)) / x, also where hardly anything of that is left. `x` is never below 0.
fn kino_mean(x: f32) -> f32 {
    return select((1.0 - exp(-x)) / x, 1.0 - x * (0.5 - x * (1.0 / 6.0 - x / 24.0)), x < 0.1);
}

// How much lies on the first `far` metres of a way that goes up by `up` on each, from a place
// that is so much higher than where it begins to be less (Quilez, "Better fog", 2010). It is the
// same from both ends, and from the lower one nothing gets large.
fn kino_before(high: f32, up: f32, far: f32) -> f32 {
    let rise = abs(up) * far;
    let low = min(high, high + up * far);
    // All that is below that is as thick as it gets.
    let below = min(max(-low, 0.0), rise);
    let part = select(below / rise, select(0.0, 1.0, low < 0.0), rise == 0.0);
    let least = kino_input.thick.z;
    let above = exp(-max(low, 0.0) * least) * kino_mean((rise - below) * least);
    return kino_input.thick.x * far * (part + (1.0 - part) * above);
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
    // The sky there, as something very rough mirrors it. Below the horizon it is the same.
    let to = normalize(vec3f(way.x, max(way.y, 0.0) + 0.35, way.z));
    let turn = kino_input.turn.xy;
    let there = vec3f(dot(to.xz, turn), to.y, dot(to.zx, vec2f(turn.x, -turn.y)));
    let level = f32(textureNumLevels(kino_mirrors) - 1u);
    let light = textureSampleLevel(kino_mirrors, kino_evenly, there, level).rgb;
    let sky = kino_input.around.rgb * mix(vec3f(1.0), light, kino_input.turn.z);
    // How much of the light of a sun goes which way (Henyey and Greenstein, 1941).
    const G = 0.7;
    let on = 1.0 + G * G - 2.0 * G * dot(way, kino_input.sun.xyz);
    let ahead = (1.0 - G * G) / (on * sqrt(on));
    return sky + kino_input.bright.rgb * 0.25 * mix(1.0, ahead, kino_input.sun.w);
}

// How much of a point is hidden, and `way` how it is seen in the world.
fn kino_hidden(point: kino_Point, way: vec3f, long: f32) -> f32 {
    let deep = textureLoad(kino_depth, vec2u(point.position.xy), kino_which);
    let start = kino_input.thick.w;
    let high = way.y * start - kino_input.thick.y;
    let far = kino_input.back.w / max(deep, 1e-30) * long - start;
    let before = select(
        kino_before(high, way.y, max(far, 0.0)), kino_in_all(high, way.y), deep == 0.0,
    );
    return min(1.0 - exp(-before), kino_input.around.w);
}

fn kino_drawn(point: kino_Point) -> vec4f {
    let aside = point.at / vec2f(kino_input.right.w, kino_input.up.w);
    let along = kino_input.right.xyz * aside.x + kino_input.up.xyz * aside.y - kino_input.back.xyz;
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
