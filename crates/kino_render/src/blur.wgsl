// Blurs what is before and what is behind the place where a lens is sharp. Each point of a scene
// becomes a circle. Those of what is behind and of what is in front are gathered apart, in a
// picture of half the size: what is sharp lies over the first and under the second.

struct kino_Input {
    // How wide the circle of what is endlessly far away is, and what the depth adds to that, as
    // halves of a circle in points of the picture. Then the largest, and how many places are
    // looked at.
    circle: vec4f,
    // How large the picture is, and how large what is there of half of it.
    size: vec4f,
    // By how much the places are turned.
    turned: vec4f,
}

@group(0) @binding(0) var<uniform> kino_input: kino_Input;
@group(0) @binding(1) var kino_depth: texture_depth_2d;
@group(0) @binding(2) var kino_light: texture_2d<f32>;
// How wide the circle of each point is, below 0 for what is in front.
@group(0) @binding(3) var kino_circles: texture_2d<f32>;
// The light of what is behind and of what is in front, as much as there is of it. How much that
// is, and how wide its circles are times that. And the widest of those in front.
@group(0) @binding(4) var kino_far: texture_2d<f32>;
@group(0) @binding(5) var kino_near: texture_2d<f32>;
@group(0) @binding(6) var kino_much: texture_2d<f32>;
@group(0) @binding(7) var kino_most: texture_2d<f32>;
// How far from each part of the picture something in front can be that comes over it.
@group(0) @binding(8) var kino_reach: texture_2d<f32>;
@group(0) @binding(9) var kino_evenly: sampler;

override kino_samples: i32 = 1;

