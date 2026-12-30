//! What stands between the lights and what a camera sees.
//!
//! The distance from the camera is cut into parts, each so many times as far away as the one
//! before, and the light of a sun is looked at once for each part in which something is. Where the
//! parts begin depends on the lens and on nothing else, and what is looked at only moves by whole
//! points of its picture (Valient, "Stable cascaded shadow maps", 2008). So no edge of a shadow
//! moves when the camera does, or something else.
//!
//! What a lamp sees is a picture like that of a camera, or six of them, each in a part of the same
//! sort of pictures. The more of the picture it lights, the larger that is. They are turned like
//! the world, or like the lamp, so they do not move with the camera either.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use kino_frame::{Camera, Lamp, Light, MeshKey, PaintKey};
use kino_gpu::{Gpu, wgpu};
use kino_math::{cross, dot, length, log2, pow, sqrt, subtract, unit};

use crate::lamps::{self, faint};
use crate::paints::{Draws, Looks, Paints};
use crate::rows::{List, Ready};
use crate::scene_pass::{Axes, bytes, seen_from};
use crate::{Meshes, Pictures};

/// The last part of a slice, where it goes over into the next one.
const BAND: f64 = 0.85;
/// How wide at most the edge of a shadow is, in points of its picture. As much is around a slice.
const EDGE: f64 = 32.0;
/// All pictures of one size that are kept have at most so many bytes, unless that is one alone.
const ROOM: u64 = 256 << 20;
/// How many pictures the card can have in a row.
const MOST: usize = 256;
/// Nobody looks at a point that is nearer than this part of what it belongs to.
const INSIDE: f64 = 1.0 / 500.0;
/// What is nearer to a lamp than this, or inside of what shines, throws no shadow in its light.
const NEAR: f64 = 0.05;
/// What lamps see has at most so many bytes, unless one picture has more.
const LAMPS: u64 = 128 << 20;
/// How large at most the picture of a lamp that shines one way is, and of one that shines all
/// around each of six. And the least that one can be.
const LARGEST: [f64; 2] = [2048.0, 1024.0];
const SMALL: f64 = 64.0;
const SMALLEST: f64 = 16.0;
/// What of a picture from its middle to its edge is what a lamp looks at. The rest is around it, so
/// that edges of shadows can be as wide there as elsewhere.
const USED: f64 = 0.75;
/// Where a lamp makes white as bright as this, somebody looks at the shadows.
const BRIGHT: f64 = 0.05;
/// How wide the edge of a shadow is at least to each side, in points.
const LEAST: f64 = 1.5;
/// The tangent of how much of the sky a sun takes up, from its middle to its edge.
const SUN: f64 = 0.004_625;

/// What a sun sees of a part of what the camera sees, or what a lamp sees one way.
pub(crate) struct Slice {
    /// What the shader needs to draw it, like the first of its inputs.
    input: [f32; 16],
    /// The axes of the light in the world, and how far to move each place along them.
    turn: [[f32; 4]; 3],
    /// What the shader needs to look it up.
    pub(crate) rows: [[f32; 16]; 2],
    /// Which picture, where in it, and how large. That is 0 when nobody looks there.
    tile: [u32; 4],
    /// What throws a shadow into it, by where it is in the list.
    casters: Vec<usize>,
}

/// All slices for one picture.
#[derive(Default)]
pub(crate) struct Plan {
    pub(crate) slices: Vec<Slice>,
    /// For each light the first of its slices, and how many it has.
    pub(crate) of: Vec<[usize; 2]>,
    /// How many points each picture has across and down, and how many there are.
    size: u32,
    layers: usize,
    /// How many lights would need more pictures than there can be.
    pub(crate) left_out: u32,
}

impl Plan {
    pub(crate) fn has_shadows(&self) -> bool {
        self.layers > 0
    }
}

/// Through what all of it is seen. The lens is as in the shader.
pub(crate) struct Seen<'a> {
    pub(crate) axes: &'a Axes,
    pub(crate) camera: &'a Camera,
    pub(crate) lens: [f32; 3],
    pub(crate) size: [u32; 2],
    /// The light that is white.
    pub(crate) white: f64,
}

