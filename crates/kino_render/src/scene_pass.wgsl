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
    // The axes of the camera in the world, and how far to move each place along them. Whatever
    // else is seen from has these three as well.
    right: vec4f,
    up: vec4f,
    back: vec4f,
    // The cosine and the sine of how far to the right the light from all around is turned. And
    // how much of half the picture a point of it is.
    around_turn: vec4f,
    // By how much this picture lies beside where it should, in halves of a picture, and by how
    // much the samples of shadows are turned. Several of the same moment are other ones.
    moved: vec4f,
    // The fog, as light gets lost in it, and the most of that. The light of the fog itself when it
    // has a color, and whether it has. Then which of the lamps is the first of its suns, how many
    // there are, how much of their light goes straight on, and how high above the ground at 0 the
    // camera is. At last how straight that light goes on. Behind that stands where in a larger
    // picture this one begins, in points.
    fog: vec4f,
    fog_color: vec4f,
    fog_suns: vec4f,
    fog_ahead: vec4f,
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
    // Where the first of its slices is, how many there are, and for a sun how wide the edge of a
    // shadow gets for each metre, and at most in points of what the sun sees.
    shadow: vec4f,
}

// What a light sees of the things. It is behind the lights, as two of them.
struct kino_Slice {
    // For a sun, where a place is in its picture, in points from the top left, and how near to it.
    // For a lamp, how far to its right, up and back a place is.
    x: vec4f,
    y: vec4f,
    z: vec4f,
    // Which picture, where in it from the left and the top, and how large. That is 0 when nothing
    // is there.
    tile: vec4f,
    // For a sun, how far from the camera it ends, where it begins to go over into the next one,
    // how large a point of its picture is, and how deep all of it. For a lamp, the nearest that it
    // sees, how many points one metre takes up one metre ahead, how large the lamp is, and how
    // wide the edge of a shadow is at least.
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

// A thing in the world. It stands so far from the middle of its zone, and the next three are its
// axes. Of what it takes out of pictures there is the first and, in the lowest four bits, how
// many, and the same for what makes holes in it.
struct kino_Thing {
    at: vec3f,
    zone: u32,
    x: vec3f,
    takes: u32,
    y: vec3f,
    holes: u32,
    z: vec3f,
    number: u32,
    normal_x: vec3f,
    normal_y: vec3f,
    normal_z: vec3f,
    row: kino_Row,
}

@group(0) @binding(0) var<uniform> kino_input: kino_Input;
@group(0) @binding(1) var<storage, read> kino_things: array<kino_Thing>;
// How far each zone is from the camera, along the axes of the world.
@group(0) @binding(8) var<storage, read> kino_zones: array<vec3f>;

@group(0) @binding(4) var<storage, read> kino_lamps: array<kino_Lamp>;
// For each cell one bit for every light: whether it can be seen there.
@group(0) @binding(5) var<storage, read> kino_cells: array<u32>;

// For each slice how near to its light something is.
@group(0) @binding(6) var kino_near: texture_depth_2d_array;
@group(0) @binding(7) var kino_exactly: sampler;

// The light of the sky, where there is one: as mirrors of different roughness send it, each half
// as large as the one before, and as something matte does. Both lie in it as the world does.
@group(0) @binding(9) var kino_mirrors: texture_cube<f32>;
@group(0) @binding(10) var kino_mattes: texture_cube<f32>;
@group(0) @binding(11) var kino_evenly: sampler;
override kino_has_sky = false;
// How open each point is to that light. Where nobody looked it is one point, and all is open.
@group(0) @binding(12) var kino_openness: texture_2d<f32>;
var<private> kino_open: f32 = 1.0;
// The same for what is matte. What is bright gets some of the light back from what is near.
var<private> kino_open_matte = vec3f(1.0);
// Where the thing itself faces, without what a picture says about that.
var<private> kino_faces: vec3f;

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
    // What it takes out of pictures, what of that makes holes, and its number.
    @location(11) @interpolate(flat) takes: vec3u,
}

