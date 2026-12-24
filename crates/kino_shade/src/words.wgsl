// What a paint gets, and what it gives back. There is nothing about light here.

// A place on a thing, in its own space: metres, and the way the surface faces.
struct Point {
    place: vec3f,
    normal: vec3f,
}

// What the surface is like. Fields are only ever added, so change a copy and never list them all.
struct Surface {
    base_color: vec3f,
    metalness: f32,
    roughness: f32,
    diffuse_roughness: f32,
    specular_weight: f32,
    ior: f32,
    coat_weight: f32,
    coat_roughness: f32,
    coat_ior: f32,
    coat_darkening: f32,
    // In cd/m².
    emission: vec3f,
    opacity: f32,
    normal: vec3f,
}