/// The corners of the box around a thing. Those of a side that differ in one bit are beside each
/// other.
type Corners = [[f64; 3]; 8];
const SIDES: [[usize; 4]; 6] = [
    [0, 2, 6, 4],
    [1, 3, 7, 5],
    [0, 1, 5, 4],
    [2, 3, 7, 6],
    [0, 1, 3, 2],
    [4, 5, 7, 6],
];

/// The least and the most of the last number in the part of a box that is on the right side of all
/// planes: where `dot(xyz, place) + w` is not below 0.
fn within(corners: &Corners, planes: &[[f64; 4]]) -> Option<[f64; 2]> {
    let far = |plane: &[f64; 4], at: [f64; 3]| dot([plane[0], plane[1], plane[2]], at) + plane[3];
    let mut cuts = Vec::new();
    for plane in planes {
        let out = corners.iter().filter(|at| far(plane, **at) < 0.0).count();
        match out {
            0 => {}
            8 => return None,
            _ => cuts.push(plane),
        }
    }
    let ends = |all: &mut dyn Iterator<Item = [f64; 3]>| {
        all.fold(None, |ends: Option<[f64; 2]>, [.., z]| {
            let [least, most] = ends.unwrap_or([z, z]);
            Some([least.min(z), most.max(z)])
        })
    };
    if cuts.is_empty() {
        return ends(&mut corners.iter().copied());
    }
    let mut left = Vec::new();
    for side in SIDES {
        let mut shape: Vec<_> = side.iter().map(|at| corners[*at]).collect();
        for plane in &cuts {
            let mut next = Vec::new();
            for (at, here) in shape.iter().enumerate() {
                let there = shape[(at + 1) % shape.len()];
                let (a, b) = (far(plane, *here), far(plane, there));
                if a >= 0.0 {
                    next.push(*here);
                }
                if (a < 0.0) != (b < 0.0) {
                    let part = a / (a - b);
                    next.push([0, 1, 2].map(|i| here[i] + (there[i] - here[i]) * part));
                }
            }
            shape = next;
        }
        left.extend(shape);
    }
    ends(&mut left.into_iter())
}

/// The box around a thing, as the camera sees it.
fn corners(one: &Ready, seen: &Seen<'_>, meshes: &Meshes, pushes: bool) -> Option<Corners> {
    let [least, most] = meshes.get(one.mesh)??.ends.map(|end| end.map(f64::from));
    let [at, x, y, z] = one.seen(seen.camera.place.at, seen.axes);
    let [at, x, y, z] = [at, x, y, z].map(|row| row.map(f64::from));
    // Nobody knows how far a paint pushes a surface.
    let more = match pushes {
        true => sqrt([0, 1, 2].map(|i| (most[i] - least[i]).powi(2)).iter().sum()) / 4.0,
        false => 0.0,
    };
    let end = |bit: usize, i: usize| match bit {
        0 => least[i] - more,
        _ => most[i] + more,
    };
    Some([0, 1, 2, 3, 4, 5, 6, 7].map(|at_corner: usize| {
        let [a, b, c] = [0, 1, 2].map(|i| end(at_corner >> i & 1, i));
        [0, 1, 2].map(|i| at[i] + x[i] * a + y[i] * b + z[i] * c)
    }))
}

/// The axes of a light that comes from there: to its right, up and back.
fn axes_of(toward: [f32; 3]) -> Option<Axes> {
    let back = unit(toward.map(f64::from))?;
    let up = match back[1].abs() < 0.99 {
        true => [0.0, 1.0, 0.0],
        false => [0.0, 0.0, 1.0],
    };
    let right = unit(cross(up, back))?;
    Some([right, cross(back, right), back])
}

/// What of all things matters for shadows.
struct Things<'a> {
    ready: &'a List,
    boxes: Vec<Option<Corners>>,
    /// Those that the camera sees, and how far away the nearest and the farthest of each is.
    seen: Vec<(usize, [f64; 2])>,
}

