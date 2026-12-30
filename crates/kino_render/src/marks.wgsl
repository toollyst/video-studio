// A line around what is marked, over the finished picture. How far away everything is comes as
// `near / distance`: 1 at the nearest, and 0 where nothing is. In a flat picture it goes evenly.

@group(0) @binding(0) var scene: texture_depth_2d;
@group(0) @binding(1) var marked: texture_depth_2d;
// See `kino_Input` in scene_pass.wgsl, of which this is the beginning.
struct Input {
    lens: vec4f,
    deep: vec4f,
}
@group(0) @binding(2) var<uniform> input: Input;

// Which color a ghost has, as a number, and 0 where none is.
@group(0) @binding(3) var ghosts: texture_2d<u32>;

// As in MarkLook in marks.rs.
struct Look {
    color: vec3f,
    wide: f32,
    behind: f32,
    edge: f32,
}
@group(0) @binding(4) var<uniform> look: Look;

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
    let wide = i32(ceil(look.wide));
    for (var y = -wide; y <= wide; y++) {
        for (var x = -wide; x <= wide; x++) {
            let there = clamp(at + vec2i(x, y), vec2i(), last);
            let far = textureLoad(marked, there, 0);
            if far > 0.0 {
                let covers = saturate(look.wide + 0.5 - length(vec2f(vec2i(x, y))));
                let is_seen = far * NEARER >= textureLoad(scene, there, 0);
                most = max(most, covers * select(look.behind, 1.0, is_seen));
            }
        }
    }
    return vec4f(look.color, most);
}

// Where a ghost ends or another one begins, it is stronger.
@fragment
fn ghost(@builtin(position) position: vec4f) -> @location(0) vec4f {
    let at = vec2i(position.xy);
    let is = textureLoad(ghosts, at, 0).x;
    if is == 0u || textureLoad(marked, at, 0) * NEARER < textureLoad(scene, at, 0) {
        discard;
    }
    let last = vec2i(textureDimensions(ghosts)) - 1;
    var ends = false;
    for (var way = 0; way < 4; way++) {
        let there = at + array(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1))[way];
        ends = ends || textureLoad(ghosts, clamp(there, vec2i(), last), 0).x != is;
    }
    let color = unpack4x8unorm(is);
    return vec4f(color.rgb, min(color.a * select(1.0, look.edge, ends), 1.0));
}

struct End {
    @builtin(position) position: vec4f,
    // How many points it is beside the middle of the line, and beyond a dot.
    @location(0) @interpolate(linear) away: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
    @location(2) @interpolate(flat) wide: f32,
}

// A piece of a line from one place to the next, both as the camera sees them. As many as follow
// each other do not lie over each other, or it would be seen where they meet. A dot is one from a
// place to the same.
@vertex
fn end(
    @builtin(vertex_index) index: u32,
    @location(0) start: vec3f,
    @location(1) stop: vec3f,
    @location(2) color: vec4f,
    @location(3) wide: f32,
) -> End {
    let near = input.lens.z;
    let is_flat = near == 0.0;
    let far = select(-vec2f(start.z, stop.z), vec2f(1.0), is_flat);
    if max(far.x, far.y) <= near {
        return End(vec4f(0.0, 0.0, 2.0, 1.0), vec2f(), color, wide);
    }
    // What is behind the camera is cut off.
    let cut = select(vec2f(), (near - far) / (far.yx - far), far < vec2f(near));
    let ends = array(mix(start, stop, cut.x), mix(stop, start, cut.y));
    let half_size = vec2f(textureDimensions(scene)) / 2.0;
    let ahead = select(-vec2f(ends[0].z, ends[1].z), vec2f(1.0), is_flat);
    let a = input.lens.xy * ends[0].xy / ahead.x * half_size;
    let b = input.lens.xy * ends[1].xy / ahead.y * half_size;
    let is_dot = all(start == stop);
    let along = select((b - a) / max(length(b - a), 1e-6), vec2f(1.0, 0.0), is_dot);
    let corner = array(0u, 1u, 2u, 2u, 1u, 3u)[index];
    let is_last = (corner & 1u) == 1u;
    let side = vec2f(select(0.0, select(-1.0, 1.0, is_last), is_dot), select(-1.0, 1.0, corner > 1u));
    let away = side * (wide / 2.0 + 0.5);
    let here = ends[u32(is_last)];
    let deep = dot(input.deep.xyz, here) + input.deep.w;
    // A way can go on where nothing else is seen any more.
    let at = select(
        vec4f(input.lens.xy * here.xy, near, -here.z),
        vec4f(input.lens.xy * here.xy, clamp(deep, 0.0, 1.0), 1.0), is_flat,
    );
    let moved = along * away.x + vec2f(-along.y, along.x) * away.y;
    return End(at + vec4f(moved / half_size * at.w, 0.0, 0.0), away, color, wide);
}

@fragment
fn stroke(end: End) -> @location(0) vec4f {
    let is_seen = end.position.z * NEARER >= textureLoad(scene, vec2i(end.position.xy), 0);
    let covers = saturate(end.wide / 2.0 + 0.5 - abs(end.away));
    let seen = select(look.behind, 1.0, is_seen);
    return vec4f(end.color.rgb, end.color.a * covers.x * covers.y * seen);
}
