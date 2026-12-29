// Things in the light of all lights and of what comes from all around. Everything is measured
// from the camera: x to its right, y up, and it looks along −z. In front of this stand a paint
// and what calculates the light, which are `kino_ready` and `kino_from`.

struct kino_Input {
    // What one metre, one metre ahead, takes up of half the picture (x, y), and the nearest
    // distance that is seen (z). That is 0 in a flat picture, where all rays go the same way.
    // And the light in cd/m² that is white (w).
    lens: vec4f,
    // The depth of a place in a flat one is its product with xyz, and w more.
    deep: vec4f,
    // What a white surface sends to the camera of the light from all around. 1 is white. And how
    // many numbers a cell has.
    around: vec4f,
    // How many cells there are for a point of the picture, across and down, and by how much to
    // multiply the logarithm of a distance and what to add for how many there are up to there.
    cells: vec4f,
}

// One light.
struct kino_Lamp {
    // Where it is, and the square of its radius. That is below 0 for a sun, and then the first
    // three are the way to it.
    at: vec4f,
    // What a white surface at one metre sends to the camera, and 1 over the square of its reach.
    color: vec4f,
    // Times the way from a lamp this is how far it is inside of a cone, less the last one.
    cone: vec4f,
}

// What a material says, as `Surface` without the normal: the base color and metalness, then
// roughness, diffuse roughness, specular weight and ior, then the four of the coat, and then
// emission and opacity.
struct kino_Row {
    base: vec4f,
    below: vec4f,
    coat: vec4f,
    glow: vec4f,
}

@group(0) @binding(0) var<uniform> kino_input: kino_Input;
@group(0) @binding(1) var<storage, read> kino_rows: array<kino_Row>;

@group(0) @binding(4) var<storage, read> kino_lamps: array<kino_Lamp>;
// For each cell one bit for every light: whether it can be seen there.
@group(0) @binding(5) var<storage, read> kino_cells: array<u32>;

struct kino_Corner {
    @builtin(position) position: vec4f,
    @location(0) here: vec3f,
    // The same point in the space of the thing, and the way the surface faces there.
    @location(1) place: vec3f,
    @location(2) normal: vec3f,
    // How ways of the surface are turned into the space of the camera.
    @location(3) @interpolate(flat) normal_x: vec3f,
    @location(4) @interpolate(flat) normal_y: vec3f,
    @location(5) @interpolate(flat) normal_z: vec3f,
    // The row of the thing. It is looked up here and not for every point, which takes long where a
    // processor draws.
    @location(6) @interpolate(flat) base: vec4f,
    @location(7) @interpolate(flat) below: vec4f,
    @location(8) @interpolate(flat) coat: vec4f,
    @location(9) @interpolate(flat) glow: vec4f,
    @location(10) uv: vec2f,
    // The first of what it takes out of pictures, and how many.
    @location(11) @interpolate(flat) takes: vec2u,
}

// Where in the picture a place is, and how deep. That is `near / distance`: 1 at the nearest, 0
// without end. Small distances and large ones are told apart equally well that way.
fn kino_position(here: vec3f) -> vec4f {
    if kino_input.lens.z == 0.0 {
        let deep = dot(kino_input.deep.xyz, here) + kino_input.deep.w;
        return vec4f(kino_input.lens.xy * here.xy, deep, 1.0);
    }
    return vec4f(kino_input.lens.xy * here.xy, kino_input.lens.z, -here.z);
}

@vertex
fn kino_corner(
    @location(0) point: vec3f,
    @location(1) normal: vec3f,
    @location(2) at: vec3f,
    @location(3) turn_x: vec3f,
    @location(4) turn_y: vec3f,
    @location(5) turn_z: vec3f,
    @location(6) normal_x: vec3f,
    @location(7) normal_y: vec3f,
    @location(8) normal_z: vec3f,
    @location(9) row: u32,
    @location(10) uv: vec2f,
    @location(11) takes: vec2u,
) -> kino_Corner {
    let place = point + push(Point(point, normal));
    let here = turn_x * place.x + turn_y * place.y + turn_z * place.z + at;
    let position = kino_position(here);
    let is = kino_rows[row];
    return kino_Corner(
        position, here, place, normal, normal_x, normal_y, normal_z, is.base, is.below, is.coat,
        is.glow, uv, takes,
    );
}