/// Which slices there are, and what is in each.
pub(crate) fn plan(
    lights: &[Light],
    seen: &Seen<'_>,
    ready: &List,
    meshes: &Meshes,
    paints: &Paints,
) -> Plan {
    let mut plan = Plan {
        of: vec![[0; 2]; lights.len()],
        ..Plan::default()
    };
    let suns = lights.iter().enumerate().filter_map(|(at, light)| {
        let Light::Sun {
            toward,
            shadows: true,
            lux,
            ..
        } = light
        else {
            return None;
        };
        (lux.is_finite() && *lux > 0.0).then(|| Some((at, axes_of(*toward)?)))?
    });
    let suns: Vec<_> = suns.collect();
    let lamps = lights.iter().enumerate().filter_map(|(at, light)| {
        let Light::Lamp(lamp) = light else {
            return None;
        };
        lamp.shadows.then_some((at, lamp))
    });
    let lamps: Vec<_> = lamps.collect();
    if (suns.is_empty() && lamps.is_empty()) || !ready.iter().any(|one| one.shadow) {
        return plan;
    }

    let [sx, sy, near] = seen.lens.map(f64::from);
    let planes = [
        [-sx, 0.0, -1.0, 0.0],
        [sx, 0.0, -1.0, 0.0],
        [0.0, -sy, -1.0, 0.0],
        [0.0, sy, -1.0, 0.0],
        [0.0, 0.0, -1.0, -near],
    ];
    let mut pushing: Option<(PaintKey, bool)> = None;
    let boxes = ready.iter().map(|one| {
        let pushes = match pushing {
            Some((paint, is)) if paint == one.paint => is,
            _ => paints.does(one.paint)[0],
        };
        pushing = Some((one.paint, pushes));
        corners(one, seen, meshes, pushes)
    });
    let boxes: Vec<Option<Corners>> = boxes.collect();
    let there = boxes.iter().enumerate().filter_map(|(at, corners)| {
        let [farthest, nearest] = within(corners.as_ref()?, &planes)?;
        Some((at, [-nearest, -farthest]))
    });
    let things = Things {
        seen: there.collect(),
        ready,
        boxes,
    };

    // At least as many points as the picture has.
    let wide = seen.size[0].max(seen.size[1]);
    plan.size = wide.next_power_of_two().clamp(256, 4096);
    add_suns(&mut plan, &suns, seen, &things);
    add_lamps(&mut plan, &lamps, seen, &things, faint(lights));
    plan
}

