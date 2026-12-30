// Finds what is behind other things, so that nobody has to draw it.

struct Input {
    // How many points the picture has, and how many tiles of 8 by 8 of them.
    size: vec2u,
    tiles: vec2u,
    things: u32,
    // For each 32 things one bit each, whether they are seen. Then how many are before those.
    words: u32,
    runs: u32,
}

struct Thing {
    // The first and the last point where it can be, side by side: 16 bits each.
    across: u32,
    down: u32,
    // How deep the nearest part of it can be.
    near: f32,
    row: u32,
    // The first of those that are drawn together with it.
    first: u32,
}

struct Run {
    // What the card wants to know for drawing it.
    corners: u32,
    count: u32,
    first_corner: u32,
    base: u32,
    first: u32,
    // From where to where they stand, and how many triangles each one has.
    start: u32,
    end: u32,
    triangles: u32,
}

override SAMPLES = 1u;

@group(0) @binding(0) var<uniform> input: Input;
@group(0) @binding(1) var depth: texture_depth_2d;
// For tiles of 8, 32 and 128 points the furthest place that is seen there. More is further.
@group(0) @binding(2) var<storage, read_write> tiles: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read> things: array<Thing>;
@group(0) @binding(4) var<storage, read_write> seen: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> rows: array<u32>;
@group(0) @binding(6) var<storage, read_write> runs: array<Run>;
// How many are hidden, and how many triangles they have.
@group(0) @binding(7) var<storage, read_write> said: array<atomic<u32>, 2>;

// Where this tile is in the list of all, when its side is `8 << 2 * level`.
fn place(tile: vec2u, level: u32) -> u32 {
    var start = 0u;
    for (var i = 0u; i < level; i++) {
        let all = (input.tiles + (1u << (2 * i)) - 1) >> vec2u(2 * i);
        start += all.x * all.y;
    }
    let wide = (input.tiles.x + (1u << (2 * level)) - 1) >> (2 * level);
    return start + tile.y * wide + tile.x;
}

@compute @workgroup_size(8, 8)
fn shrink(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= input.tiles) {
        return;
    }
    let start = id.xy * 8;
    let end = min(start + 8, input.size);
    var far = 1.0;
    for (var y = start.y; y < end.y; y++) {
        for (var x = start.x; x < end.x; x++) {
            for (var i = 0u; i < SAMPLES; i++) {
                far = min(far, textureLoad(depth, vec2u(x, y), i));
            }
        }
    }
    let further = ~bitcast<u32>(max(far, 0.0));
    for (var level = 0u; level < 3; level++) {
        atomicMax(&tiles[place(id.xy >> vec2u(2 * level), level)], further);
    }
}

@compute @workgroup_size(64)
fn look(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= input.things {
        return;
    }
    let thing = things[id.x];
    let first = vec2u(thing.across & 0xffff, thing.down & 0xffff);
    let last = vec2u(thing.across >> 16, thing.down >> 16);
    let wide = max(last.x - first.x, last.y - first.y);
    var level = 0u;
    while level < 2 && wide > (32u << (2 * level)) {
        level++;
    }
    let begin = first >> vec2u(3 + 2 * level);
    let end = last >> vec2u(3 + 2 * level);
    var further = 0u;
    for (var y = begin.y; y <= end.y; y++) {
        for (var x = begin.x; x <= end.x; x++) {
            further = max(further, atomicLoad(&tiles[place(vec2u(x, y), level)]));
        }
    }
    // The card may count a little otherwise when it draws.
    if thing.near * 1.0001 + 0.000001 >= bitcast<f32>(~further) {
        atomicOr(&seen[id.x / 32], 1u << (id.x % 32));
    }
}

@compute @workgroup_size(1)
fn count() {
    var all = 0u;
    for (var i = 0u; i < input.words; i++) {
        atomicStore(&seen[input.words + i], all);
        all += countOneBits(atomicLoad(&seen[i]));
    }
    atomicStore(&seen[2 * input.words], all);
}

// How many of those before this one are seen.
fn before(at: u32) -> u32 {
    let word = at / 32;
    let bits = atomicLoad(&seen[word]) & ((1u << (at % 32)) - 1);
    return atomicLoad(&seen[input.words + word]) + countOneBits(bits);
}

// They stay in their order: of two that are as near the same one has to win.
@compute @workgroup_size(64)
fn gather(@builtin(global_invocation_id) id: vec3u) {
    let at = id.x;
    if at < input.things && ((atomicLoad(&seen[at / 32]) >> (at % 32)) & 1) == 1 {
        let thing = things[at];
        rows[thing.first + before(at) - before(thing.first)] = thing.row;
    }
}

@compute @workgroup_size(64)
fn say(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= input.runs {
        return;
    }
    let run = runs[id.x];
    let there = before(run.end) - before(run.start);
    runs[id.x].count = there;
    let gone = run.end - run.start - there;
    atomicAdd(&said[0], gone);
    atomicAdd(&said[1], gone * run.triangles);
}
