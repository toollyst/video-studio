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
// The light of what is behind and of what is in front, as much as there is of it. How much there
// is, and how wide its circles are times that. And the widest of those in front, with the light of
// both times how wide the circle is that it comes from.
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

// How much of a circle is gathered in the picture of half the size, by how wide it is in points of
// the whole one. The rest is gathered from the picture itself.
fn kino_is_wide(circle: f32) -> f32 {
    return smoothstep(3.0, 4.0, circle);
}

// How much light that is, for the circle that it comes from. What is black still hides what a
// colour of the screen is behind everything.
fn kino_all_of(light: vec4f) -> f32 {
    return (light.r + light.g + light.b) / 3.0 + light.a * 0.0001;
}

struct kino_Apart {
    @location(0) far: vec4f,
    @location(1) near: vec4f,
    @location(2) much: vec4f,
    @location(3) most: vec4f,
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
        let whole = textureLoad(kino_circles, there, 0).r;
        let circle = whole * 0.5;
        let near = kino_is_wide(-whole);
        // What is sharp counts so little that nothing of it is seen beside it, however bright it
        // is. Only where there is nothing else it is what lies under something in front.
        let bright = max(light.r, max(light.g, light.b)) * 4.0;
        let least = (1.0 - near) * 0.002 / (1.0 + bright);
        let far = max(kino_is_wide(whole), least);
        // Where something bright and something dark lie beside each other, their light has the circle
        // of the bright one, and what is covered the circle of both.
        let of_light = kino_all_of(light) * abs(circle) / kino_input.circle.z;
        is.far += light * far;
        is.near += light * near;
        is.much += 0.25 * vec4f(far, far * abs(circle), near, near * -circle);
        is.most.r = max(is.most.r, -circle);
        is.most += vec4f(0.0, far, near, 0.0) * of_light;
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
        let most = textureLoad(kino_most, there, 0);
        is.most.r = max(is.most.r, most.r);
        is.most += vec4f(0.0, most.gb * 0.25, 0.0);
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

// Eight rings of a lens that let as much light through as each other, from its middle to its rim:
// which part of each lies between these two, where 1 is the rim.
fn kino_rings(from_there: f32, to_there: f32) -> array<vec4f, 2> {
    let from_ring = min(from_there, 1.0) * min(from_there, 1.0) * 8.0;
    let to_ring = min(to_there, 1.0) * min(to_there, 1.0) * 8.0;
    let rings = array(vec4f(0.0, 1.0, 2.0, 3.0), vec4f(4.0, 5.0, 6.0, 7.0));
    return array(
        saturate(to_ring - rings[0]) - saturate(from_ring - rings[0]),
        saturate(to_ring - rings[1]) - saturate(from_ring - rings[1]),
    );
}

struct kino_Seen {
    light: vec4f,
    // How much of the lens sees it, and how wide its circles are times that.
    much: vec2f,
    // The light of what lies behind that which is here, and whether that is known.
    behind: vec4f,
    knows: bool,
}

// What is seen through a lens in a point, on one side of the place where it is sharp. What is
// seen through some part of the lens lies in that direction from the point, as much further out as
// it is further away from that place. So whoever goes from the outside to the middle before that
// place, and from the middle to the outside behind it, meets what is in front first, and that
// covers what comes after it. `itself` is how wide the circle is of what is here.
fn kino_through(at: vec2f, reach: f32, itself: f32, is_far: bool) -> kino_Seen {
    var is = kino_Seen();
    let size = vec2f(textureDimensions(kino_far));
    let last = f32(textureNumLevels(kino_far) - 1u);
    let wide = reach + 0.5;
    let deep = max(round(sqrt(kino_input.circle.w * 0.5)), 2.0);
    let ways = max(floor(kino_input.circle.w / deep), 3.0);
    // Before the sharp place the narrow rings are outside, where what is in front is met.
    let thinner = select(0.7, 1.0, is_far);
    // What goes past everything there, and what is lost behind something.
    var free = 0.0;
    var lost = 0.0;
    // What is seen behind that which is here, how wide its circles are times that, and how much
    // of it is in this picture. Then its light.
    var behind = vec3f();
    var its = vec4f();
    var purely = 0.0;
    for (var way = 0.0; way < ways; way += 1.0) {
        var open = array(vec4f(1.0), vec4f(1.0));
        var hides = array(vec4f(), vec4f());
        for (var step = 0.0; step < deep; step += 1.0) {
            let n = select(deep - 1.0 - step, step, is_far);
            let inner = wide * pow(n / deep, thinner);
            let outer = wide * pow((n + 1.0) / deep, thinner);
            let far = (inner + outer) * 0.5;
            let turn = (way + fract(n * 0.618034 + kino_input.turned.x)) / ways * 6.2831853;
            let there = clamp(at + far * vec2f(cos(turn), sin(turn)), vec2f(0.5), kino_input.size.zw - 0.5);
            // It stands for all that is between the two and between two ways.
            let level = clamp(log2(sqrt(3.14159265 * (outer * outer - inner * inner) / ways)), 0.0, last);
            let all = textureSampleLevel(kino_much, kino_evenly, there / size, level);
            let one = select(all.zw, all.xy, is_far);
            if one.x > 0.0 {
                let circle = max(one.y / one.x, 0.5);
                let covers = kino_rings(inner / circle, outer / circle);
                var past = kino_rings(outer / circle, 1.0);
                if is_far {
                    past = kino_rings(0.0, inner / circle);
                }
                // What two of them cover of one ring lies beside each other, as they do.
                let first = min(open[0], covers[0] * one.x);
                let second = min(open[1], covers[1] * one.x);
                let was = open;
                open[0] -= first;
                open[1] -= second;
                hides[0] = max(hides[0], past[0] * one.x);
                hides[1] = max(hides[1], past[1] * one.x);
                let part = dot(first + second, vec4f(1.0)) / (8.0 * ways);
                var light = vec4f();
                if is_far {
                    light = textureSampleLevel(kino_far, kino_evenly, there / size, level) / one.x;
                } else {
                    light = textureSampleLevel(kino_near, kino_evenly, there / size, level) / one.x;
                }
                let widths = textureSampleLevel(kino_most, kino_evenly, there / size, level).gb / one.x;
                let width = select(widths.y, widths.x, is_far);
                var of_light = max(width * kino_input.circle.z / max(kino_all_of(light), 1e-9), 0.5);
                // It goes no further than what is there behind the sharp place, and no less far
                // before it, or an edge would be brighter than both sides of it.
                of_light = select(max(of_light, circle), min(of_light, circle), is_far);
                let lights = kino_rings(inner / of_light, outer / of_light);
                let lit = min(was[0], lights[0] * one.x) + min(was[1], lights[1] * one.x);
                let shines = dot(lit, vec4f(1.0)) / (8.0 * ways);
                // Where all is covered, whatever is there covers as much as there is of it. Where
                // it is not, only what shines there does, and that is as wide as its light.
                let hidden = mix(shines, part, saturate(light.a * 10.0 - 9.0));
                is.light += light * vec4f(vec3f(shines), hidden);
                let own = max(itself, 0.5);
                let ratio = select(circle / own, own / circle, is_far);
                let narrower = 1.0 - smoothstep(0.6, 0.9, ratio);
                // What lies beside that which is here and does not reach this point counts so little
                // that it is only asked where nothing else says what is behind.
                let beside = select(0.01 * one.x / (deep * ways), 0.0, is_far || itself == 0.0);
                if part > 0.0 || beside * narrower > 0.0 {
                    is.much += vec2f(1.0, circle) * part;
                    let is_behind = (part + beside) * narrower;
                    behind += vec3f(1.0, circle, one.x) * is_behind;
                    // Where both are in what is looked at, its light is that of both. So those count
                    // most that are least like what is here.
                    let pure = is_behind * (1.0 - ratio) * (1.0 - ratio);
                    its += light * pure;
                    purely += pure;
                }
            }
        }
        lost += (dot(open[0], hides[0]) + dot(open[1], hides[1])) / (8.0 * ways);
        free += (dot(open[0], 1.0 - hides[0]) + dot(open[1], 1.0 - hides[1])) / (8.0 * ways);
    }
    // Nobody knows what is there. It is taken to be like what is seen of what lies behind. Behind
    // the place where the lens is sharp there always is something.
    if is_far {
        lost += free;
        free = 0.0;
    }
    if behind.x > 0.0 {
        var part = lost / (behind.x + free);
        // Before it, circles of a few points are only partly in this picture, and the picture
        // itself has the rest of what is lost.
        if !is_far {
            part *= behind.z / behind.x;
        }
        is.behind = its / purely;
        is.knows = true;
        is.light += is.behind * behind.x * part;
        is.much += behind.xy * part;
    }
    return is;
}

@fragment
fn kino_gather(@builtin(position) at: vec4f) -> kino_Gathered {
    var is = kino_Gathered();
    let own = textureLoad(kino_much, vec2u(at.xy), 0);
    let reach = textureLoad(kino_reach, vec2u(at.xy) >> vec2u(3u), 0).r;
    let itself = select(0.0, own.y / own.x, own.x > 0.0);
    // Where something in front covers all of it, what lies behind is what is beside that.
    var there_is = false;
    if own.z > 0.0 {
        let beside = kino_beside(at.xy, max(itself, reach * own.z), own.z);
        there_is = beside.much > 0.0;
        is.far = beside.light / max(beside.much, 1e-9);
    } else if itself < 0.25 {
        there_is = own.x > 0.0;
        is.far = textureLoad(kino_far, vec2u(at.xy), 0) / max(own.x, 1e-9);
    } else {
        let seen = kino_through(at.xy, itself, itself, true);
        there_is = seen.much.x > 0.0;
        is.far = seen.light / max(seen.much.x, 1e-9);
    }
    // Nothing that is narrower than a point of this picture is gathered here.
    if reach > 1.0 {
        let seen = kino_through(at.xy, reach, select(0.0, own.w / own.z, own.z > 0.0), false);
        is.near = seen.light;
        is.much.y = seen.much.x;
        is.much.z = seen.much.y;
        // All that lies behind can be before the place where the lens is sharp as well.
        if !there_is {
            is.far = seen.behind;
            there_is = seen.knows;
        }
    }
    is.far *= select(0.0, 1.0, there_is);
    is.much.x = select(0.0, 1.0, there_is);
    return is;
}

struct kino_Beside {
    light: vec4f,
    much: f32,
}

// What is behind something in front that is `hidden` so much, from as far around as that reaches.
fn kino_beside(at: vec2f, reach: f32, hidden: f32) -> kino_Beside {
    let size = vec2f(textureDimensions(kino_far));
    let count = kino_input.circle.w;
    let last = f32(textureNumLevels(kino_far) - 1u);
    // The rim of a circle is half a point wide on both sides.
    let wide = reach + 0.5;
    // Each place stands for as much around it as there is for one of them.
    let each = max(wide / sqrt(count), 0.5);
    let level = clamp(log2(each * 1.77), 0.0, last);
    var is = kino_Beside();
    for (var n = 0.0; n < count; n += 1.0) {
        let far = sqrt((n + 0.5) / count) * wide;
        let turn = n * 2.399963 + kino_input.turned.x;
        let there = clamp(at + far * vec2f(cos(turn), sin(turn)), vec2f(0.5), kino_input.size.zw - 0.5);
        let one = textureSampleLevel(kino_much, kino_evenly, there / size, level);
        if one.x > 0.0 {
            let circle = max(one.y / one.x, each);
            let seen = kino_in(circle, far) / (circle * circle);
            let part = mix(seen, 1.0 / (each * each + far * far), hidden);
            is.much += one.x * part;
            is.light += textureSampleLevel(kino_far, kino_evenly, there / size, level) * part;
        }
    }
    return is;
}

// Circles that are only a few points wide are gathered from the picture itself: first what lies
// behind, and over that what is in front, the narrowest first.
// `far_there` is what the picture of half the size has of what lies behind, and how much that counts.
fn kino_slight(here: vec2i, own: f32, far_there: vec4f, counts: f32) -> vec4f {
    let last = vec2i(kino_input.size.xy) - 1;
    var far_light = vec4f();
    var much = 0.0;
    var before = vec4f();
    var covers = 0.0;
    // By how wide they are: up to a point, and more. What is wider still comes over all of it.
    var light = array(vec4f(), vec4f());
    var covered = vec3f();
    for (var y = -3; y <= 3; y++) {
        for (var x = -3; x <= 3; x++) {
            let far = length(vec2f(vec2i(x, y)));
            let there = clamp(here + vec2i(x, y), vec2i(0), last);
            let circle = textureLoad(kino_circles, there, 0).r;
            let its = textureLoad(kino_light, there, 0);
            let near = saturate(-circle);
            let wide = max(abs(circle), 0.5);
            let part = near * kino_in(wide, far) / (3.14159265 * wide * wide);
            let wider = kino_is_wide(-circle);
            let more = smoothstep(1.0, 2.0, -circle) * (1.0 - wider);
            let parts = part * vec3f(1.0 - wider - more, more, wider);
            light[0] += its * parts.x;
            light[1] += its * parts.y;
            covered += parts;
            // What is behind the sharp place and before this point covers it as well.
            let first = (1.0 - near) * saturate(own - circle) * (1.0 - kino_is_wide(circle));
            let its_part = first * kino_in(wide, far) / (3.14159265 * wide * wide);
            before += its * its_part;
            covers += its_part;
            // What is further away is only seen as far as this point is not sharp itself. Under
            // something in front it is whatever lies behind that.
            let under = max(1.0 - near, saturate(circle - own));
            let seen = under * (1.0 - first) * kino_in(max(select(abs(circle), abs(own), circle > own), 0.5), far);
            far_light += its * seen;
            much += seen;
        }
    }
    var is = textureLoad(kino_light, here, 0);
    if much > 0.0 {
        is = far_light / much;
    }
    is = mix(is, far_there, counts);
    if covers > 0.0 {
        is = mix(is, before / covers, saturate(covers));
    }
    // How much there is of each where nothing wider is before it.
    if covered.x > 0.0 {
        is = mix(is, light[0] / covered.x, saturate(covered.x / max(1.0 - covered.y - covered.z, 0.1)));
    }
    if covered.y > 0.0 {
        is = mix(is, light[1] / covered.y, saturate(covered.y / max(1.0 - covered.z, 0.1)));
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

    var light = textureLoad(kino_light, here, 0);
    if abs(circle) > 0.5 || reach > 0.25 {
        var far = vec4f();
        let whole = kino_is_wide(abs(circle));
        if much.x > 0.0 && whole > 0.0 {
            far = textureSampleLevel(kino_far, kino_evenly, there, 0.0) / much.x;
        }
        light = kino_slight(here, circle, far, whole * much.x);
    }
    if much.y > 0.0 {
        let near = textureSampleLevel(kino_near, kino_evenly, there, 0.0);
        light = mix(light, near / much.y, saturate(much.y));
    }
    return light;
}