fn add_suns(plan: &mut Plan, suns: &[(usize, Axes)], seen: &Seen<'_>, things: &Things<'_>) {
    let [sx, sy, near] = seen.lens.map(f64::from);
    // The longer the lens, the less there is to see from the side of each slice.
    let times = (1.0 + 4.3 / sx).clamp(1.5, 3.0);
    let step = log2(times);
    let slice_at = |far: f64| (log2(far) / step).floor().clamp(-64.0, 63.0) as i32;
    let mut used = 0_u128;
    for (at, [nearest, farthest]) in &things.seen {
        let Some(corners) = &things.boxes[*at] else {
            continue;
        };
        let size = [0, 1, 2].map(|i| (corners[7][i] - corners[0][i]).powi(2));
        let inside = [0, 1, 2].iter().all(|i| {
            let all = corners.map(|at| at[*i]);
            all.iter().any(|x| *x <= 0.0) && all.iter().any(|x| *x >= 0.0)
        });
        let least = sqrt(size.iter().sum()) * INSIDE;
        let first = if inside { least } else { *nearest };
        let from = slice_at(first.max(least).max(near));
        let to = slice_at(farthest.max(near) / BAND).max(from);
        for k in from..=to {
            used |= 1 << (k + 64);
        }
    }
    let used: Vec<i32> = (-64..64).filter(|k| used >> (k + 64) & 1 == 1).collect();
    let count = suns.len().min(MOST / used.len().max(1));
    plan.left_out = (suns.len() - count) as u32;
    let layers = count * used.len();
    if layers == 0 {
        return;
    }
    plan.layers = layers;
    while plan.size > 256 && u64::from(plan.size).pow(2) * 4 * layers as u64 > ROOM {
        plan.size /= 2;
    }
    let half = f64::from(plan.size) / 2.0;

    for (light, axes) in suns.iter().take(count) {
        plan.of[*light] = [plan.slices.len(), used.len()];
        let turn = axes.map(|axis| seen_from(seen.axes, axis).map(f64::from));
        let casters = things.boxes.iter().enumerate();
        let casters = casters.filter(|(at, _)| things.ready.get(*at).shadow);
        let casters = casters.filter_map(|(at, corners)| {
            let corners = corners.as_ref()?;
            let turned = corners.map(|at| turn.map(|row| dot(row, at)));
            let ends = [0, 1, 2].map(|i| {
                let all = turned.map(|at| at[i]);
                [
                    all.into_iter().fold(f64::MAX, f64::min),
                    all.into_iter().fold(f64::MIN, f64::max),
                ]
            });
            Some((at, turned, ends))
        });
        let casters: Vec<_> = casters.collect();
        for k in &used {
            let [from, to] = [*k, *k + 1].map(|k| pow(times, f64::from(k)));
            // The smallest ball around what is seen there.
            let begin = from * BAND;
            let wide = 1.0 / (sx * sx) + 1.0 / (sy * sy);
            let middle = ((begin + to) / 2.0 * (1.0 + wide)).min(to);
            let radius = sqrt((to - middle).powi(2) + wide * to * to);
            let point = radius / (half - EDGE - 3.0);

            // Its middle as the light sees it, in whole points from the middle of the world.
            let here = axes.map(|axis| dot(axis, seen.camera.place.at));
            let ahead = turn.map(|row| -row[2] * middle);
            let whole = |i: usize| ((here[i] + ahead[i]) / point).floor() * point - here[i];
            let middle = [whole(0), whole(1), ahead[2]];

            let reach = half * point;
            let column = [
                [1.0, 0.0, 0.0, reach - middle[0]],
                [-1.0, 0.0, 0.0, reach + middle[0]],
                [0.0, 1.0, 0.0, reach - middle[1]],
                [0.0, -1.0, 0.0, reach + middle[1]],
            ];
            let last = middle[2] - radius - point;
            let mut first = middle[2] + radius + point;
            let mut within_it = Vec::new();
            for (at, corners, [x, y, z]) in &casters {
                let beside = |[least, most]: &[f64; 2], middle: f64| {
                    *least > middle + reach || *most < middle - reach
                };
                if beside(x, middle[0]) || beside(y, middle[1]) || z[1] < last {
                    continue;
                }
                let mut top = z[1];
                if top > first {
                    // Something large leans far out of what is looked at.
                    let Some([_, most]) = within(corners, &column) else {
                        continue;
                    };
                    top = most + point;
                }
                first = first.max(top);
                within_it.push(*at);
            }
            let deep = first - last;
            // Nothing is behind the last one.
            let end = if Some(k) == used.last() { 1e30 } else { to };
            let layer = plan.slices.len() as u32;
            let tile = [layer, 0, 0, plan.size];
            let looked_up = [
                row(turn[0], 1.0 / point, half - middle[0] / point),
                row(turn[1], -1.0 / point, half + middle[1] / point),
                row(turn[2], 1.0 / deep, -last / deep),
                tile.map(|x| x as f32),
            ];
            let ends = [end, to * BAND, point, deep].map(|x| x as f32);
            let scale = (1.0 / reach) as f32;
            let ahead = ((middle[2] - last) / deep) as f32;
            plan.slices.push(Slice {
                input: flat([
                    [scale, scale, 0.0, 1.0],
                    [0.0, 0.0, (1.0 / deep) as f32, ahead],
                    [0.0; 4],
                    [0.0; 4],
                ]),
                turn: [0, 1, 2].map(|i| row(axes[i], 1.0, -middle[i])),
                rows: [flat(looked_up), flat([ends, [0.0; 4], [0.0; 4], [0.0; 4]])],
                tile,
                casters: within_it,
            });
        }
    }
}

fn row(turn: [f64; 3], by: f64, more: f64) -> [f32; 4] {
    let [x, y, z] = turn.map(|x| (x * by) as f32);
    [x, y, z, more as f32]
}

