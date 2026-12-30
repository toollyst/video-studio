// How much fog lies on a way, for whoever draws it and for what is lit through it. A fog is four
// numbers: which part of the light gets lost on each metre, how high above the camera that begins
// to be less, 1 over how much higher it is only 1/e of that, and one that means something else to
// each of them.

// (1 - exp(-x)) / x, also where hardly anything of that is left. `x` is never below 0.
fn kino_mean(x: f32) -> f32 {
    return select((1.0 - exp(-x)) / x, 1.0 - x * (0.5 - x * (1.0 / 6.0 - x / 24.0)), x < 0.1);
}

// How much lies on the first `far` metres of a way that goes up by `up` on each, from a place
// that is so much higher than where it begins to be less (Quilez, "Better fog", 2010). It is the
// same from both ends, and from the lower one nothing gets large.
fn kino_before(fog: vec4f, high: f32, up: f32, far: f32) -> f32 {
    let rise = abs(up) * far;
    let low = min(high, high + up * far);
    // All that is below that is as thick as it gets.
    let below = min(max(-low, 0.0), rise);
    let part = select(below / rise, select(0.0, 1.0, low < 0.0), rise == 0.0);
    let above = exp(-max(low, 0.0) * fog.z) * kino_mean((rise - below) * fog.z);
    return fog.x * far * (part + (1.0 - part) * above);
}

// How much more than evenly the light of a sun goes a way with this cosine to it, where `g` is how
// straight it goes on: from -1 to 1, without these two (Henyey and Greenstein, 1941).
fn kino_ahead(g: f32, along: f32) -> f32 {
    let on = 1.0 + g * g - 2.0 * g * along;
    return (1.0 - g * g) / (on * sqrt(on));
}

// The way to look for the sky there, as something very rough mirrors it. Below the horizon it is
// the same.
fn kino_dim_sky(way: vec3f) -> vec3f {
    return normalize(vec3f(way.x, max(way.y, 0.0) + 0.35, way.z));
}