@vertex
fn kino_corner(@builtin(vertex_index) n: u32) -> @builtin(position) vec4f {
    let at = vec2f(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0;
    return vec4f(at, 0.0, 1.0);
}

// Where two things meet in a point, it counts as the one in front.
@fragment
fn kino_circle(@builtin(position) at: vec4f) -> @location(0) vec4f {
    var is = 1e9;
    for (var n = 0; n < kino_samples; n++) {
        let deep = textureLoad(kino_depth, vec2u(at.xy), n);
        let one = kino_input.circle.x + kino_input.circle.y * deep;
        is = min(is, one);
    }
    let most = kino_input.circle.z;
    return vec4f(clamp(is, -most, most), 0.0, 0.0, 0.0);
}

struct kino_Apart {
    @location(0) far: vec4f,
    @location(1) near: vec4f,
    @location(2) much: vec4f,
    @location(3) most: f32,
}

// Four points of the picture become one. Beside the picture it goes on as at its edge.
@fragment
fn kino_apart(@builtin(position) at: vec4f) -> kino_Apart {
    var is = kino_Apart();
    let last = vec2i(kino_input.size.xy) - 1;
    for (var n = 0; n < 4; n++) {
        let there = min(vec2i(at.xy) * 2 + vec2i(n & 1, n >> 1), last);
        let light = textureLoad(kino_light, there, 0) * 0.25;
        // In points of the half picture from here on.
        let circle = textureLoad(kino_circles, there, 0).r * 0.5;
        let near = saturate(-2.0 * circle);
        // What is sharp counts so little that nothing of it is seen beside it, however bright it
        // is. Only where there is nothing else it is what lies under something in front.
        let bright = max(light.r, max(light.g, light.b)) * 4.0;
        let least = (1.0 - near) * 0.002 / (1.0 + bright);
        let far = max(smoothstep(0.25, 0.75, circle), least);
        is.far += light * far;
        is.near += light * near;
        is.much += 0.25 * vec4f(far, far * circle, near, near * -circle);
        is.most = max(is.most, near * -circle);
    }
    return is;
}

// The same with half as many points again.
@fragment
fn kino_half(@builtin(position) at: vec4f) -> kino_Apart {
    var is = kino_Apart();
    for (var n = 0; n < 4; n++) {
        let there = vec2i(at.xy) * 2 + vec2i(n & 1, n >> 1);
        is.far += textureLoad(kino_far, there, 0) * 0.25;
        is.near += textureLoad(kino_near, there, 0) * 0.25;
        is.much += textureLoad(kino_much, there, 0) * 0.25;
        is.most = max(is.most, textureLoad(kino_most, there, 0).r);
    }
    return is;
}

// What has a circle that is no wider than the side of one of the points of a level can only be
// in one of the nine around this place.
@fragment
fn kino_reaches(@builtin(position) at: vec4f) -> @location(0) vec4f {
    var is = 0.0;
    let here = vec2i(at.xy) << vec2u(3u);
    for (var level = 0; level < i32(textureNumLevels(kino_most)); level++) {
        let size = vec2i(textureDimensions(kino_most, level));
        var most = 0.0;
        // A part of the picture is eight points wide, and as many of a finer level.
        let wide = max(8 >> u32(level), 1);
        let first = here >> vec2u(u32(level));
        for (var y = -1; y <= wide; y++) {
            for (var x = -1; x <= wide; x++) {
                let there = clamp(first + vec2i(x, y), vec2i(0), size - 1);
                most = max(most, textureLoad(kino_most, there, level).r);
            }
        }
        is = max(is, min(most, f32(1 << u32(level))));
    }
    // What is wider than a point of the last level is taken as it is.
    return vec4f(max(is, kino_widest(here)), 0.0, 0.0, 0.0);
}

fn kino_widest(here: vec2i) -> f32 {
    let level = i32(textureNumLevels(kino_most)) - 1;
    let size = vec2i(textureDimensions(kino_most, level));
    let around = i32(ceil(kino_input.circle.z * 0.5 / f32(1 << u32(level))));
    var most = 0.0;
    for (var y = -around; y <= around; y++) {
        for (var x = -around; x <= around; x++) {
            let there = clamp((here >> vec2u(u32(level))) + vec2i(x, y), vec2i(0), size - 1);
            most = max(most, textureLoad(kino_most, there, level).r);
        }
    }
    return most;
}

struct kino_Gathered {
    @location(0) far: vec4f,
    @location(1) near: vec4f,
    // Whether there is something behind, how much of the point is covered from the front, and how
    // wide the circles of that are.
    @location(2) much: vec4f,
}

// How much of a circle that is so wide is seen so far from its middle.
fn kino_in(wide: f32, far: f32) -> f32 {
    return saturate(wide - far + 0.5);
}

@fragment
fn kino_gather(@builtin(position) at: vec4f) -> kino_Gathered {
    var is = kino_Gathered();
    let size = vec2f(textureDimensions(kino_far));
    let count = kino_input.circle.w;
    let last = f32(textureNumLevels(kino_far) - 1u);
    let own = textureLoad(kino_much, vec2u(at.xy), 0);
    let reach = textureLoad(kino_reach, vec2u(at.xy) >> vec2u(3u), 0).r;
    // Where something in front covers all of it, what lies behind is what is beside that.
    let hidden = own.z;
    var wide = max(select(0.0, own.y / own.x, own.x > 0.0), reach * hidden);
    let alone = wide < 0.25;
    // The rim of a circle is half a point wide on both sides.
    wide += 0.5;

    // Each place stands for as much around it as there is for one of them.
    let each = max(wide / sqrt(count), 0.5);
    let level = clamp(log2(each * 1.77), 0.0, last);
    var much = 0.0;
    for (var n = 0.0; n < count; n += 1.0) {
        let far = sqrt((n + 0.5) / count) * wide;
        let turn = n * 2.399963 + kino_input.turned.x;
        let there = clamp(at.xy + far * vec2f(cos(turn), sin(turn)), vec2f(0.5), kino_input.size.zw - 0.5);
        let one = textureSampleLevel(kino_much, kino_evenly, there / size, level);
        if one.x > 0.0 {
            let circle = max(one.y / one.x, each);
            let seen = kino_in(circle, far) / (circle * circle);
            let part = mix(seen, 1.0 / (each * each + far * far), hidden);
            much += one.x * part;
            is.far += textureSampleLevel(kino_far, kino_evenly, there / size, level) * part;
        }
        if alone {
            break;
        }
    }
    if much > 0.0 {
        is.far /= much;
        is.much.x = 1.0;
    }

    if reach > 0.25 {
        let wide = reach + 0.5;
        let each = max(wide / sqrt(count), 0.5);
        let level = clamp(log2(each * 1.77), 0.0, last);
        for (var n = 0.0; n < count; n += 1.0) {
            let far = sqrt((n + 0.5) / count) * wide;
            let turn = n * 2.399963 + kino_input.turned.x;
            let there = clamp(at.xy + far * vec2f(cos(turn), sin(turn)), vec2f(0.5), kino_input.size.zw - 0.5);
            let one = textureSampleLevel(kino_much, kino_evenly, there / size, level);
            if one.z > 0.0 {
                let circle = max(one.w / one.z, each);
                // The light of a point is spread over all of its circle.
                let part = kino_in(circle, far) * wide * wide / (count * circle * circle);
                is.near += textureSampleLevel(kino_near, kino_evenly, there / size, level) * part;
                is.much.y += one.z * part;
                is.much.z += one.w * part;
            }
        }
    }
    return is;
}

struct kino_Slight {
    // The light of what is behind.
    far: vec4f,
    // That of what is in front, as much as there is of it, and how much that is.
    near: vec4f,
    much: f32,
}

// Circles that are only a few points wide are gathered from the picture itself.
fn kino_slight(here: vec2i, own: f32) -> kino_Slight {
    var is = kino_Slight();
    let last = vec2i(kino_input.size.xy) - 1;
    var much = 0.0;
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let far = length(vec2f(vec2i(x, y)));
            let there = clamp(here + vec2i(x, y), vec2i(0), last);
            let circle = textureLoad(kino_circles, there, 0).r;
            let light = textureLoad(kino_light, there, 0);
            let near = saturate(-circle);
            let wide = max(abs(circle), 0.5);
            let part = near * kino_in(wide, far) / (3.14159265 * wide * wide);
            is.near += light * part;
            is.much += part;
            // What is further away is only seen as far as this point is not sharp itself.
            let seen = (1.0 - near) * kino_in(max(select(abs(circle), abs(own), circle > own), 0.5), far);
            is.far += light * seen;
            much += seen;
        }
    }
    if much > 0.0 {
        is.far /= much;
    } else {
        is.far = textureLoad(kino_light, here, 0);
    }
    return is;
}