/// One way in which a lamp looks, before it is known where that is drawn.
struct Look {
    /// Its axes, the same as the camera sees them, and where that sees the lamp.
    axes: Axes,
    turn: [[f64; 3]; 3],
    at: [f64; 3],
    /// The tangent of the angle from the middle to the edge of what it looks at.
    half: f64,
    near: f64,
    radius: f64,
    /// How large its picture should be, and is, in points.
    wanted: f64,
    size: u32,
    casters: Vec<usize>,
}

fn add_lamps(
    plan: &mut Plan,
    lamps: &[(usize, &Lamp)],
    seen: &Seen<'_>,
    things: &Things<'_>,
    faint: f64,
) {
    let ball = |corners: &Corners| {
        let middle = [0, 1, 2].map(|i| (corners[0][i] + corners[7][i]) / 2.0);
        (middle, length(subtract(corners[7], middle)))
    };
    let balls: Vec<_> = things
        .boxes
        .iter()
        .map(|corners| corners.as_ref().map(ball))
        .collect();
    let mut looks: Vec<Look> = Vec::new();
    let first = plan.slices.len();
    for (light, lamp) in lamps {
        let Some((most, reach)) = lamps::reach(lamp, seen.white, faint) else {
            continue;
        };
        let at = subtract(lamp.at, seen.camera.place.at);
        let at = seen_from(seen.axes, at).map(f64::from);
        if most <= 0.0 || !at.iter().all(|x| x.is_finite()) {
            continue;
        }
        let close = |at_thing: usize| {
            let (middle, radius) = balls[at_thing]?;
            (length(subtract(middle, at)) < radius + reach).then_some(at_thing)
        };
        let lit: Vec<_> = things
            .seen
            .iter()
            .filter_map(|(at, _)| close(*at))
            .collect();
        if lit.is_empty() {
            continue;
        }
        let casters = (0..things.ready.len()).filter(|at| things.ready.get(*at).shadow);
        let casters: Vec<_> = casters.filter_map(close).collect();

        // One picture as wide as the cone, or six when that is too wide for one.
        let cone = lamp.cone.map(|cone| (cone, f64::from(cone.cos[1])));
        let cone = cone.filter(|(_, cos)| *cos >= 0.5).and_then(|(cone, cos)| {
            let axes = axes_of(cone.toward.map(|x| -x))?;
            Some((axes, sqrt((1.0 - cos * cos).max(1e-8)) / cos))
        });
        let half = cone.map_or(1.0, |(_, half)| half);
        let ways: Vec<Axes> = match cone {
            Some((axes, _)) => vec![axes],
            None => {
                let ways = [0, 1, 2, 3, 4, 5].map(|way: usize| {
                    let mut back = [0.0; 3];
                    back[way / 2] = if way.is_multiple_of(2) { -1.0 } else { 1.0 };
                    axes_of(back)
                });
                ways.into_iter().flatten().collect()
            }
        };
        // Its picture has about as many points as what it lights has in the picture of the
        // camera.
        let bright = sqrt(most / BRIGHT).min(reach);
        let points = f64::from(seen.lens[0]) * f64::from(seen.size[0]);
        let wanted = points * half / USED * bright / length(at).max(bright);
        let largest = LARGEST[usize::from(cone.is_none())];
        let wanted = wanted.clamp(SMALL, largest.min(f64::from(plan.size)));

        plan.of[*light] = [first + looks.len(), ways.len()];
        for axes in ways {
            let turn = axes.map(|axis| seen_from(seen.axes, axis).map(f64::from));
            let wide = half / USED;
            let sides = [
                [1.0, 0.0, -wide, 0.0],
                [-1.0, 0.0, -wide, 0.0],
                [0.0, 1.0, -wide, 0.0],
                [0.0, -1.0, -wide, 0.0],
            ];
            // How far away from the lamp it begins, if it is there at all. For what is small and
            // far from the lamp a ball around it is good enough, and that is most.
            let beside = 1.0 / sqrt(1.0 + wide * wide);
            let begins = |thing: usize| {
                let (middle, radius) = balls[thing]?;
                let from = subtract(middle, at);
                let [x, y, z] = turn.map(|axis| dot(axis, from));
                if (x.abs().max(y.abs()) + z * wide) * beside > radius {
                    return None;
                }
                if radius * 4.0 < -z {
                    return Some(-z - radius);
                }
                let corners = things.boxes[thing].as_ref()?;
                let corners = corners.map(|corner| {
                    let from = subtract(corner, at);
                    turn.map(|axis| dot(axis, from))
                });
                let [_, nearest] = within(&corners, &sides)?;
                Some(-nearest)
            };
            let is_used = lit.iter().any(|thing| begins(*thing).is_some());
            let mut nearest = f64::MAX;
            let mut own = Vec::new();
            for thing in casters.iter().filter(|_| is_used) {
                if let Some(begins) = begins(*thing) {
                    nearest = nearest.min(begins);
                    own.push(*thing);
                }
            }
            let radius = f64::from(lamp.size).clamp(1e-3, 1e6);
            looks.push(Look {
                axes,
                turn,
                at,
                half: wide,
                // The nearer what it sees begins, the further beside a place something can be that
                // is in front of a part of the lamp there.
                near: (nearest * 0.99).clamp(radius.min(NEAR), reach.max(NEAR)),
                radius,
                wanted,
                size: 0,
                casters: own,
            });
        }
    }

    // When there is too little room all get smaller by the same part. How wide edges are follows
    // that and not the size, so nothing jumps where one becomes half as large.
    let whole = u64::from(plan.size).pow(2);
    let left = MOST - plan.layers.min(MOST);
    let room = whole * (LAMPS / 4 / whole).max(1).min(left as u64);
    let size = |look: &Look, part: f64| match look.casters.is_empty() {
        true => 0,
        false => {
            let wanted = (look.wanted * part).max(SMALLEST) as u32;
            wanted.next_power_of_two().min(plan.size)
        }
    };
    let area = |part: f64| -> u64 {
        let all = looks.iter().map(|look| u64::from(size(look, part)).pow(2));
        all.sum()
    };
    let mut part = 1.0;
    if area(part) > room {
        let mut step = 0.5;
        part = 0.0;
        for _ in 0..24 {
            if area(part + step) <= room {
                part += step;
            }
            step /= 2.0;
        }
    }
    let mut needed = area(part);
    for look in &mut looks {
        look.size = size(look, part);
        look.wanted = (look.wanted * part).max(SMALLEST);
    }
    if needed > room {
        // There are tens of thousands of them.
        for (light, _) in lamps.iter().rev() {
            let [from, count] = plan.of[*light];
            if needed <= room || count == 0 {
                continue;
            }
            for look in &mut looks[from - first..from - first + count] {
                needed -= u64::from(look.size).pow(2);
                look.size = 0;
            }
            plan.of[*light] = [0, 0];
            plan.left_out += 1;
        }
    }

    // The largest first, one behind the other on a way that goes through squares in squares. So
    // each has a place without any gap.
    let mut order: Vec<usize> = (0..looks.len()).collect();
    kino_math::sort_by(&mut order, |a, b| {
        looks[*b].size.cmp(&looks[*a].size).then(a.cmp(b))
    });
    let mut tiles = vec![[0; 4]; looks.len()];
    let mut from = 0_u64;
    for at in order {
        let size = looks[at].size;
        if size > 0 {
            let layer = plan.layers as u64 + from / whole;
            let within = from % whole;
            tiles[at] = [
                layer as u32,
                every_other(within),
                every_other(within >> 1),
                size,
            ];
            from += u64::from(size).pow(2);
        }
    }
    plan.layers += from.div_ceil(whole) as usize;

    for (look, tile) in looks.into_iter().zip(tiles) {
        let scale = f64::from(look.size) / 2.0 / look.half;
        let least = LEAST * (f64::from(look.size) / look.wanted).max(1.0);
        let there = look.turn.map(|axis| -dot(axis, look.at));
        let turn = [0, 1, 2].map(|i| row(look.axes[i], 1.0, there[i]));
        let [x, y, z] = [0, 1, 2].map(|i| row(look.turn[i], 1.0, there[i]));
        let ends = [look.near, scale, look.radius, least].map(|x| x as f32);
        let lens = (1.0 / look.half) as f32;
        plan.slices.push(Slice {
            input: flat([
                [lens, lens, look.near as f32, 1.0],
                [0.0; 4],
                [0.0; 4],
                [0.0; 4],
            ]),
            turn,
            rows: [
                flat([x, y, z, tile.map(|x| x as f32)]),
                flat([ends, [0.0; 4], [0.0; 4], [0.0; 4]]),
            ],
            tile,
            casters: look.casters,
        });
    }
}

