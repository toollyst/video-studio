// What is seen of a photo of all that is around. Its middle is ahead, its left and right edges
// are behind, and its upper one is straight above.

struct kino_Input {
    // The axes of the camera as the photo lies. Then what one metre, one metre ahead, takes up of
    // half the picture, across and up, and by how much to multiply light.
    right: vec4f,
    up: vec4f,
    back: vec4f,
}

@group(0) @binding(0) var<uniform> kino_input: kino_Input;
@group(0) @binding(1) var kino_photo: texture_2d<f32>;
@group(0) @binding(2) var kino_around: sampler;

// How many times each point is looked up along both sides of it.
override kino_often = 1;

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

fn kino_way(at: vec2f) -> vec3f {
    let aside = at / vec2f(kino_input.right.w, kino_input.up.w);
    return kino_input.right.xyz * aside.x + kino_input.up.xyz * aside.y - kino_input.back.xyz;
}

// What the photo has there. `x` and `y` are how far it is to the next point of the picture.
fn kino_look(way: vec3f, x: vec3f, y: vec3f) -> vec3f {
    // Exactly above and below there is no direction.
    let is_up = way.x == 0.0 && way.z == 0.0;
    let turn = select(atan2(way.x, -way.z), 0.0, is_up);
    let high = atan2(way.y, length(way.xz));
    let at = vec2f(turn / 6.2831853 + 0.5, 0.5 - high / 3.1415927);
    // How fine it has to be follows from the angle between two points and from how high a row of
    // the photo is. Across it is never coarser than that: a card that looks for itself takes the
    // edge, and what is straight above, for something far away.
    let far = max(length(cross(way, x)), length(cross(way, y))) / dot(way, way);
    let level = log2(max(far * f32(textureDimensions(kino_photo).y) / 3.1415927, 1e-9));
    return textureSampleLevel(kino_photo, kino_around, at, level).rgb;
}

@fragment
fn kino_seen(point: kino_Point) -> @location(0) vec4f {
    let part = 1.0 / f32(kino_often);
    let across = dpdx(point.at);
    let down = dpdy(point.at);
    let middle = kino_way(point.at);
    let x = kino_way(point.at + across) - middle;
    let y = kino_way(point.at + down) - middle;
    var light = vec3f(0.0);
    for (var i = 0; i < kino_often * kino_often; i++) {
        let on = (vec2f(vec2i(i % kino_often, i / kino_often)) + 0.5) * part - 0.5;
        light += kino_look(middle + x * on.x + y * on.y, x * part, y * part);
    }
    light *= part * part;
    return vec4f(min(light * kino_input.back.w, vec3f(65504.0)), 1.0);
}