// Where in the picture a place is, and how deep. That is `near / distance`: 1 at the nearest, 0
// without end. Small distances and large ones are told apart equally well that way.
fn kino_position(here: vec3f) -> vec4f {
    if kino_input.lens.z == 0.0 {
        let deep = dot(kino_input.deep.xyz, here) + kino_input.deep.w;
        return vec4f(kino_input.lens.xy * here.xy + kino_input.moved.xy, deep, 1.0);
    }
    let at = kino_input.lens.xy * here.xy - here.z * kino_input.moved.xy;
    return vec4f(at, kino_input.lens.z, -here.z);
}

// A way in the world as it is seen.
fn kino_turned(way: vec3f) -> vec3f {
    return vec3f(
        dot(kino_input.right.xyz, way), dot(kino_input.up.xyz, way), dot(kino_input.back.xyz, way),
    );
}

@vertex
fn kino_corner(
    @location(0) point: vec3f,
    @location(1) normal: vec3f,
    @location(2) which: u32,
    @location(10) uv: vec2f,
) -> kino_Corner {
    let is = kino_things[which];
    let place = point + push(Point(point, normal));
    let far = (is.x * place.x + is.y * place.y + is.z * place.z + is.at) + kino_zones[is.zone];
    let here = kino_turned(far) + vec3f(kino_input.right.w, kino_input.up.w, kino_input.back.w);
    return kino_Corner(
        kino_position(here), here, place, normal, kino_turned(is.normal_x),
        kino_turned(is.normal_y), kino_turned(is.normal_z), is.row.base, is.row.below, is.row.coat,
        is.row.glow, uv, vec3u(is.takes, is.holes, is.number),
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
    return kino_Slice(first.at, first.color, first.cone, first.shadow, kino_lamps[at + 1u].at);
}

// How a surface lies in what a light sees. All is in points of that picture.
struct kino_Look {
    // The picture, and where in it the part begins that belongs to this look. All else is counted
    // from there, so that nothing depends on where that is. Then how much of it can be asked for.
    layer: i32,
    begins: vec2f,
    high: vec2f,
    // Where the point is, how near to the light, and by how much that is more with each point
    // across and down. That is so for a lamp too, where what is kept is 1 over the distance.
    middle: vec3f,
    slope: vec2f,
    // How near something is that is as much nearer as a point is wide.
    part: f32,
    // How wide the edge of a shadow gets for what is so much nearer, and the least and the most.
    soft: f32,
    least: f32,
    most: f32,
}

// Four points of a picture and what is known of a surface there: by how much what the light sees
// is nearer to it than the surface is, how much of that means nothing yet, and how much of each
// counts between them.
struct kino_Four {
    nearer: vec4f,
    least: f32,
    part: vec4f,
}

// The surface goes on as a plane. So a flat one never throws a shadow on itself, however little
// light gets there. What stands beside it is only in front of the light when it is much higher
// than it is far: otherwise the wall in a corner would darken the floor, and a round thing itself.
fn kino_four(look: kino_Look, beside: vec2f) -> kino_Four {
    let at = clamp(look.middle.xy + beside, vec2f(1.0), look.high);
    let size = f32(textureDimensions(kino_near).x);
    let corner = floor(at - 0.5);
    let there = textureGather(kino_near, kino_exactly, (look.begins + corner + 1.0) / size, look.layer);
    let away = corner + 0.5 - look.middle.xy;
    let base = dot(away, look.slope) + look.middle.z;
    let plane = base + vec4f(look.slope.y, look.slope.x + look.slope.y, look.slope.x, 0.0);
    let f = at - 0.5 - corner;
    let g = 1.0 - f;
    let least = look.part * (2.0 + 3.0 * length(away + 0.5));
    return kino_Four(there - plane, least, vec4f(g.x * f.y, f.x * f.y, f.x * g.y, g.x * g.y));
}

// The least steep of these two: one that the light hardly touches would be as steep as one likes.
fn kino_steep(over: vec2f, along: f32, part: f32) -> vec2f {
    let most = 100.0 * part;
    if length(over) > abs(along) * most {
        return sign(along) * normalize(over) * most;
    }
    return over / along;
}

// How much of a light is seen from a point (Fernando, "Percentage-closer soft shadows", 2005).
fn kino_seen_from(look: kino_Look, turn: vec2f, is_open: bool) -> f32 {
    // How far away on average is what stands between? What is near only counts close to the
    // middle, so that is where most look.
    let far = clamp((1.0 - look.middle.z) * look.soft, 2.0, look.most);
    let golden = mat2x2f(-0.7373688, 0.6754903, -0.6754903, -0.7373688);
    var way = turn;
    var sum = 0.0;
    var count = 0.0;
    // Few are enough to see all of a small part.
    let steps = select(clamp(ceil(far * far * 0.8) + 1.0, 5.0, 12.0), 0.0, is_open);
    let inward = saturate((far - 2.0) * 0.2);
    for (var i = 0.0; i < steps; i += 1.0) {
        way = golden * way;
        let part = i / (steps - 1.0);
        let out = mix(sqrt(part), part * part, inward) * far;
        let four = kino_four(look, way * out);
        // What is so far beside that the light is seen past it does not count.
        let least = max(four.least, (out - 1.5) / look.soft);
        let between = select(vec4f(0.0), vec4f(1.0), four.nearer > vec4f(least));
        sum += dot(between, four.nearer);
        count += dot(between, vec4f(1.0));
    }
    let edge = clamp(sum / max(count, 1.0) * look.soft, look.least, look.most);
    var light = 0.0;
    let all = select(select(16.0, 8.0, edge < 3.0), 0.0, count == 0.0);
    for (var i = 0.5; i < all; i += 1.0) {
        way = golden * way;
        let four = kino_four(look, way * sqrt(i / all) * edge);
        light += dot(four.part, select(vec4f(1.0), vec4f(0.0), four.nearer > vec4f(four.least)));
    }
    return select(light / all, 1.0, count == 0.0);
}

// A sun sees all in the same direction. `wide` is how wide an edge gets for each metre, and how
// many points at most.
fn kino_from_sun(slice: kino_Slice, here: vec3f, faces: vec3f, wide: vec2f) -> kino_Look {
    let place = vec4f(here, 1.0);
    let part = slice.ends.z / slice.ends.w;
    let over = -vec2f(dot(faces, slice.x.xyz), dot(faces, slice.y.xyz)) * part * part;
    return kino_Look(
        i32(slice.tile.x), slice.tile.yz, vec2f(slice.tile.w - 1.0),
        vec3f(dot(slice.x, place), dot(slice.y, place), dot(slice.z, place)),
        kino_steep(over, dot(faces, slice.z.xyz), part), part, slice.ends.w * wide.x / slice.ends.z,
        1.5, wide.y,
    );
}

// A lamp sees from one place. What is kept is `near / distance`, like in any picture, and on a
// plane that changes evenly from point to point.
fn kino_from_lamp(slice: kino_Slice, here: vec3f, faces: vec3f) -> kino_Look {
    let place = vec4f(here, 1.0);
    let at = vec3f(dot(slice.x, place), dot(slice.y, place), dot(slice.z, place));
    let n = vec3f(dot(faces, slice.x.xyz), dot(faces, slice.y.xyz), dot(faces, slice.z.xyz));
    let away = max(-at.z, 1e-6);
    let near = slice.ends.x;
    let scale = slice.ends.y;
    let part = near / away / scale;
    return kino_Look(
        i32(slice.tile.x), slice.tile.yz, vec2f(slice.tile.w - 1.0),
        vec3f(0.5 * slice.tile.w + vec2f(at.x, -at.y) / away * scale, near / away),
        kino_steep(vec2f(n.x, -n.y) * near / scale, dot(n, at), part), part,
        slice.ends.z / near * scale, slice.ends.w, slice.tile.w / 8.0 - 1.5,
    );
}

// Without any, what draws knows it from the start. Even to find out at each point would cost as
// much as all of the light does where there is no graphics card.
override kino_has_shadows = true;

// How much of a light is seen from a place, where that matters.
//
// All of it stands in one loop. What draws without a graphics card only leaves out what is in a
// loop: whatever an `if` is around it calculates as well.
fn kino_shadow(lamp: kino_Lamp, here: vec3f, faces: vec3f, turn: vec2f) -> f32 {
    var left = 1.0;
    var light = 0.0;
    var at = u32(lamp.shadow.x);
    let last = at + 2u * u32(lamp.shadow.y) - 2u;
    let is_sun = lamp.at.w < 0.0;
    while left > 0.0 {
        var over = 0.0;
        if is_sun {
            while left == 1.0 && at < last && -here.z > kino_lamps[at + 1u].at.x {
                at += 2u;
            }
            let ends = kino_lamps[at + 1u].at;
            if left == 1.0 && at < last {
                over = saturate((-here.z - ends.y) / (ends.x - ends.y));
            }
        } else if lamp.shadow.y == 6.0 {
            // Which of the six ways: along x, y or z of the world, there or back.
            let way = lamp.at.xyz - here;
            let along = way.x * kino_input.right.xyz + way.y * kino_input.up.xyz
                + way.z * kino_input.back.xyz;
            let far = abs(along);
            let axis = select(select(2u, 1u, far.y >= far.z), 0u, far.x >= max(far.y, far.z));
            at += 4u * axis + select(0u, 2u, along[axis] > 0.0);
        }
        let slice = kino_slice(at);
        var look: kino_Look;
        if is_sun {
            look = kino_from_sun(slice, here, faces, lamp.shadow.zw);
        } else {
            look = kino_from_lamp(slice, here, faces);
        }
        // Nothing is there, or it is closer than anything that throws a shadow.
        let is_open = slice.tile.w == 0.0 || (!is_sun && look.middle.z >= 1.0);
        light += left * (1.0 - over) * kino_seen_from(look, turn, is_open);
        left *= over;
        at += 2u;
    }
    return light;
}

// A way that the camera sees, as one in the light from all around.
fn kino_in_sky(v: vec3f) -> vec3f {
    let way = v.x * kino_input.right.xyz + v.y * kino_input.up.xyz + v.z * kino_input.back.xyz;
    let turn = kino_input.around_turn.xy;
    return vec3f(dot(way.xz, turn), way.y, dot(way.zx, vec2f(turn.x, -turn.y)));
}

// Without a fog that light gets lost in, nobody pays for one.
override kino_has_fog = false;
// Where the point is that is lit.
var<private> kino_here: vec3f;

// Nothing goes further than that through a fog that lies on the ground, which is round.
const kino_ROUND = 1e5;

fn kino_upward(v: vec3f) -> f32 {
    return dot(v, vec3f(kino_input.right.y, kino_input.up.y, kino_input.back.y));
}

// How much fog there is on a way from the point.
fn kino_fog_on(way: vec3f, far: f32) -> f32 {
    let high = kino_upward(kino_here) - kino_input.fog.y;
    return kino_before(kino_input.fog, high, kino_upward(way), far);
}

fn kino_left_of(much: f32) -> f32 {
    return max(exp(-much), 1.0 - kino_input.fog.w);
}

// How much of the light from all around comes through to a matte surface, half of which it is that
// fog lies so thick above. For one that faces up that is twice the third exponential integral,
// and for one that faces aside there is no name. Both are within 0.03 of what they stand for.
fn kino_from_above(much: f32) -> f32 {
    return exp(-much * (1.0 + 1.0 / (1.0 + 0.934 * pow(much, 0.67))));
}
fn kino_from_aside(much: f32) -> f32 {
    return exp(-much - 1.161 * pow(much, 0.57));
}
fn kino_left_for_matte(n: vec3f) -> f32 {
    let up = kino_upward(n);
    let high = kino_upward(kino_here) - kino_input.fog.y;
    let ground = max(kino_upward(kino_here) + kino_input.fog_suns.w, 0.0);
    let above = kino_before(kino_input.fog, high, 1.0, kino_ROUND);
    let below = kino_before(kino_input.fog, high, -1.0, ground);
    let left = mix(
        mix(kino_from_aside(below), kino_from_above(below), max(-up, 0.0)),
        mix(kino_from_aside(above), kino_from_above(above), max(up, 0.0)),
        0.5 + 0.5 * up,
    );
    return max(left, 1.0 - kino_input.fog.w);
}

// The same for a mirror that sees most from there. What is below is the ground.
fn kino_left_for_mirror(way: vec3f, n: vec3f, r: f32) -> f32 {
    let up = kino_upward(way);
    let ground = max(kino_upward(kino_here) + kino_input.fog_suns.w, 0.0);
    let far = select(kino_ROUND, min(ground / max(-up, 1e-9), kino_ROUND), up < 0.0);
    return mix(kino_left_of(kino_fog_on(way, far)), kino_left_for_matte(n), r * r);
}

// The light of the fog itself from there, as something sees it that is rough and faces `n`.
fn kino_fog_light(way: vec3f, n: vec3f, r: f32) -> vec3f {
    if kino_input.fog_color.w > 0.0 {
        return kino_input.fog_color.rgb;
    }
    var all = kino_input.around.rgb;
    if kino_has_sky {
        let level = f32(textureNumLevels(kino_mirrors) - 1u);
        let to = kino_dim_sky(kino_in_sky(way));
        all *= textureSampleLevel(kino_mirrors, kino_evenly, to, level).rgb;
    }
    let first = u32(kino_input.fog_suns.x);
    let g = kino_input.fog_ahead.x;
    for (var at = first; at < first + u32(kino_input.fog_suns.y); at++) {
        let sun = kino_lamps[at];
        // What something matte gets of it is known without looking everywhere (Ramamoorthi and
        // Hanrahan, "An efficient representation for irradiance environment maps", 2001).
        let c = dot(n, sun.at.xyz);
        let even = 1.0 + 2.0 * g * c + 1.25 * g * g * (1.5 * c * c - 0.5)
            - 0.046875 * g * g * g * g * (35.0 * c * c * c * c - 30.0 * c * c + 3.0);
        let ahead = mix(kino_ahead(g, dot(way, sun.at.xyz)), even, r * r);
        all += sun.color.rgb * 0.25 * mix(1.0, ahead, kino_input.fog_suns.z);
    }
    return all;
}

// How much more of the light from all around something matte gets that faces `n`. In a fog it is
// all that it gets, and not how much more.
fn kino_evenly_lit(n: vec3f) -> vec3f {
    var light = vec3f(1.0);
    if kino_has_sky {
        light = textureSampleLevel(kino_mattes, kino_evenly, kino_in_sky(n), 0.0).rgb;
    }
    if kino_has_fog {
        let sky = light * kino_input.around.rgb;
        light = mix(kino_fog_light(n, n, 1.0), sky, kino_left_for_matte(n));
    }
    return light * kino_open_matte;
}

// The same for a mirror that is as rough as `r`.
fn kino_mirrored(n: vec3f, v: vec3f, r: f32) -> vec3f {
    // The sharper it is, the less it matters what stands beside (Lagarde and de Rousiers, 2014).
    let more = pow(max(dot(n, v), 1e-4) + kino_open, exp2(-16.0 * r * r - 1.0));
    let is_open = saturate(more - 1.0 + kino_open);
    if !kino_has_sky && !kino_has_fog {
        return vec3f(is_open);
    }
    // A rough one sends most of what comes from closer to where it faces (Lagarde and de
    // Rousiers, "Moving Frostbite to physically based rendering", 2014).
    let a = r * r;
    let way = mix(n, reflect(-v, n), (1.0 - a) * (sqrt(1.0 - a) + a));
    // Two that are there are mixed by how wide they blur, and next to one that does not blur at
    // all by how much of the sky that is.
    let first = min(floor(r * 4.0), 3.0);
    let part = (r * r * 16.0 - first * first) / (2.0 * first + 1.0);
    let level = first + select(part, part * part, first == 0.0);
    var light = vec3f(1.0);
    if kino_has_sky {
        light = textureSampleLevel(kino_mirrors, kino_evenly, kino_in_sky(way), level).rgb;
    }
    if kino_has_fog {
        let from_there = normalize(way);
        let sky = light * kino_input.around.rgb;
        light = mix(kino_fog_light(from_there, n, r), sky, kino_left_for_mirror(from_there, n, r));
        if !kino_has_sky {
            return light * is_open;
        }
    }
    // Nothing comes through the thing itself.
    let open = saturate(1.0 + dot(normalize(way), kino_faces));
    return light * open * open * is_open;
}

// What all lights do with a point. The surface itself faces `faces`, or the other way.
fn kino_lit(is: kino_Ready, here: vec3f, faces: vec3f, at: vec2f) -> vec3f {
    let words = u32(kino_input.around.w);
    let across = vec2u(at * kino_input.cells.xy);
    let deep = clamp(log2(max(-here.z, 1e-9)) * kino_input.cells.z + kino_input.cells.w, 0.0, 23.0);
    let cell = ((u32(deep) * 9u + across.y) * 16u + across.x) * words;
    // The samples of shadows lie another way at each point of the picture, and there always the
    // same one (Jimenez, "Next generation post processing in Call of Duty", 2014).
    let whole = at + kino_input.fog_ahead.yz;
    let angle = 6.2831853 * fract(52.982918 * fract(dot(whole, vec2f(0.06711056, 0.00583715))))
        + kino_input.moved.z;
    let turn = vec2f(cos(angle), sin(angle));
    var all = is.rest;
    for (var word = 0u; word < words; word++) {
        var left = kino_cells[cell + word];
        while left != 0u {
            let lamp = kino_lamps[word * 32u + firstTrailingBit(left)];
            left &= left - 1u;
            let way = kino_way(lamp, here);
            if way.w > 0.0 {
                var sent = kino_from(is, way.xyz) * lamp.color.rgb * way.w;
                if kino_has_fog {
                    let is_sun = lamp.at.w < 0.0;
                    let far = select(distance(lamp.at.xyz, here), kino_ROUND, is_sun);
                    let much = kino_fog_on(way.xyz, far);
                    let left = kino_left_of(much);
                    sent *= left;
                    // What a sun loses is in the light of the fog. Of a lamp a part goes on nearly
                    // as before, and comes from all around.
                    let straight = max(kino_input.fog_ahead.x, 0.0) * kino_input.fog_suns.z;
                    let lost = kino_left_of(much * (1.0 - straight)) - left;
                    if !is_sun && lost > 0.0 {
                        all += kino_even(is) * lamp.color.rgb * way.w * 0.25 * lost;
                    }
                }
                if kino_has_shadows && lamp.shadow.y > 0.0 && dot(sent, vec3f(1.0)) != 0.0 {
                    sent *= kino_shadow(lamp, here, faces, turn);
                }
                all += sent;
            }
        }
    }
    return all;
}

// What the surface is like at a point.
fn kino_surface(in: kino_Corner, which: u32) -> Surface {
    let takes = vec2u(which >> 4u, which & 15u);
    let own = kino_own(kino_Row(in.base, in.below, in.coat, in.glow), normalize(in.normal));
    return surface(Point(in.place, own.normal), kino_pictured(own, takes, in.place, in.uv));
}

@fragment
fn kino_point(in: kino_Corner, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    return kino_colored(in, front, kino_surface(in, in.takes.x));
}

// The same for what can have holes. A card draws all others faster without any `discard`.
@fragment
fn kino_point_or_hole(in: kino_Corner, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let is = kino_surface(in, in.takes.x);
    if is.opacity < 0.5 {
        discard;
    }
    return kino_colored(in, front, is);
}

fn kino_colored(in: kino_Corner, front: bool, is_there: Surface) -> vec4f {
    let faces = cross(dpdx(in.here), dpdy(in.here));
    var s = is_there;
    s.emission /= kino_input.lens.w;

    let turned = in.normal_x * s.normal.x + in.normal_y * s.normal.y + in.normal_z * s.normal.z;
    // On a very flat thing this can be so short that its square is zero.
    let largest = max(abs(turned.x), max(abs(turned.y), abs(turned.z)));
    let normal = normalize(turned / largest);
    let is_flat = kino_input.lens.z == 0.0;
    // Of a flat shape the faces from behind are there as well. See `Back` in `meshes.rs`.
    let is_behind = dot(in.normal, in.normal) > 2.0;
    let own = normalize(in.normal);
    kino_faces = select(-own, own, front != is_behind);

    // Where the surface bends so much that a light would only flash up in one point here and
    // there, it is as rough as the ways it faces within a point (Tokuyoshi and Kaplanyan,
    // "Improved geometric specular antialiasing", 2019).
    let over = dpdx(normal);
    let down = dpdy(normal);
    let bent = min(0.31830989 * (dot(over, over) + dot(down, down)), 0.18);
    s.roughness = sqrt(sqrt(saturate(pow(s.roughness, 4.0) + bent)));
    s.coat_roughness = sqrt(sqrt(saturate(pow(s.coat_roughness, 4.0) + bent)));

    let last = textureDimensions(kino_openness) - 1u;
    kino_open = textureLoad(kino_openness, min(vec2u(in.position.xy), last), 0).r;
    let color = s.base_color;
    let once = (kino_open * (2.0404 * color - 0.3324) - 4.7951 * color + 0.6417) * kino_open;
    let again = (once + 2.7552 * color + 0.6903) * kino_open;
    kino_open_matte = clamp(again, vec3f(kino_open), vec3f(1.0));
    kino_here = in.here;
    // The way to the camera comes from where the point is in the picture. What is drawn of a place
    // can lie a little beside it, above all on a ground without end when a processor draws, and a
    // light in it would swing from side to side.
    let half = in.position.xy * kino_input.around_turn.zw;
    let at = vec2f(half.x - 1.0, 1.0 - half.y);
    let toward = vec3f((kino_input.moved.xy - at) / kino_input.lens.xy, 1.0);
    let ready = kino_ready(
        s, select(-normal, normal, front != is_behind),
        normalize(select(toward, vec3f(0.0, 0.0, 1.0), is_flat)),
        select(kino_input.around.rgb, vec3f(1.0), kino_has_fog),
        in.position.xy,
    );
    let light = kino_lit(ready, in.here, faces, in.position.xy);
    // As much as a picture of 16 bit floats can hold.
    return vec4f(min(light, vec3f(65504.0)), 1.0);
}

// Which thing is seen at a point.
@fragment
fn kino_number(in: kino_Corner) -> @location(0) u32 {
    return in.takes.z;
}

// The same for what can have holes.
@fragment
fn kino_number_or_hole(in: kino_Corner) -> @location(0) u32 {
    if kino_surface(in, in.takes.y).opacity < 0.5 {
        discard;
    }
    return in.takes.z;
}

// And when only the depth counts.
@fragment
fn kino_nothing_or_hole(in: kino_Corner) {
    if kino_surface(in, in.takes.y).opacity < 0.5 {
        discard;
    }
}
