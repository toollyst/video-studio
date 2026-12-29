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
    // Times the way from a lamp this is how far it is inside of a cone, less the last one. A sun
    // has here where its slices begin, how many there are, how wide the edge of a shadow gets for
    // each metre, and which picture the first of them has.
    cone: vec4f,
}

// A part of what the camera sees, as a sun sees it. It is behind the lights, as two of them.
struct kino_Slice {
    // Where a place is in its picture, in points from the top left, and how near to the sun.
    x: vec4f,
    y: vec4f,
    z: vec4f,
    // How far from the camera it ends, where it begins to go over into the next one, how large a
    // point of its picture is, and how deep all of it.
    ends: vec4f,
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

// For each slice how near to its sun something is.
@group(0) @binding(6) var kino_near: texture_depth_2d_array;
@group(0) @binding(7) var kino_exactly: sampler;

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

fn kino_slice(at: u32) -> kino_Slice {
    let first = kino_lamps[at];
    return kino_Slice(first.at, first.color, first.cone, kino_lamps[at + 1u].at);
}

// Four points of a picture and what is known of a surface there: by how much what the sun sees is
// nearer to it than the surface is, how much of that means nothing yet, and how much of each
// counts between them.
struct kino_Four {
    nearer: vec4f,
    least: vec4f,
    part: vec4f,
}

// The surface goes on as a plane, which is `deep` at `middle` and gets nearer by `slope` with each
// point. So a flat one never throws a shadow on itself, however little the sun gets there. What
// stands beside it is only in front of the sun when it is much higher than it is far: otherwise
// the wall in a corner would darken the floor, and a round thing itself. `part` is as deep as a
// point is wide.
fn kino_four(layer: i32, at: vec2f, middle: vec3f, slope: vec2f, part: f32) -> kino_Four {
    let size = f32(textureDimensions(kino_near).x);
    let corner = floor(at - 0.5);
    let there = textureGather(kino_near, kino_exactly, (corner + 1.0) / size, layer);
    let base = dot(corner + 0.5 - middle.xy, slope) + middle.z;
    let plane = vec4f(base + slope.y, base + slope.x + slope.y, base + slope.x, base);
    let f = at - 0.5 - corner;
    let g = 1.0 - f;
    let x = corner.x + 0.5 - middle.x + vec4f(0.0, 1.0, 1.0, 0.0);
    let y = corner.y + 0.5 - middle.y + vec4f(1.0, 1.0, 0.0, 0.0);
    let least = part * (0.5 + 3.0 * sqrt(x * x + y * y));
    return kino_Four(there - plane, least, vec4f(g.x * f.y, f.x * f.y, f.x * g.y, g.x * g.y));
}

// How much of a sun is seen from here, in one of its slices (Fernando, "Percentage-closer soft
// shadows", 2005). The surface there faces `faces`, and `wide` is how wide a shadow's edge gets.
fn kino_sunlit(
    slice: kino_Slice, layer: i32, here: vec3f, faces: vec3f, wide: f32, turn: vec2f,
) -> f32 {
    let place = vec4f(here, 1.0);
    let middle = vec3f(dot(slice.x, place), dot(slice.y, place), dot(slice.z, place));
    let point = slice.ends.z;
    let deep = slice.ends.w;
    // One that the sun hardly touches would be as steep as one likes.
    let part = point / deep;
    let along = dot(faces, slice.z.xyz);
    let steep = -vec2f(dot(faces, slice.x.xyz), dot(faces, slice.y.xyz)) * part * part;
    let most = 100.0 * part;
    let slope = select(steep / along, sign(along) * normalize(steep) * most,
        length(steep) > abs(along) * most);

    // How far away on average is what stands between? What is near only counts close to the
    // middle, so that is where most look.
    let far = clamp((1.0 - middle.z) * deep * wide / point, 2.0, 32.0);
    let golden = mat2x2f(-0.7373688, 0.6754903, -0.6754903, -0.7373688);
    var way = turn;
    var sum = 0.0;
    var count = 0.0;
    for (var i = 0; i < 12; i++) {
        way = golden * way;
        let part_of = f32(i) / 11.0;
        let out = part_of * part_of * far;
        let four = kino_four(layer, middle.xy + way * out, middle, slope, part);
        // What is so far beside that the sun is seen past it does not count.
        let least = max(four.least, vec4f((out - 1.5) * part / wide));
        let between = select(vec4f(0.0), vec4f(1.0), four.nearer > least);
        sum += dot(between, four.nearer);
        count += dot(between, vec4f(1.0));
    }
    if count == 0.0 {
        return 1.0;
    }
    let edge = clamp(sum / count * deep * wide / point, 1.5, 32.0);
    var light = 0.0;
    for (var i = 0; i < 16; i++) {
        way = golden * way;
        let four = kino_four(
            layer, middle.xy + way * sqrt((f32(i) + 0.5) / 16.0) * edge, middle, slope,
            part,
        );
        light += dot(four.part, select(vec4f(1.0), vec4f(0.0), four.nearer > four.least));
    }
    return light / 16.0;
}

// How much of a sun is seen from a place.
fn kino_shadow(lamp: kino_Lamp, here: vec3f, faces: vec3f, at: vec2f) -> f32 {
    let first = u32(lamp.cone.x);
    let count = u32(lamp.cone.y);
    if count == 0u {
        return 1.0;
    }
    // The samples lie another way at each point of the picture, and there always the same one
    // (Jimenez, "Next generation post processing in Call of Duty", 2014).
    let angle = 6.2831853 * fract(52.982918 * fract(dot(at, vec2f(0.06711056, 0.00583715))));
    let turn = vec2f(cos(angle), sin(angle));
    var number = 0u;
    var slice = kino_slice(first);
    while -here.z > slice.ends.x && number + 1u < count {
        number++;
        slice = kino_slice(first + 2u * number);
    }
    let layer = i32(u32(lamp.cone.w) + number);
    var light = kino_sunlit(slice, layer, here, faces, lamp.cone.z, turn);
    let over = (-here.z - slice.ends.y) / (slice.ends.x - slice.ends.y);
    if over > 0.0 && number + 1u < count {
        let next = kino_slice(first + 2u * number + 2u);
        light = mix(
            light, kino_sunlit(next, layer + 1, here, faces, lamp.cone.z, turn), min(over, 1.0),
        );
    }
    return light;
}

// What all lights do with a point. The surface itself faces `faces`, or the other way.
fn kino_lit(is: kino_Ready, here: vec3f, faces: vec3f, at: vec2f) -> vec3f {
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
                var sent = kino_from(is, way.xyz) * lamp.color.rgb * way.w;
                if lamp.at.w < 0.0 && dot(sent, vec3f(1.0)) != 0.0 {
                    sent *= kino_shadow(lamp, here, faces, at);
                }
                all += sent;
            }
        }
    }
    return all;
}

