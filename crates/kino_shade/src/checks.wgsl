// What stands for a surface whose shader is wrong: squares of 16 points, in no light.
struct kino_Ready {
    rest: vec3f,
}

fn kino_ready(s: Surface, n: vec3f, v: vec3f, around: vec3f, at: vec2f) -> kino_Ready {
    let square = vec2u(at) / 16u;
    return kino_Ready(vec3f(select(0.2, 0.4, (square.x + square.y) % 2u == 0u)));
}

fn kino_even(is: kino_Ready) -> vec3f {
    return vec3f(0.0);
}

fn kino_from(is: kino_Ready, toward: vec3f) -> vec3f {
    return vec3f(0.0);
}
