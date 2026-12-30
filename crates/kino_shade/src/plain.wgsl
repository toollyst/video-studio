// What stands for a surface until its shader is ready.
struct kino_Ready {
    n: vec3f,
    color: vec3f,
    rest: vec3f,
}

fn kino_ready(s: Surface, n: vec3f, v: vec3f, around: vec3f, at: vec2f) -> kino_Ready {
    return kino_Ready(n, s.base_color, s.base_color * around * kino_evenly_lit(n));
}

fn kino_even(is: kino_Ready) -> vec3f {
    return is.color;
}

fn kino_from(is: kino_Ready, toward: vec3f) -> vec3f {
    return is.color * max(dot(is.n, toward), 0.0);
}