@fragment
fn kino_point(in: kino_Corner, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let faces = cross(dpdx(in.here), dpdy(in.here));
    var own = kino_own(kino_Row(in.base, in.below, in.coat, in.glow), normalize(in.normal));
    let facing = own.normal;
    own = kino_pictured(own, in.takes, in.place, in.uv);
    var s = surface(Point(in.place, facing), own);
    s.emission /= kino_input.lens.w;

    let turned = in.normal_x * s.normal.x + in.normal_y * s.normal.y + in.normal_z * s.normal.z;
    // On a very flat thing this can be so short that its square is zero.
    let largest = max(abs(turned.x), max(abs(turned.y), abs(turned.z)));
    let normal = normalize(turned / largest);
    let is_flat = kino_input.lens.z == 0.0;
    let ready = kino_ready(
        s, select(-normal, normal, front),
        normalize(select(-in.here, vec3f(0.0, 0.0, 1.0), is_flat)), kino_input.around.rgb,
        in.position.xy,
    );
    let light = kino_lit(ready, in.here, faces, in.position.xy);
    // As much as a picture of 16 bit floats can hold.
    return vec4f(min(light, vec3f(65504.0)), 1.0);
}

// Which thing is seen at a point. Its number is where otherwise its first take is.
@fragment
fn kino_number(in: kino_Corner) -> @location(0) u32 {
    return in.takes.x;
}
