// Things in the light of one sun and of what comes from all around. Everything is measured
// from the camera: x to its right, y up, and it looks along −z.

struct Input {
    // What one metre, one metre ahead, takes up of half the picture (x, y), and the nearest
    // distance that is seen (z).
    lens: vec4f,
    toward_sun: vec4f,
    // What a white surface that faces the light sends to the camera. 1 is white in the picture.
    sun: vec4f,
    around: vec4f,
}

@group(0) @binding(0) var<uniform> input: Input;

struct Corner {
    @builtin(position) position: vec4f,
    @location(0) normal: vec3f,
    @location(1) color: vec3f,
}

@vertex
fn corner(
    @location(0) point: vec3f,
    @location(1) normal: vec3f,
    @location(2) at: vec3f,
    @location(3) turn_x: vec3f,
    @location(4) turn_y: vec3f,
    @location(5) turn_z: vec3f,
    @location(6) normal_x: vec3f,
    @location(7) normal_y: vec3f,
    @location(8) normal_z: vec3f,
    @location(9) color: vec3f,
) -> Corner {
    let here = turn_x * point.x + turn_y * point.y + turn_z * point.z + at;
    let faces = normal_x * normal.x + normal_y * normal.y + normal_z * normal.z;
    // On a very flat thing this can be so short that its square is zero.
    let largest = max(abs(faces.x), max(abs(faces.y), abs(faces.z)));
    // The depth is `near / distance`: 1 at the nearest, 0 without end. Small distances and
    // large ones are told apart equally well that way.
    let position = vec4f(input.lens.xy * here.xy, input.lens.z, -here.z);
    return Corner(position, normalize(faces / largest), color);
}

@fragment
fn point(in: Corner, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let normal = normalize(select(-in.normal, in.normal, front));
    let sunlight = input.sun.rgb * max(dot(normal, input.toward_sun.xyz), 0.0);
    let light = in.color * (sunlight + input.around.rgb);
    return vec4f(to_srgb(clamp(light, vec3f(0.0), vec3f(1.0))), 1.0);
}

// Screens expect their values along this curve (IEC 61966-2-1).
fn to_srgb(linear: vec3f) -> vec3f {
    let curve = 1.055 * pow(linear, vec3f(1.0 / 2.4)) - 0.055;
    return select(curve, 12.92 * linear, linear <= vec3f(0.0031308));
}