// What the material says about a point that faces this way.
fn kino_own(is: kino_Row, normal: vec3f) -> Surface {
    var own = Surface();
    own.base_color = is.base.rgb;
    own.metalness = is.base.a;
    own.roughness = is.below.x;
    own.diffuse_roughness = is.below.y;
    own.specular_weight = is.below.z;
    own.ior = is.below.w;
    own.coat_weight = is.coat.x;
    own.coat_roughness = is.coat.y;
    own.coat_ior = is.coat.z;
    own.coat_darkening = is.coat.w;
    own.emission = is.glow.rgb;
    own.opacity = is.glow.a;
    own.normal = normal;
    return own;
}

// The way to a light, and how much of it arrives.
fn kino_way(lamp: kino_Lamp, here: vec3f) -> vec4f {
    if lamp.at.w < 0.0 {
        return vec4f(lamp.at.xyz, 1.0);
    }
    let way = lamp.at.xyz - here;
    let two = dot(way, way);
    let toward = way * inverseSqrt(max(two, 1e-20));
    let part = two * lamp.color.w;
    let end = saturate(1.0 - part * part);
    let edge = saturate(dot(toward, lamp.cone.xyz) + lamp.cone.w);
    return vec4f(toward, end * end * edge * edge / max(two, lamp.at.w));
}

// What all lights do with a point.
fn kino_lit(is: kino_Ready, here: vec3f, at: vec2f) -> vec3f {
    let words = u32(kino_input.around.w);
    let across = vec2u(at * kino_input.cells.xy);
    let deep = clamp(log2(max(-here.z, 1e-9)) * kino_input.cells.z + kino_input.cells.w, 0.0, 23.0);
    let cell = ((u32(deep) * 9u + across.y) * 16u + across.x) * words;
    var all = is.rest;
    for (var word = 0u; word < words; word++) {
        var left = kino_cells[cell + word];
        while left != 0u {
            let lamp = kino_lamps[word * 32u + firstTrailingBit(left)];
            left &= left - 1u;
            let way = kino_way(lamp, here);
            if way.w > 0.0 {
                all += kino_from(is, way.xyz) * lamp.color.rgb * way.w;
            }
        }
    }
    return all;
}

@fragment
fn kino_point(in: kino_Corner, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    var own = kino_own(kino_Row(in.base, in.below, in.coat, in.glow), normalize(in.normal));
    let facing = own.normal;
    own = kino_pictured(own, in.takes, in.place, in.uv);
    var s = surface(Point(in.place, facing), own);
    s.emission /= kino_input.lens.w;

    let faces = in.normal_x * s.normal.x + in.normal_y * s.normal.y + in.normal_z * s.normal.z;
    // On a very flat thing this can be so short that its square is zero.
    let largest = max(abs(faces.x), max(abs(faces.y), abs(faces.z)));
    let normal = normalize(faces / largest);
    let is_flat = kino_input.lens.z == 0.0;
    let ready = kino_ready(
        s, select(-normal, normal, front),
        normalize(select(-in.here, vec3f(0.0, 0.0, 1.0), is_flat)), kino_input.around.rgb,
        in.position.xy,
    );
    let light = kino_lit(ready, in.here, in.position.xy);
    // As much as a picture of 16 bit floats can hold.
    return vec4f(min(light, vec3f(65504.0)), 1.0);
}

// Which thing is seen at a point. Its number is where otherwise its first take is.
@fragment
fn kino_number(in: kino_Corner) -> @location(0) u32 {
    return in.takes.x;
}
