// What stands for a surface until its shader is ready.
fn kino_light(
    s: Surface, n: vec3f, v: vec3f, toward_sun: vec3f, sun: vec3f, around: vec3f, at: vec2f,
) -> vec3f {
    return s.base_color * (sun * max(dot(n, toward_sun), 0.0) + around);
}
