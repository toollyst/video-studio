// How open each point is to the light from all around: 1 where nothing stands near it, less in
// corners and where things touch. It is found from how far away everything in the picture is
// (Jimenez et al., "Practical real-time strategies for accurate indirect occlusion", 2016).

struct kino_Input {
    // What one metre, one metre ahead, takes up of half the picture, across and up, and the
    // nearest distance that is seen. Then how many ways each point looks along.
    lens: vec4f,
    // How far a point looks, in metres and at most in points of the picture, by how much the ways
    // of this picture are turned, and by how much its steps are moved.
    far: vec4f,
    // Which of four points is looked from.
    beside: vec2u,
    // Which part of what is taken is missing in the end.
    amount: f32,
    // How far beside what is straight ahead the middle of the picture lies, one metre ahead.
    shift: vec2f,
}

@group(0) @binding(0) var<uniform> kino_input: kino_Input;
@group(0) @binding(1) var kino_depth: texture_depth_2d;
@group(0) @binding(2) var kino_few: texture_2d<f32>;

const kino_PI = 3.14159265;
const kino_STEPS = 6.0;

@vertex
fn kino_corner(@builtin(vertex_index) n: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32((n << 1u) & 2u), f32(n & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}

// Beside the picture there is nothing.
fn kino_deep(at: vec2i) -> f32 {
    let size = vec2i(textureDimensions(kino_depth));
    let deep = textureLoad(kino_depth, clamp(at, vec2i(0), size - 1), 0);
    return select(0.0, deep, all(at >= vec2i(0)) && all(at < size));
}

// Where that is, as the camera sees it: to its right, up and back.
fn kino_place(at: vec2i, deep: f32) -> vec3f {
    let part = (vec2f(at) + 0.5) / vec2f(textureDimensions(kino_depth));
    let far = kino_input.lens.z / max(deep, 1e-30);
    let aside = vec2f(part.x * 2.0 - 1.0, 1.0 - part.y * 2.0) / kino_input.lens.xy;
    return vec3f(aside + kino_input.shift, -1.0) * far;
}

// By how much the depth changes from one point to the next along `way`. On a plane that is the
// same everywhere, so of the two sides that one counts which goes on as it begins.
fn kino_slope(at: vec2i, way: vec2i, deep: f32) -> f32 {
    let before = vec2f(kino_deep(at - way), kino_deep(at - 2 * way));
    let after = vec2f(kino_deep(at + way), kino_deep(at + 2 * way));
    let bent = abs(vec2f(2.0 * before.x - before.y, 2.0 * after.x - after.y) - deep);
    return select(after.x - deep, deep - before.x, bent.x < bent.y);
}

// How much of the light arrives between straight at the camera and `h`, on something that is
// turned by `n`.
fn kino_arc(h: f32, n: f32) -> f32 {
    return 0.25 * (cos(n) - cos(2.0 * h - n) + 2.0 * h * sin(n));
}

// How much of the light arrives from one side of the camera, which is where `h` goes to. From
// near to far, everything that stands higher than all before it takes away what comes between
// the two, and less and less the further away it is. So nothing appears at once.
fn kino_side(
    at: vec2i, here: vec3f, normal: vec3f, view: vec3f, step: vec2f, n: f32, side: f32, far: f32,
    moved: f32,
) -> f32 {
    let size = vec2i(textureDimensions(kino_depth));
    var most = cos(n + side * 0.5 * kino_PI);
    var light = kino_arc(n + side * 0.5 * kino_PI, n);
    var open = light;
    var last = 1.0;
    for (var i = 0.0; i < kino_STEPS; i += 1.0) {
        let part = (i + moved) / kino_STEPS;
        let there = at + vec2i(round(step * part * part + normalize(step) * 1.3));
        if any(there < vec2i(0)) || any(there >= size) {
            break;
        }
        let way = kino_place(there, kino_deep(there)) - here;
        let long = length(way);
        let up = dot(way, view) / long;
        let counts = saturate((1.0 - long / far) * 1.6);
        // The points of a picture do not lie exactly on the way, so of a slanted plane some would
        // stand higher than others.
        if up > most && dot(way, normal) > 0.02 * long {
            let less = kino_arc(side * acos(min(up, 1.0)), n);
            // What takes it lies between this step and the one before.
            open -= (light - less) * 0.5 * (counts + last);
            light = less;
            most = up;
        }
        last = counts;
    }
    return open;
}

// For every other point across and down: how open it is, and its depth.
@fragment
fn kino_look(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let spot = vec2u(position.xy);
    let at = vec2i(spot * 2u + kino_input.beside);
    let deep = kino_deep(at);
    if deep == 0.0 {
        return vec4f(1.0, 0.0, 0.0, 1.0);
    }
    let here = kino_place(at, deep);
    let size = vec2f(textureDimensions(kino_depth));
    let scale = 0.5 * size.y * kino_input.lens.y / -here.z;
    let points = min(kino_input.far.x * scale, kino_input.far.y);
    if points < 1.5 {
        return vec4f(1.0, deep, 0.0, 1.0);
    }
    let far = points / scale;
    let slope = vec2f(kino_slope(at, vec2i(1, 0), deep), kino_slope(at, vec2i(0, 1), deep));
    // A plane is as deep as `a x + b y + c` says, with x and y as parts of the picture. That is
    // near / distance, so its normal follows from the three.
    let across = slope * 0.5 * size * vec2f(1.0, -1.0);
    let part = (vec2f(at) + 0.5) / size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    let c = deep - dot(across, part);
    let tilt = across * kino_input.lens.xy;
    var normal = normalize(vec3f(-tilt, c - dot(tilt, kino_input.shift)));
    let view = normalize(-here);
    normal = select(-normal, normal, dot(normal, view) >= 0.0);

    // Sixteen points beside each other look along other ways, and start at other steps.
    let ways = kino_input.lens.w;
    let turn = f32((((spot.x + spot.y) & 3u) << 2u) + (spot.x & 3u)) / 16.0 + kino_input.far.z;
    let moved = fract(f32((spot.y - spot.x) & 3u) * 0.25 + 0.125 + kino_input.far.w);
    let right = normalize(vec3f(view.z, 0.0, -view.x));
    let up = cross(view, right);
    var open = 0.0;
    for (var i = 0.0; i < ways; i += 1.0) {
        let angle = (i + fract(turn)) * kino_PI / ways;
        // All ways lie evenly around how the point is seen, and not in the picture.
        let along = cos(angle) * right + sin(angle) * up;
        let axis = cross(along, view);
        let lies = normal - axis * dot(normal, axis);
        let long = max(length(lies), 1e-6);
        let n = sign(dot(along, lies)) * acos(clamp(dot(lies, view) / long, 0.0, 1.0));
        let way = here.xy * along.z - here.z * along.xy;
        let step = normalize(way) * vec2f(1.0, -1.0) * points;
        open += long * (
            kino_side(at, here, normal, view, step, n, 1.0, far, moved)
                + kino_side(at, here, normal, view, -step, n, -1.0, far, moved)
        );
    }
    return vec4f(open / ways, deep, 0.0, 1.0);
}

// For every point the mean of the sixteen around it that lie on the same surface.
@fragment
fn kino_spread(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let at = vec2i(position.xy);
    let deep = kino_deep(at);
    let slope = vec2f(kino_slope(at, vec2i(1, 0), deep), kino_slope(at, vec2i(0, 1), deep));
    let last = vec2i(textureDimensions(kino_few)) - 1;
    let corner = vec2i(kino_input.beside);
    // Two of them on each side.
    let first = ((at - corner) >> vec2u(1u)) - 1;
    var sum = 0.0;
    var count = 0.0;
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let there = clamp(first + vec2i(x, y), vec2i(0), last);
            let is = textureLoad(kino_few, there, 0).xy;
            let away = vec2f(there * 2 + corner - at);
            let off = abs(is.y - deep - dot(slope, away)) / max(deep, 1e-30);
            let counts = saturate(1.0 - 40.0 * off) + 1e-4;
            sum += counts * is.x;
            count += counts;
        }
    }
    // Some of them alone are more than 1.
    let taken = max(1.0 - sum / count, 0.0) * kino_input.amount;
    return vec4f(select(saturate(1.0 - taken), 1.0, deep == 0.0));
}
