// Eight colour bars, a ramp from black to white, and a line that moves with time.

struct Input {
    // Where the line is, from 0 (left) to 1 (right). The rest fills up 16 bytes.
    line: vec4f,
}

@group(0) @binding(0) var<uniform> input: Input;

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) at: vec2f,
}

@vertex
fn corner(@builtin(vertex_index) index: u32) -> Corner {
    // One triangle that is larger than the picture.
    let at = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Corner(vec4f(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0, 0.0, 1.0), at);
}

@fragment
fn point(in: Corner) -> @location(0) vec4f {
    if abs(in.at.x - input.line.x) < 0.01 {
        return vec4f(1.0);
    }
    if in.at.y > 0.75 {
        return vec4f(vec3f(in.at.x), 1.0);
    }
    let bar = 7u - min(u32(in.at.x * 8.0), 7u);
    let on = vec3u((bar >> 1u) & 1u, (bar >> 2u) & 1u, bar & 1u);
    return vec4f(vec3f(on) * 0.75, 1.0);
}