/// Every other bit of a number, together.
fn every_other(number: u64) -> u32 {
    (0..32).fold(0, |all, bit| {
        all | ((number >> (2 * bit) & 1) as u32) << bit
    })
}

fn flat(rows: [[f32; 4]; 4]) -> [f32; 16] {
    let mut all = [0.0; 16];
    all.copy_from_slice(rows.as_flattened());
    all
}

impl Plan {
    /// What the row of a light says about its slices: the first, how many, and how wide the edge of
    /// a shadow gets for each metre in the light of a sun.
    pub(crate) fn row_of(&self, light: usize) -> [f32; 4] {
        let [first, count] = self.of.get(light).copied().unwrap_or_default();
        [first as f32, count as f32, SUN as f32, 0.0]
    }
}

/// The pictures that suns see, for each size one row of them. Everything that draws has the same
/// ones, because they are only needed until the next picture.
#[derive(Clone, Default)]
pub(crate) struct Maps(Rc<RefCell<Vec<Kept>>>);

struct Kept {
    size: u32,
    texture: wgpu::Texture,
}

impl Maps {
    /// How many bytes they have on the card.
    pub(crate) fn bytes(&self) -> u64 {
        let of = |kept: &Kept| {
            let layers = u64::from(kept.texture.depth_or_array_layers());
            u64::from(kept.size) * u64::from(kept.size) * layers * 4
        };
        self.0.borrow().iter().map(of).sum()
    }

