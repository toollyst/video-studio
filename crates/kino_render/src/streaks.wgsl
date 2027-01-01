// Spreads what moves over the way that it goes while the shutter is open. Each point of the
// picture gets a way: from where to where the thing in it goes, in points, seen from where it is
// now. Then each looks along the longest way near it for what comes over it, and along its own
// for what is there when that has gone.

struct kino_Input {
    // How large the picture is, how long the longest way is, and how many places are looked at.
    size: vec4f,
    // The lens as in scene_pass.wgsl, and how wide a part of the picture is.
    lens: vec4f,
    // By how much the picture is moved, and by how much the places are.
    moved: vec4f,
    // The lens when the shutter opens and when it closes.
    lenses: vec4f,
    // The axes of the camera, as it sees them at these moments, and where it was then.
    first: mat4x4f,
    last: mat4x4f,
    // Where in a larger picture this one begins, in points, and how much of a part of that lies
    // before it.
    begins: vec4f,
}

@group(0) @binding(0) var<uniform> kino_input: kino_Input;
@group(0) @binding(1) var kino_depth: texture_depth_2d;
// The ways of the things that move, and `kino_STAYS` where none is.
@group(0) @binding(2) var kino_moves: texture_2d<f32>;
@group(0) @binding(3) var kino_light: texture_2d<f32>;
// The way of every point: where it begins, and where it ends.
@group(0) @binding(4) var kino_ways: texture_2d<f32>;
// How far away each point is, as the logarithm of that.
@group(0) @binding(5) var kino_far: texture_2d<f32>;
// The longest way in each part of the picture, and the longest that comes to each.
@group(0) @binding(6) var kino_longest: texture_2d<f32>;

override kino_samples: i32 = 1;

const kino_STAYS: f32 = 50000.0;