@fragment
fn kino_together(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let here = vec2i(at.xy);
    let circle = textureLoad(kino_circles, here, 0).r;
    let reach = textureLoad(kino_reach, vec2u(here) >> vec2u(4u), 0).r;
    let size = vec2f(textureDimensions(kino_far));
    let there = clamp(at.xy * 0.5, vec2f(0.5), kino_input.size.zw - 0.5) / size;
    let much = textureSampleLevel(kino_much, kino_evenly, there, 0.0);

    var is = kino_Slight();
    if abs(circle) > 0.5 || reach > 0.25 {
        is = kino_slight(here, circle);
    } else {
        is.far = textureLoad(kino_light, here, 0);
    }
    let whole = smoothstep(2.0, 3.0, abs(circle));
    if much.x > 0.0 && whole > 0.0 {
        let far = textureSampleLevel(kino_far, kino_evenly, there, 0.0) / much.x;
        is.far = mix(is.far, far, whole * much.x);
    }
    if much.y > 0.0 {
        let part = smoothstep(2.0, 3.0, 2.0 * much.z / much.y);
        is.near = mix(is.near, textureSampleLevel(kino_near, kino_evenly, there, 0.0), part);
        is.much = mix(is.much, much.y, part);
    }
    if is.much > 0.0 {
        return mix(is.far, is.near / is.much, saturate(is.much));
    }
    return is.far;
}