    /// So many of this size, or more.
    fn of(&self, gpu: &Gpu, size: u32, count: u32) -> wgpu::Texture {
        let mut all = self.0.borrow_mut();
        if let Some(kept) = all.iter().find(|kept| kept.size == size)
            && kept.texture.depth_or_array_layers() >= count
        {
            return kept.texture.clone();
        }
        // The old one goes once nothing on its way to the card uses it.
        all.retain(|kept| kept.size != size);
        let texture = map(gpu, size, count);
        let kept = texture.clone();
        all.push(Kept { size, texture });
        kept
    }
}

/// Pictures that only say how near to the light something is.
pub(crate) fn map(gpu: &Gpu, size: u32, count: u32) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shadows"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: count,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// All of them, as a shader sees them.
pub(crate) fn whole(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// What is on the card for the slices of one picture.
#[derive(Default)]
pub(crate) struct OnCard {
    pub(crate) maps: Maps,
    /// The inputs of all slices, and where the casters of each are.
    buffers: Option<[wgpu::Buffer; 2]>,
    /// What the picture is looked up in.
    pub(crate) texture: Option<wgpu::Texture>,
}

/// What a buffer has to begin at to be an input.
const APART: u64 = 256;

impl OnCard {
    pub(crate) fn new(maps: Maps) -> Self {
        Self {
            maps,
            ..Self::default()
        }
    }

    /// Draws all slices. `rows` is what the shaders look up things in. Gives whether the pictures
    /// are others than before, and how many bytes went to the card.
    pub(crate) fn draw(
        &mut self,
        gpu: &Gpu,
        plan: &Plan,
        ready: &List,
        (meshes, pictures, paints): (&Meshes, &Pictures, &Paints),
        rows: [&wgpu::Buffer; 5],
    ) -> (bool, u64) {
        if plan.layers == 0 {
            return (self.texture.take().is_some(), 0);
        }
        let texture = self.maps.of(gpu, plan.size, plan.layers as u32);
        let is_new = self.texture.as_ref() != Some(&texture);
        self.texture = Some(texture.clone());

        let (mut inputs, mut things) = (Vec::new(), Vec::<u8>::new());
        let mut runs: Vec<Vec<(Looks, MeshKey, Range<u32>)>> = Vec::new();
        for slice in &plan.slices {
            inputs.extend(bytes(&slice.input));
            inputs.extend(bytes(slice.turn.as_flattened()));
            inputs.resize(inputs.len().next_multiple_of(APART as usize), 0);
            let mut all = slice.casters.clone();
            // They are sorted by their paints and pictures already, and those without holes that
            // no paint pushes are all alike.
            let differs = |one: &Ready| one.holes || paints.does(one.paint)[0];
            let differs: Vec<bool> = all.iter().map(|at| differs(ready.get(*at))).collect();
            let alike = all.iter().zip(&differs).filter(|(_, differs)| !**differs);
            let mut alike: Vec<usize> = alike.map(|(at, _)| *at).collect();
            let key = |at: &usize| (ready.get(*at).mesh, ready.get(*at).number);
            kino_math::sort_by(&mut alike, |a, b| key(a).cmp(&key(b)));
            let count = alike.len();
            let mut others = differs.iter();
            all.retain(|_| others.next() == Some(&true));
            alike.extend(all);
            let mut own: Vec<(Looks, MeshKey, Range<u32>)> = Vec::new();
            for (n, row) in alike.into_iter().enumerate() {
                let one = ready.get(row);
                let at = things.len() as u32 / 4;
                let looks = if n < count {
                    Looks::default()
                } else {
                    one.looks()
                };
                match own.last_mut() {
                    Some((is, mesh, rows)) if (&*is, *mesh) == (&looks, one.mesh) => {
                        rows.end = at + 1;
                    }
                    _ => own.push((looks, one.mesh, at..at + 1)),
                }
                things.extend(one.row.to_le_bytes());
            }
            runs.push(own);
        }
        // Something has to be there.
        things.resize(things.len().max(4), 0);
        let enough = |there: &[wgpu::Buffer; 2]| {
            there[0].size() >= inputs.len() as u64 && there[1].size() >= things.len() as u64
        };
        let there = self.buffers.take().filter(enough).unwrap_or_else(|| {
            let buffer = |bytes: &[u8], usage| {
                gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shadows"),
                    size: (bytes.len() as u64).next_power_of_two(),
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            [
                buffer(&inputs, wgpu::BufferUsages::UNIFORM),
                buffer(&things, wgpu::BufferUsages::VERTEX),
            ]
        });
        let [input, casters] = self.buffers.insert(there);
        gpu.queue.write_buffer(input, 0, &inputs);
        gpu.queue.write_buffer(casters, 0, &things);
        let sent = (inputs.len() + things.len()) as u64;

        let mut work = gpu.device.create_command_encoder(&Default::default());
        let mut there: Vec<usize> = (0..plan.slices.len()).collect();
        there.retain(|at| plan.slices[*at].tile[3] > 0);
        for layer in 0..plan.layers as u32 {
            let view = texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let (time, before) = (gpu.timed("shadows"), meshes.drawn()[0]);
            let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
                timestamp_writes: time.writes(),
                label: Some("shadows"),
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_vertex_buffer(1, casters.slice(..));
            let mut now = None;
            for at in &there {
                let [on, x, y, size] = plan.slices[*at].tile;
                if on != layer {
                    continue;
                }
                let bindings =
                    paints.bind(gpu, (input, *at as u64 * APART), rows, None, (None, None));
                let [left, top, wide] = [x, y, size].map(|x| x as f32);
                pass.set_viewport(left, top, wide, wide, 0.0, 1.0);
                pass.set_scissor_rect(x, y, size, size);
                pass.set_bind_group(0, &bindings, &[]);
                for (looks, mesh, rows) in &runs[*at] {
                    if now != Some(looks) {
                        paints.set_places(gpu, &mut pass, pictures, looks, Draws::Depth);
                        now = Some(looks);
                    }
                    meshes.draw(&mut pass, *mesh, rows.clone(), false);
                }
            }
            gpu.drew(meshes.drawn()[0] - before);
        }
        gpu.queue.submit([work.finish()]);
        (is_new, sent)
    }
}