@vertex
fn kino_corner(@builtin(vertex_index) n: u32) -> @builtin(position) vec4f {
    let at = vec2f(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0;
    return vec4f(at, 0.0, 1.0);
}

// Where something is in the picture, in points, that a camera with this lens sees there. What is
// beside or behind it is taken as if it were just before it.
fn kino_seen(at: vec3f, lens: vec2f) -> vec2f {
    let deep = max(-at.z, 0.0001 * (abs(at.x) + abs(at.y)) + 1e-20);
    let there = lens * at.xy / deep;
    return vec2f(there.x, -there.y) * 0.5 * kino_input.size.xy;
}

// Where this place of the picture would be if the picture were not moved, from its middle.
fn kino_here(at: vec2f) -> vec2f {
    let moved = vec2f(kino_input.moved.x, -kino_input.moved.y);
    return at - 0.5 * kino_input.size.xy * (1.0 + moved);
}

// Not longer than anything may be. It goes on through where it is now.
fn kino_way(is: vec4f) -> vec4f {
    let long = max(length(is.zw - is.xy), max(length(is.xy), length(is.zw)));
    return is * min(1.0, kino_input.size.z / max(long, 1e-6));
}

struct kino_Moving {
    @builtin(position) at: vec4f,
    @location(0) first: vec3f,
    @location(1) last: vec3f,
}

// The place and the axes of a thing now, when the shutter opens and when it closes, each as the
// camera sees them then.
struct kino_Thing {
    @location(1) now: vec3f,
    @location(2) now_x: vec3f,
    @location(3) now_y: vec3f,
    @location(4) now_z: vec3f,
    @location(5) first: vec3f,
    @location(6) first_x: vec3f,
    @location(7) first_y: vec3f,
    @location(8) first_z: vec3f,
    @location(9) last: vec3f,
    @location(10) last_x: vec3f,
    @location(11) last_y: vec3f,
    @location(12) last_z: vec3f,
}

@vertex
fn kino_place(@location(0) p: vec3f, is: kino_Thing) -> kino_Moving {
    let now = is.now + is.now_x * p.x + is.now_y * p.y + is.now_z * p.z;
    var to: kino_Moving;
    to.at = vec4f(kino_input.lens.xy * now.xy - now.z * kino_input.moved.xy, kino_input.lens.z, -now.z);
    to.first = is.first + is.first_x * p.x + is.first_y * p.y + is.first_z * p.z;
    to.last = is.last + is.last_x * p.x + is.last_y * p.y + is.last_z * p.z;
    return to;
}

// Only what is seen: nothing lies before it in half of the point. The same surface is not calculated
// to the last digit alike, and the samples of a point are not in its middle. A side that is seen
// from very flat can come out before the front that it belongs to, in one of them.
@fragment
fn kino_move(is: kino_Moving) -> @location(0) vec4f {
    let far = is.at.z * 1.001 + fwidth(is.at.z);
    var before = 0;
    for (var n = 0; n < kino_samples; n++) {
        before += i32(far < textureLoad(kino_depth, vec2u(is.at.xy), n));
    }
    if 2 * before >= kino_samples {
        discard;
    }
    let here = kino_here(is.at.xy);
    let first = kino_seen(is.first, kino_input.lenses.xy) - here;
    let last = kino_seen(is.last, kino_input.lenses.zw) - here;
    return kino_way(vec4f(first, last));
}

struct kino_Point {
    @location(0) way: vec4f,
    @location(1) far: vec4f,
}

@fragment
fn kino_point(@builtin(position) at: vec4f) -> kino_Point {
    let here = vec2i(at.xy);
    var front = 0.0;
    var back = 1.0;
    for (var n = 0; n < kino_samples; n++) {
        let one = textureLoad(kino_depth, here, n);
        front = max(front, one);
        back = min(back, one);
    }
    var is: kino_Point;
    is.far = vec4f(-log2(max(front, 1e-15)), 0.0, 0.0, 0.0);
    is.way = textureLoad(kino_moves, here, 0);
    if is.way.x < kino_STAYS {
        return is;
    }
    // At the edge of something that moves it can be in the point and not in its middle. What lies
    // behind it can be close, so it has to be much more like the nearest than like the farthest.
    // When nobody around knows the nearest, that is a side of the farthest, seen from very flat.
    if back < front * 0.9999 {
        let last = vec2i(kino_input.size.xy) - 1;
        var nearest = 9;
        var stays = false;
        var behind = vec4f(kino_STAYS);
        for (var y = -1; y <= 1; y++) {
            for (var x = -1; x <= 1; x++) {
                let there = clamp(here + vec2i(x, y), vec2i(), last);
                let way = textureLoad(kino_moves, there, 0);
                let far = textureLoad(kino_depth, there, 0);
                let same = abs(far - front) < min(front * 0.02, 0.5 * abs(far - back));
                let goes = way.x < kino_STAYS;
                if goes && same && x * x + y * y < nearest {
                    nearest = x * x + y * y;
                    is.way = way;
                }
                stays = stays || (same && !goes && (x != 0 || y != 0));
                if goes && abs(far - back) < min(back * 0.02, 0.5 * abs(far - front)) {
                    behind = way;
                }
            }
        }
        if nearest == 9 && !stays {
            is.way = behind;
        }
        if is.way.x < kino_STAYS {
            return is;
        }
    }
    // What stays where it is only moves for the camera. Of what is endlessly far away only the
    // direction counts.
    let middle = kino_here(at.xy);
    let seen = vec2f(middle.x, -middle.y) * 2.0 / kino_input.size.xy / kino_input.lens.xy;
    let there = vec4f(seen, -1.0, front / kino_input.lens.z);
    let first = kino_seen((kino_input.first * there).xyz, kino_input.lenses.xy) - middle;
    let last = kino_seen((kino_input.last * there).xyz, kino_input.lenses.zw) - middle;
    is.way = kino_way(vec4f(first, last));
    return is;
}

@fragment
fn kino_part(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let wide = i32(kino_input.lens.w);
    let last = vec2i(kino_input.size.xy) - 1;
    let corner = vec2i(at.xy) * wide - vec2i(kino_input.begins.zw);
    var longest = vec4f();
    var most = 0.0;
    for (var y = 0; y < wide; y++) {
        for (var x = 0; x < wide; x++) {
            let way = textureLoad(kino_ways, clamp(corner + vec2i(x, y), vec2i(), last), 0);
            let long = distance(way.xy, way.zw);
            if long > most {
                most = long;
                longest = way;
            }
        }
    }
    return longest;
}

@fragment
fn kino_near(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let wide = kino_input.lens.w;
    let size = vec2i(textureDimensions(kino_longest));
    let around = i32(ceil(kino_input.size.z / wide)) + 1;
    var longest = vec4f();
    var most = 0.0;
    for (var y = -around; y <= around; y++) {
        for (var x = -around; x <= around; x++) {
            let there = vec2i(at.xy) + vec2i(x, y);
            if any(there < vec2i()) || any(there >= size) {
                continue;
            }
            let way = textureLoad(kino_longest, there, 0);
            let long = distance(way.xy, way.zw);
            if long <= most {
                continue;
            }
            // How far this part is from where the middle of that one goes.
            let here = -vec2f(vec2i(x, y)) * wide;
            let along = way.zw - way.xy;
            let nearest = way.xy + along * saturate(dot(here - way.xy, along) / (long * long));
            if distance(here, nearest) < wide * 1.42 {
                most = long;
                longest = way;
            }
        }
    }
    return longest;
}

// How surely something that is so far away is in front of what is as far as `other`.
fn kino_before(far: f32, other: f32) -> f32 {
    return smoothstep(0.02, 0.1, other - far);
}

// The longest way that comes to this place. Between the middles of four parts it turns from one
// to the other, as long as they go more or less the same way.
fn kino_along(here: vec2f) -> vec4f {
    let wide = kino_input.lens.w;
    let at = here + kino_input.begins.zw;
    let last = vec2i(textureDimensions(kino_longest)) - 1;
    let own = textureLoad(kino_longest, vec2i(at / wide), 0);
    let goes = own.zw - own.xy;
    let long = length(goes);
    if long < 0.5 {
        return own;
    }
    let there = at / wide - 0.5;
    let first = vec2i(floor(there));
    let part = there - floor(there);
    var is = vec4f();
    for (var n = 0; n < 4; n++) {
        let by = vec2i(n & 1, n >> 1);
        var way = textureLoad(kino_longest, clamp(first + by, vec2i(), last), 0);
        let its = way.zw - way.xy;
        way = select(own, way, dot(its, goes) > 0.5 * length(its) * long);
        let share = mix(1.0 - part, part, vec2f(by));
        is += way * share.x * share.y;
    }
    return is;
}

// At how many places to look along a way that is so long: four in a point, as far as there may be
// so many.
fn kino_count(long: f32) -> f32 {
    return min(kino_input.size.w, ceil(4.0 * long));
}

// Where in its part of the way each of them is. Those that lie close need not be anywhere else.
fn kino_turned(turned: f32, apart: f32) -> f32 {
    return mix(0.5, turned, saturate(2.0 * apart - 0.5));
}

@fragment
fn kino_streak(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let here = vec2i(at.xy);
    let color = textureLoad(kino_light, here, 0);
    let longest = kino_along(at.xy);
    let long = distance(longest.xy, longest.zw);
    if long < 0.5 {
        return color;
    }
    let own = textureLoad(kino_ways, here, 0);
    let far = textureLoad(kino_far, here, 0).r;
    let size = kino_input.size.xy;
    // Between two places the next point looks elsewhere, so that no steps are seen.
    let even = fract(52.9829189 * fract(dot(floor(at.xy) + kino_input.begins.xy, vec2f(0.06711056, 0.00583715))));
    let own_turn = fract(even + kino_input.moved.z);

    // What comes over this point, and for how much of the time.
    var before = vec4f();
    var much = 0.0;
    let count = kino_count(long);
    let apart = long / count;
    let turned = kino_turned(own_turn, apart);
    for (var n = 0.0; n < count; n += 1.0) {
        let there = floor(at.xy - mix(longest.xy, longest.zw, (n + turned) / count));
        let inside = all(there >= vec2f()) && all(there < size);
        let way = textureLoad(kino_ways, vec2i(there), 0);
        let goes = way.zw - way.xy;
        let its = length(goes);
        if inside && its >= 0.5 {
            let along = goes / its;
            let to = at.xy - there - 0.5;
            let on = dot(to, along);
            let covers = saturate(min(on - dot(way.xy, along), dot(way.zw, along) - on) + 0.5);
            // It hardly ever goes just this way.
            let beside = abs(to.x * along.y - to.y * along.x);
            let hits = saturate(2.0 - beside / (1.0 + 0.3 * length(to)));
            let deep = textureLoad(kino_far, vec2i(there), 0).r;
            // As far away as this point, it is something else when it goes another way.
            let other = distance(way.xy, own.xy) + distance(way.zw, own.zw);
            let differs = saturate(2.0 * other / its - 0.5);
            let same = 1.0 - smoothstep(0.02, 0.1, abs(far - deep));
            let seen = min(kino_before(deep, far) + same * differs, 1.0);
            let part = seen * covers * hits * apart / max(its, apart);
            before += textureLoad(kino_light, vec2i(there), 0) * part;
            much += part;
        }
    }

    // What is here while nothing comes over it.
    var is = color;
    let goes = distance(own.xy, own.zw);
    if goes >= 0.5 {
        let count = kino_count(goes);
        let turned = kino_turned(own_turn, goes / count);
        var much = 0.001;
        is *= much;
        // Of what lies behind it nobody knows how it is right here, so what is near counts more.
        var behind = vec4f();
        var weight = 0.0;
        var hidden = 0.0;
        for (var n = 0.0; n < count; n += 1.0) {
            let there = floor(at.xy - mix(own.xy, own.zw, (n + turned) / count));
            if all(there >= vec2f()) && all(there < size) {
                let deep = textureLoad(kino_far, vec2i(there), 0).r;
                let light = textureLoad(kino_light, vec2i(there), 0);
                let way = textureLoad(kino_ways, vec2i(there), 0);
                let beyond = kino_before(far, deep);
                let part = 1.0 - kino_before(deep, far) - beyond;
                is += light * part;
                much += part;
                let to = at.xy - there - 0.5;
                let goes = way.zw - way.xy;
                let near = beyond / (1.0 + dot(to, to) + dot(goes, goes));
                behind += light * near;
                weight += near;
                hidden += beyond;
            }
        }
        if hidden > 0.0 {
            is += behind / weight * hidden;
            much += hidden;
        }
        is /= much;
    }
    return before / max(much, 1.0) + is * (1.0 - min(much, 1.0));
}
