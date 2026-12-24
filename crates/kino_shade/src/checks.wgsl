// What stands for a surface whose shader is wrong: squares of 16 points, in no light.
fn kino_light(
    s: Surface, n: vec3f, v: vec3f, toward_sun: vec3f, sun: vec3f, around: vec3f, at: vec2f,
) -> vec3f {
    let square = vec2u(at) / 16u;
    return vec3f(select(0.2, 0.4, (square.x + square.y) % 2u == 0u));
}
