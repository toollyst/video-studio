// A line around what is marked, over the finished picture. How far away everything is comes as
// `near / distance`: 1 at the nearest, and 0 where nothing is.

@group(0) @binding(0) var scene: texture_depth_2d;
@group(0) @binding(1) var marked: texture_depth_2d;

// So many points wide it is.
const WIDE: i32 = 2;
const COLOR = vec3f(1.0, 2.0 / 3.0, 0.0);
// How much is seen of it where something else is in front.
const FAINT: f32 = 0.35;
// The same surface is not calculated to the last digit alike in both.
const NEARER: f32 = 1.0005;

@vertex
fn corner(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    let at = vec2u(index & 1u, index >> 1u);
    return vec4f(vec2f(at) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn point(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let at = vec2i(position.xy);
    if textureLoad(marked, at, 0) > 0.0 {
        discard;
    }
    let last = vec2i(textureDimensions(marked)) - 1;
    var most = 0.0;
    for (var y = -WIDE; y <= WIDE; y++) {
        for (var x = -WIDE; x <= WIDE; x++) {
            let there = clamp(at + vec2i(x, y), vec2i(), last);
            let far = textureLoad(marked, there, 0);
            if far > 0.0 {
                let covers = saturate(f32(WIDE) + 0.5 - length(vec2f(vec2i(x, y))));
                let is_seen = far * NEARER >= textureLoad(scene, there, 0);
                most = max(most, covers * select(FAINT, 1.0, is_seen));
            }
        }
    }
    return vec4f(COLOR, most);
}
