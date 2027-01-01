// The last step of a picture: from how much light there is to the colours of the screen. The
// same as `finish` in `lib.rs`, where the numbers come from. Only for ACES 2.0, `aces2.wgsl`
// stands below this.

struct Input {
    // Brightness and white, ACEScg to the primaries of sRGB, and what comes before and after the
    // curve of `agx`. The rows come as columns here, so a color stands in front of its matrix.
    // As arrays of rows they took most of the time without a graphics card.
    balance: mat3x3f,
    to_screen: mat3x3f,
    before: mat3x3f,
    after: mat3x3f,
    // Middle grey on that curve, and the exponents below and above it.
    curve: vec4f,
    // From where on strong colours are pulled in, and over how much.
    free: vec4f,
    over: vec4f,
    // What is behind everything, as the screen gets it, or the color of a fog that lies over it.
    // Then what is seen through that.
    behind: vec4f,
    far: vec4f,
    contrast: f32,
    middle: f32,
}

// What is known before anything is drawn, so that no point pays for what it does not need.
override strong: bool;
override contrasts: bool;
override stripes: bool;
override through: bool;
override open: bool;

@group(0) @binding(0) var<uniform> input: Input;
@group(0) @binding(1) var light: texture_2d<f32>;
// How much is left of what is seen through a fog, where nothing else stands.
@group(0) @binding(3) var left: texture_2d<f32>;

@vertex
fn corner(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    // One triangle that is larger than the picture.
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

// One for each transform: a card gets ready only what the one it draws with needs.
@fragment
fn plain(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let is = textureLoad(light, vec2u(at.xy), 0);
    return shown(at, graded(alone(is)) * input.to_screen, is.a);
}

@fragment
fn agx(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let is = textureLoad(light, vec2u(at.xy), 0);
    return shown(at, agx_of(graded(alone(is))), is.a);
}

// Nothing is done to it, so that it can become a part of a mean.
@fragment
fn same(@builtin(position) at: vec4f) -> @location(0) vec4f {
    return textureLoad(light, vec2u(at.xy), 0);
}

@fragment
fn same_left(@builtin(position) at: vec4f) -> @location(0) vec4f {
    return textureLoad(left, vec2u(at.xy), 0);
}

// How much light there is, as eyes see it, before anything is done to it, and in how much of the
// point.
@fragment
fn meter(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let is = textureLoad(light, vec2u(at.xy), 0);
    let y = dot(alone(is), vec3f(0.2722287, 0.6740818, 0.0536895));
    return vec4f(max(y, 0.0), is.a, 0.0, 0.0);
}

// The light of what stands in a point that it does not fill. All that stands there is added up, and
// what is behind it has none.
fn alone(is: vec4f) -> vec3f {
    return select(is.rgb, is.rgb / is.a, is.a > 0.0 && is.a < 1.0);
}

fn graded(light: vec3f) -> vec3f {
    var c = light * input.balance;
    if strong {
        c = compress(c);
    }
    c = max(c, vec3f(0.0));
    if contrasts {
        let stops = input.contrast * log2(max(c, vec3f(1e-30)) / input.middle);
        let more = min(input.middle * exp2(clamp(stops, vec3f(-100.0), vec3f(20.0))), vec3f(65504.0));
        c = select(more, vec3f(0.0), c == vec3f(0.0));
    }
    return c;
}

// `c` in front of what is behind everything.
fn shown(at: vec4f, c: vec3f, opacity: f32) -> vec4f {
    var front = on_screen(clamp(c, vec3f(0.0), vec3f(1.0)));
    if stripes && min(front.r, min(front.g, front.b)) * 255.0 >= 253.5 {
        front *= step(4.0, (at.x + at.y) % 8.0);
    }
    if through {
        let far = min(textureLoad(left, vec2u(at.xy), 0).r, 1.0 - opacity);
        let near = front * opacity + input.behind.rgb * (1.0 - opacity - far);
        if open {
            let is = 1.0 - far;
            return vec4f(near / max(is, 1e-6), is);
        }
        return vec4f(near + input.far.rgb * far, 1.0);
    }
    if open {
        return vec4f(select(front, vec3f(0.0), opacity == 0.0), opacity);
    }
    return vec4f(front * opacity + input.behind.rgb * (1.0 - opacity), 1.0);
}

fn compress(c: vec3f) -> vec3f {
    let most = max(c.r, max(c.g, c.b));
    if most <= 0.0 {
        return c;
    }
    let far = (most - c) / most;
    let x = max(far - input.free.xyz, vec3f(0.0)) / input.over.xyz;
    let near = x / pow(1.0 + pow(x, vec3f(1.2)), vec3f(1.0 / 1.2));
    return select(most - (input.free.xyz + input.over.xyz * near) * most, c, far < input.free.xyz);
}

fn agx_of(c: vec3f) -> vec3f {
    let stops = log2(max(c * input.before, vec3f(1e-10)) / 0.18);
    let x = clamp((stops + 10.0) / 16.5, vec3f(0.0), vec3f(1.0));
    let mid = input.curve;
    let below = mid.y * pow(x / mid.x, vec3f(mid.z));
    let above = 1.0 - (1.0 - mid.y) * pow((1.0 - x) / (1.0 - mid.x), vec3f(mid.w));
    let y = select(above, below, x < vec3f(mid.x));
    let light = select(pow((y + 0.055) / 1.055, vec3f(2.4)), y / 12.92, y <= vec3f(0.04045));
    return light * input.after;
}

// Screens expect their values along this curve (IEC 61966-2-1).
fn on_screen(linear: vec3f) -> vec3f {
    let curve = 1.055 * pow(linear, vec3f(1.0 / 2.4)) - 0.055;
    return select(curve, 12.92 * linear, linear <= vec3f(0.0031308));
}
