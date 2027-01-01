//! What stands between the lights and what a camera sees.
//!
//! The distance from the camera is cut into parts, each so many times as far away as the one
//! before, and the light of a sun is looked at once for each part in which something is. Where the
//! parts begin depends on the lens and on nothing else, and what is looked at only moves by whole
//! points of its picture (Valient, "Stable cascaded shadow maps", 2008). So no edge of a shadow
//! moves when the camera does, or something else.
//!
//! It moves by many points at once, so that it is the same in many pictures. What stands still is
//! drawn once then, and what moves over a copy of that (Acton, "CSM Scrolling", 2012). What a
//! light sees is drawn from its own middle and not from the camera, so it is the same whenever
//! that was. Where it lies only depends on the picture that is made, so no picture depends on
//! those before it.
//!
//! What a lamp sees is a picture like that of a camera, or six of them, each in a part of the same
//! sort of pictures. The more of the picture it lights, the larger that is. They are turned like
//! the world, or like the lamp, so they do not move with the camera either.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use kino_frame::{Camera, Lamp, Light, MeshKey};
use kino_gpu::{Gpu, wgpu};
use kino_math::{cross, dot, length, log2, pow, sqrt, subtract, unit};

use crate::lamps::{self, faint};
use crate::paints::{Draws, Looks, Paints};
use crate::rows::{List, Print, Ready};
use crate::scene_pass::{Axes, bytes, seen_from};
use crate::{Meshes, Pictures, Quality};

/// The last part of a slice, where it goes over into the next one.
const BAND: f64 = 0.85;
/// All pictures of one size that are kept have at most so many bytes, unless that is one alone.
const ROOM: u64 = 256 << 20;
/// What is looked at from a sun moves by this part of its picture. The rest of it has to be larger
/// for that by as much.
const STEP: f64 = 0.125;
/// How many pictures the card can have in a row.
const MOST: usize = 256;
/// Nobody looks at a point that is nearer than this part of what it belongs to.
const INSIDE: f64 = 1.0 / 500.0;
/// What is nearer to a lamp than this throws no shadow in its light.
const NEAR: f64 = 0.05;
/// What lamps see has at most so many bytes, unless one picture has more.
const LAMPS: u64 = 128 << 20;
/// The least that the picture of a lamp is, and what is left of it when there are too many.
const SMALL: f64 = 64.0;
const SMALLEST: f64 = 16.0;
/// What of a picture from its middle to its edge is what a lamp looks at. The rest is around it, so
/// that edges of shadows can be as wide there as elsewhere.
const USED: f64 = 0.75;
/// Where a lamp makes white as bright as this, somebody looks at the shadows.
const BRIGHT: f64 = 0.05;
/// How wide the edge of a shadow is at least to each side, in points.
const LEAST: f64 = 1.5;

/// What a sun sees of a part of what the camera sees, or what a lamp sees one way.
pub(crate) struct Slice {
    /// What the shader needs to draw it, like the first of its inputs.
    input: [f32; 16],
    /// The axes of the light, and from where in the world it looks.
    axes: Axes,
    from: [f64; 3],
    /// How far the camera is from there along these axes.
    away: [f64; 3],
    /// What the shader needs to look it up.
    pub(crate) rows: [[f32; 16]; 2],
    /// Which picture, where in it, and how large. That is 0 when nobody looks there.
    tile: [u32; 4],
    /// What throws a shadow into it and stands still, and what may move.
    casters: [Vec<u32>; 2],
    /// What tells apart what it sees of what stands still, and of everything.
    pub(crate) prints: [u128; 2],
}

impl Slice {
    /// Says what it sees, once all of that is known.
    fn printed(mut self, list: &List) -> Self {
        let mut place = Print::default();
        place.add(self.input.map(|x| u64::from(x.to_bits())));
        let numbers = self.axes.as_flattened().iter().chain(&self.from);
        place.add(numbers.map(|x| x.to_bits()));
        let [still, moving] = self.casters.each_ref().map(|all| {
            let prints = all.iter().map(|which| list.cast(*which).print);
            prints.fold(0, u128::wrapping_add)
        });
        // Nothing looks alike from everywhere.
        let own = |all: u128, is_empty| {
            if is_empty {
                0
            } else {
                place.0.wrapping_add(all)
            }
        };
        let [first, second] = self.casters.each_ref().map(Vec::is_empty);
        self.prints = [
            own(still, first),
            own(still.wrapping_add(moving), first && second),
        ];
        self
    }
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
    /// How wide the edge of a shadow of a sun is at most, in these points.
    soft: f64,
    /// How many lights would need more pictures than there can be.
    pub(crate) left_out: u32,
}

impl Plan {
    pub(crate) fn has_shadows(&self) -> bool {
        self.layers > 0
    }

    /// Where each of its slices is, and what tells apart what stands still there.
    #[cfg(test)]
    pub(crate) fn printed(&self) -> Vec<([u32; 4], u128)> {
        let all = self.slices.iter().filter(|slice| slice.tile[3] > 0);
        all.map(|slice| (slice.tile, slice.prints[0])).collect()
    }
}

/// What a camera sees lies on the right side of all of these, as it sees it.
fn planes(lens: [f32; 3], shift: [f64; 2]) -> [[f64; 4]; 5] {
    let [sx, sy, near] = lens.map(f64::from);
    let [x, y] = [sx * shift[0], sy * shift[1]];
    [
        [-sx, 0.0, -1.0 - x, 0.0],
        [sx, 0.0, -1.0 + x, 0.0],
        [0.0, -sy, -1.0 - y, 0.0],
        [0.0, sy, -1.0 + y, 0.0],
        [0.0, 0.0, -1.0, -near],
    ]
}

/// How far ahead of the camera the nearest is that it sees.
pub(crate) fn nearest(list: &List, camera: &Camera, lens: [f32; 3], axes: &Axes) -> Option<f64> {
    let planes = planes(lens, camera.shift);
    let all = list.shown().iter().filter_map(|which| {
        let corners = list.cast(*which).seen(camera.place.at, axes)?;
        within(&corners, &planes).map(|[_, nearest]| -nearest)
    });
    all.reduce(f64::min)
}

/// Through what all of it is seen. The lens is as in the shader.
pub(crate) struct Seen<'a> {
    pub(crate) axes: &'a Axes,
    pub(crate) camera: &'a Camera,
    pub(crate) lens: [f32; 3],
    pub(crate) size: [u32; 2],
    /// Whether all of that is drawn, and not only a part of it.
    pub(crate) is_whole: bool,
    /// The light that is white.
    pub(crate) white: f64,
    pub(crate) quality: Quality,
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

/// Whether a place is in that box.
fn has(corners: &Corners, place: [f64; 3]) -> bool {
    [1, 2, 4].iter().all(|corner: &usize| {
        let side = subtract(corners[*corner], corners[0]);
        let far = dot(subtract(place, corners[0]), side);
        (0.0..=dot(side, side)).contains(&far)
    })
}

/// What a thing is for a light that looks at it.
pub(crate) struct Cast {
    /// The box around it, in the world.
    corners: Option<Corners>,
    /// The ball around that.
    middle: [f64; 3],
    radius: f64,
    shadow: bool,
    /// Another number when it looks another way from there.
    pub(crate) print: u128,
}

impl Cast {
    pub(crate) fn of(one: &Ready, print: u128, meshes: &Meshes) -> Self {
        let corners = meshes.get(one.mesh).flatten().map(|mesh| {
            let [least, most] = mesh.ends.map(|end| end.map(f64::from));
            // Nobody knows how far a paint pushes a surface.
            let more = match one.is_pushed() {
                true => length(subtract(most, least)) / 4.0,
                false => 0.0,
            };
            let ends = [least.map(|x| x - more), most.map(|x| x + more)];
            let [x, y, z] = one.place.turn.columns();
            [0, 1, 2, 3, 4, 5, 6, 7].map(|corner: usize| {
                let [a, b, c] = [0, 1, 2].map(|i| ends[corner >> i & 1][i]);
                [0, 1, 2].map(|i| one.place.at[i] + x[i] * a + y[i] * b + z[i] * c)
            })
        });
        let [first, last] = corners.map_or([one.place.at; 2], |all| [all[0], all[7]]);
        let middle = [0, 1, 2].map(|i| (first[i] + last[i]) / 2.0);
        Self {
            corners,
            middle,
            radius: length(subtract(last, middle)),
            shadow: one.shadow,
            print,
        }
    }

    /// Whether it is as good as inside of a ball: the middle of each side of its box is.
    fn is_within(&self, middle: [f64; 3], radius: f64) -> bool {
        self.corners.is_some_and(|corners| {
            SIDES.iter().all(|side| {
                let [a, _, c, _] = side.map(|corner| corners[corner]);
                let there = [0, 1, 2].map(|i| (a[i] + c[i]) / 2.0);
                length(subtract(there, middle)) <= radius
            })
        })
    }

    /// Its corners as something sees them that is at `from`.
    pub(crate) fn seen(&self, from: [f64; 3], axes: &Axes) -> Option<Corners> {
        let corner = |at: [f64; 3]| {
            let at = subtract(at, from);
            axes.map(|axis| dot(axis, at))
        };
        self.corners.map(|all| all.map(corner))
    }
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
    list: &'a List,
    /// Those that the camera sees, as it sees them, and how far away the nearest and the farthest
    /// of each is.
    seen: Vec<(u32, Corners, [f64; 2])>,
}

/// Which slices there are, and what is in each.
pub(crate) fn plan(lights: &[Light], seen: &Seen<'_>, list: &List) -> Plan {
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
    if (suns.is_empty() && lamps.is_empty()) || !list.casts().any(|(_, one)| one.shadow) {
        return plan;
    }

    let planes = planes(seen.lens, seen.camera.shift);
    let all = list.casts().map(|(which, _)| which);
    let all: Vec<u32> = match seen.is_whole {
        true => list.shown().to_vec(),
        // Of a part of the picture less is shown.
        false => all.collect(),
    };
    let there = all.into_iter().filter_map(|which| {
        let corners = list.cast(which).seen(seen.camera.place.at, seen.axes)?;
        let [farthest, nearest] = within(&corners, &planes)?;
        Some((which, corners, [-nearest, -farthest]))
    });
    let things = Things {
        seen: there.collect(),
        list,
    };

    // Not every card can have larger ones than 8192, and nobody gets those without asking.
    let Quality { shadows, soft, .. } = seen.quality;
    let wide = (f64::from(seen.size[0].max(seen.size[1])) * shadows).ceil() as u32;
    let most = if shadows > 1.0 { 8192 } else { 4096 };
    plan.size = wide.clamp(256, most).next_power_of_two();
    plan.soft = soft;
    add_suns(&mut plan, &suns, seen, &things);
    add_lamps(
        &mut plan,
        &lamps,
        seen,
        &things,
        faint(lights, seen.quality.faint),
    );
    let printed = plan.slices.into_iter().map(|slice| slice.printed(list));
    plan.slices = printed.collect();
    plan
}

fn add_suns(plan: &mut Plan, suns: &[(usize, Axes)], seen: &Seen<'_>, things: &Things<'_>) {
    let [sx, sy, near] = seen.lens.map(f64::from);
    // The longer the lens, the less there is to see from the side of each slice.
    let times = (1.0 + 4.3 / sx).clamp(1.5, 3.0);
    let step = log2(times);
    let slice_at = |far: f64| (log2(far) / step).floor().clamp(-64.0, 63.0) as i32;
    let mut used = 0_u128;
    for (_, corners, [nearest, farthest]) in &things.seen {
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
    let from = seen.camera.place.at;

    for (light, axes) in suns.iter().take(count) {
        plan.of[*light] = [plan.slices.len(), used.len()];
        let turn = axes.map(|axis| seen_from(seen.axes, axis).map(f64::from));
        // From where to where each thing is along these axes.
        let casters = things.list.casts().filter(|(_, one)| one.shadow);
        let casters = casters.filter_map(|(which, one)| {
            let corners = one.corners.as_ref()?;
            let ends = axes.map(|axis| {
                let all = corners.map(|at| dot(axis, at));
                all.into_iter()
                    .fold([f64::MAX, f64::MIN], |[least, most], x| {
                        [least.min(x), most.max(x)]
                    })
            });
            Some((which, corners, ends))
        });
        let casters: Vec<_> = casters.collect();
        for k in &used {
            let [begin, to] = [*k, *k + 1].map(|k| pow(times, f64::from(k)));
            // The smallest ball around what is seen there.
            let begin = begin * BAND;
            let wide = 1.0 / (sx * sx) + 1.0 / (sy * sy);
            let ahead = ((begin + to) / 2.0 * (1.0 + wide)).min(to);
            let radius = sqrt((to - ahead).powi(2) + wide * to * to);
            let point = radius / (half * (1.0 - STEP) - plan.soft - 3.0);
            let step = 2.0 * half * point * STEP;

            // Its middle as the light sees it, in whole steps from the middle of the world.
            let [_, _, back] = *seen.axes;
            let there = [0, 1, 2].map(|i| from[i] - back[i] * ahead);
            let middle = axes.map(|axis| (dot(axis, there) / step).round() * step);

            let reach = half * point;
            let column = [
                [1.0, 0.0, 0.0, reach],
                [-1.0, 0.0, 0.0, reach],
                [0.0, 1.0, 0.0, reach],
                [0.0, -1.0, 0.0, reach],
            ];
            let around = radius + step / 2.0 + point;
            let mut most = around;
            let mut within_it = [Vec::new(), Vec::new()];
            for (which, corners, [x, y, z]) in &casters {
                let beside = |[least, most]: &[f64; 2], middle: f64| {
                    *least > middle + reach || *most < middle - reach
                };
                if beside(x, middle[0]) || beside(y, middle[1]) || z[1] < middle[2] - around {
                    continue;
                }
                let mut top = z[1] - middle[2];
                if top > most {
                    // Something large leans far out of what is looked at.
                    let own = corners.map(|at| [0, 1, 2].map(|i| dot(axes[i], at) - middle[i]));
                    let Some([_, highest]) = within(&own, &column) else {
                        continue;
                    };
                    top = highest + point;
                }
                most = most.max(top);
                within_it[usize::from(List::moves(*which))].push(*which);
            }
            // Of a few depths the least that has all of it, so that it stays when something moves.
            let first = around * pow(2.0, log2(most / around).ceil().max(0.0));
            let deep = first + around;
            // Nothing is behind the last one.
            let end = if Some(k) == used.last() { 1e30 } else { to };
            let layer = plan.slices.len() as u32;
            let tile = [layer, 0, 0, plan.size];
            let away = [0, 1, 2].map(|i| dot(axes[i], from) - middle[i]);
            let looked_up = [
                row(turn[0], 1.0 / point, half + away[0] / point),
                row(turn[1], -1.0 / point, half - away[1] / point),
                row(turn[2], 1.0 / deep, (away[2] + around) / deep),
                tile.map(|x| x as f32),
            ];
            let ends = [end, to * BAND, point, deep].map(|x| x as f32);
            let scale = (1.0 / reach) as f32;
            plan.slices.push(Slice {
                input: flat([
                    [scale, scale, 0.0, 1.0],
                    [0.0, 0.0, (1.0 / deep) as f32, (around / deep) as f32],
                    [0.0; 4],
                    [0.0; 4],
                ]),
                axes: *axes,
                from: [0, 1, 2].map(|i| (0..3).map(|axis| axes[axis][i] * middle[axis]).sum()),
                away,
                rows: [flat(looked_up), flat([ends, [0.0; 4], [0.0; 4], [0.0; 4]])],
                tile,
                casters: within_it,
                prints: [0; 2],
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
    /// Where it is in the world.
    from: [f64; 3],
    casters: [Vec<u32>; 2],
}

fn add_lamps(
    plan: &mut Plan,
    lamps: &[(usize, &Lamp)],
    seen: &Seen<'_>,
    things: &Things<'_>,
    faint: f64,
) {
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
        let list = things.list;
        let close = |one: &Cast| {
            length(subtract(one.middle, lamp.at)) < one.radius + reach && one.corners.is_some()
        };
        let lit = things.seen.iter().map(|(which, ..)| list.cast(*which));
        let lit: Vec<_> = lit.filter(|one| close(one)).collect();
        if lit.is_empty() {
            continue;
        }
        // What is inside of what shines is not in front of it.
        let middle = [0, 1, 2].map(|i| lamp.at[i] - f64::from(lamp.aside[i]));
        let casters = list.casts();
        let casters = casters.filter(|(_, one)| {
            one.shadow && close(one) && !one.is_within(middle, f64::from(lamp.size))
        });
        let casters: Vec<_> = casters.collect();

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
        let largest = seen.quality.lamps / if cone.is_none() { 2.0 } else { 1.0 };
        let wanted = wanted.min(largest).clamp(SMALL, f64::from(plan.size));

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
            let begins = |one: &Cast| {
                let from = subtract(one.middle, lamp.at);
                let [x, y, z] = axes.map(|axis| dot(axis, from));
                if (x.abs().max(y.abs()) + z * wide) * beside > one.radius {
                    return None;
                }
                if one.radius * 4.0 < -z {
                    return Some(-z - one.radius);
                }
                let corners = one.seen(lamp.at, &axes)?;
                let [_, nearest] = within(&corners, &sides)?;
                // It can be all around the lamp.
                Some(if has(&corners, [0.0; 3]) {
                    0.0
                } else {
                    -nearest
                })
            };
            let is_used = lit.iter().any(|one| begins(one).is_some());
            let mut nearest = f64::MAX;
            let mut own = [Vec::new(), Vec::new()];
            for (which, one) in casters.iter().filter(|_| is_used) {
                if let Some(begins) = begins(one) {
                    nearest = nearest.min(begins);
                    own[usize::from(List::moves(*which))].push(*which);
                }
            }
            // In steps, so that it stays when something moves a little.
            let nearest = pow(2.0, (log2(nearest.max(1e-9)) * 2.0).floor() / 2.0);
            let size = f64::from(lamp.size).clamp(1e-3, 1e6);
            // One of several pictures is lit from the edge of what shines too, right behind what is
            // around that.
            let least = size.min(NEAR) * f64::from(lamp.blurs).powi(2);
            looks.push(Look {
                axes,
                turn,
                at,
                half: wide,
                // The nearer what it sees begins, the further beside a place something can be that
                // is in front of a part of the lamp there.
                near: nearest.clamp(least, reach.max(NEAR)),
                radius: size * f64::from(lamp.blurs),
                wanted,
                size: 0,
                from: lamp.at,
                casters: own,
            });
        }
    }

    // When there is too little room all get smaller by the same part. How wide edges are follows
    // that and not the size, so nothing jumps where one becomes half as large.
    let whole = u64::from(plan.size).pow(2);
    let left = MOST - plan.layers.min(MOST);
    let room = whole * (LAMPS / 4 / whole).max(1).min(left as u64);
    let size = |look: &Look, part: f64| match look.casters.iter().all(Vec::is_empty) {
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
            axes: look.axes,
            from: look.from,
            away: there,
            rows: [
                flat([x, y, z, tile.map(|x| x as f32)]),
                flat([ends, [0.0; 4], [0.0; 4], [0.0; 4]]),
            ],
            tile,
            casters: look.casters,
            prints: [0; 2],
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
    /// What the row of a light says about its slices: the first, how many, and for a sun how wide the
    /// edge of a shadow gets for each metre, and how wide at most.
    pub(crate) fn row_of(&self, light: usize, size: f32) -> [f32; 4] {
        let [first, count] = self.of.get(light).copied().unwrap_or_default();
        [first as f32, count as f32, size, self.soft as f32]
    }
}

/// The pictures that lights see, for each size one row of them. Everything that draws has the same
/// ones. What is in them is only drawn when it is not there already.
#[derive(Clone, Default)]
pub(crate) struct Maps(Rc<RefCell<All>>);

#[derive(Default)]
struct All {
    kept: Vec<Kept>,
    /// What makes a part of a picture empty.
    empties: Option<wgpu::RenderPipeline>,
}

struct Kept {
    size: u32,
    /// Where they are looked up.
    seen: Row,
    /// The same with only what stands still, where something moves in front of a light.
    still: Option<Row>,
}

/// Pictures in a row, and what is in each: where, and what tells it apart.
struct Row {
    texture: wgpu::Texture,
    has: Vec<Vec<([u32; 3], u128)>>,
}

impl Row {
    fn new(gpu: &Gpu, size: u32, count: u32) -> Self {
        Self {
            texture: map(gpu, size, count),
            has: vec![Vec::new(); count as usize],
        }
    }

    fn bytes(&self) -> u64 {
        let size = self.texture.size();
        bytes_of(size.width, size.depth_or_array_layers)
    }

    fn is_there(&self, [layer, at @ ..]: [u32; 4], print: u128) -> bool {
        self.has[layer as usize].contains(&(at, print))
    }

    /// This is drawn there now, and what was there is gone.
    fn put(&mut self, [layer, x, y, size]: [u32; 4], print: u128) {
        let all = &mut self.has[layer as usize];
        all.retain(|([a, b, other], _)| {
            a + other <= x || x + size <= *a || b + other <= y || y + size <= *b
        });
        all.push(([x, y, size], print));
    }

    fn one(&self, layer: u32) -> wgpu::TextureView {
        self.texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: layer,
            array_layer_count: Some(1),
            ..Default::default()
        })
    }
}

fn bytes_of(size: u32, layers: u32) -> u64 {
    u64::from(size) * u64::from(size) * u64::from(layers) * 4
}

impl Maps {
    /// How many bytes they have on the card.
    pub(crate) fn bytes(&self) -> u64 {
        let all = self.0.borrow();
        let rows = all.kept.iter();
        let rows = rows.flat_map(|kept| std::iter::once(&kept.seen).chain(&kept.still));
        rows.map(Row::bytes).sum()
    }
}

impl All {
    /// So many of this size, or more, and a second row of them when that is needed and fits.
    fn of(&mut self, gpu: &Gpu, size: u32, count: u32, twice: bool) -> &mut Kept {
        let there = self.kept.iter().position(|kept| kept.size == size);
        let enough = |at: &usize| self.kept[*at].seen.texture.depth_or_array_layers() >= count;
        let at = there.filter(enough).unwrap_or_else(|| {
            // The old one goes once nothing on its way to the card uses it.
            self.kept.retain(|kept| kept.size != size);
            self.kept.push(Kept {
                size,
                seen: Row::new(gpu, size, count),
                still: None,
            });
            self.kept.len() - 1
        });
        let kept = &mut self.kept[at];
        let count = kept.seen.texture.depth_or_array_layers();
        if twice && kept.still.is_none() && 2 * bytes_of(size, count) <= ROOM {
            kept.still = Some(Row::new(gpu, size, count));
        }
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
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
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

/// Makes a part of a picture as it is where nothing is.
fn empties(gpu: &Gpu) -> wgpu::RenderPipeline {
    let shader = gpu
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("empties"),
            source: wgpu::ShaderSource::Wgsl(
                "@vertex fn kino_none(@builtin(vertex_index) n: u32) -> @builtin(position) vec4f {
                return vec4f(f32(n & 1u) * 4.0 - 1.0, f32(n >> 1u) * 4.0 - 1.0, 0.0, 1.0);
            }"
                .into(),
            ),
        });
    let layout = gpu
        .device
        .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("empties"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
    gpu.device
        .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("empties"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("kino_none"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        })
}

/// What is on the card for the slices of one picture.
#[derive(Default)]
pub(crate) struct OnCard {
    pub(crate) maps: Maps,
    /// The inputs of what is drawn, where the casters of each are, and the zones of each.
    buffers: [Option<wgpu::Buffer>; 3],
    /// What the picture is looked up in.
    pub(crate) texture: Option<wgpu::Texture>,
}

/// What a buffer has to begin at to be an input.
const APART: usize = 256;

/// Things that are drawn in the same way.
type Alike = (Looks, MeshKey, Range<u32>);

/// Something that has to be drawn: into which part of which picture, whether that is made empty
/// before, and the things, with where their input and their zones begin.
struct Job {
    tile: [u32; 4],
    empties: bool,
    runs: Vec<(usize, Range<usize>, Vec<Alike>)>,
}

/// All that is drawn, and what the card has to know for it.
#[derive(Default)]
struct Work {
    inputs: Vec<u8>,
    things: Vec<u8>,
    zones: Vec<u8>,
}

impl Work {
    /// Gets ready to draw these casters of a slice, which all stand still, or all may move.
    fn add(
        &mut self,
        slice: &Slice,
        moves: bool,
        (list, meshes, paints): (&List, &Meshes, &Paints),
    ) -> Option<(usize, Range<usize>, Vec<Alike>)> {
        let casters = &slice.casters[usize::from(moves)];
        if casters.is_empty() {
            return None;
        }
        let pad = |all: &mut Vec<u8>| all.resize(all.len().next_multiple_of(APART), 0);
        let input = self.inputs.len();
        // What stands still is seen from where the light looks, so that it is the same from
        // wherever the camera looks. What may move is where the camera sees it.
        let [axes, away] = [slice.axes, [slice.away; 3]];
        let turn = [0, 1, 2].map(|i| row(axes[i], 1.0, if moves { away[0][i] } else { 0.0 }));
        self.inputs.extend(bytes(&slice.input));
        self.inputs.extend(bytes(turn.as_flattened()));
        self.inputs
            .resize(input + crate::scene_pass::INPUT as usize, 0);
        pad(&mut self.inputs);
        let first = self.zones.len();
        self.zones.extend(bytes(&[0.0; 4]));
        for zone in list.zones().iter().filter(|_| !moves) {
            let [x, y, z] = subtract(*zone, slice.from).map(|x| x as f32);
            self.zones.extend(bytes(&[x, y, z, 0.0]));
        }
        let zones = first..self.zones.len();
        pad(&mut self.zones);

        // They are sorted by their paints and pictures already, and those without holes that no
        // paint pushes are all alike.
        let differs = |which: &&u32| {
            let one = list.which(**which);
            one.holes || paints.does(one.paint)[0]
        };
        let (others, mut all): (Vec<&u32>, Vec<&u32>) = casters.iter().partition(differs);
        let count = all.len();
        let key = |which: &u32| (list.which(*which).mesh, list.which(*which).number);
        kino_math::sort_by(&mut all, |a, b| key(a).cmp(&key(b)));
        all.extend(others);
        let mut runs: Vec<Alike> = Vec::new();
        for (n, which) in all.into_iter().enumerate() {
            let one = list.which(*which);
            let at = self.things.len() as u32 / 4;
            let looks = if n < count {
                Looks::default()
            } else {
                one.looks()
            };
            match runs.last_mut() {
                Some((is, mesh, rows)) if (&*is, *mesh) == (&looks, one.mesh) => {
                    rows.end = at + 1;
                }
                _ => runs.push((looks, one.mesh, at..at + 1)),
            }
            self.things.extend(one.row.to_le_bytes());
        }
        runs.retain(|(_, mesh, _)| meshes.get(*mesh).flatten().is_some());
        Some((input, zones, runs))
    }
}

impl OnCard {
    pub(crate) fn new(maps: Maps) -> Self {
        Self {
            maps,
            ..Self::default()
        }
    }

    /// Draws of all slices what is not there. `rows` is what the shaders look up things in. Gives
    /// whether the pictures are others than before, how many bytes went to the card, and in how
    /// many slices what stands still was drawn.
    pub(crate) fn draw(
        &mut self,
        gpu: &Gpu,
        plan: &Plan,
        list: &List,
        (meshes, pictures, paints): (&Meshes, &Pictures, &Paints),
        rows: [&wgpu::Buffer; 4],
    ) -> (bool, u64, u64) {
        if plan.layers == 0 {
            return (self.texture.take().is_some(), 0, 0);
        }
        let moves = |slice: &&Slice| slice.tile[3] > 0 && !slice.casters[1].is_empty();
        let twice = plan.slices.iter().any(|slice| moves(&slice));
        let mut all = self.maps.0.borrow_mut();
        let All { empties, .. } = &mut *all;
        let empties = empties.get_or_insert_with(|| self::empties(gpu)).clone();
        let kept = all.of(gpu, plan.size, plan.layers as u32, twice);
        let is_new = self.texture.as_ref() != Some(&kept.seen.texture);
        self.texture = Some(kept.seen.texture.clone());

        // What stands still where something moves, then what is only copied from there, and then
        // all that is looked up.
        let mut work = Work::default();
        let (mut below, mut copied, mut above) = (Vec::new(), Vec::new(), Vec::new());
        let mut remade = 0;
        let on_card = (list, meshes, paints);
        for layer in 0..plan.layers as u32 {
            let here = |slice: &&Slice| slice.tile[0] == layer && slice.tile[3] > 0;
            let own: Vec<&Slice> = plan.slices.iter().filter(here).collect();
            let is_there = |slice: &&Slice| kept.seen.is_there(slice.tile, slice.prints[1]);
            if own.iter().all(is_there) {
                continue;
            }
            if let Some(still) = kept.still.as_mut().filter(|_| own.iter().any(moves)) {
                for slice in &own {
                    if !still.is_there(slice.tile, slice.prints[0]) {
                        still.put(slice.tile, slice.prints[0]);
                        let runs = work.add(slice, false, on_card);
                        remade += u64::from(runs.is_some());
                        below.push(Job {
                            tile: slice.tile,
                            empties: true,
                            runs: runs.into_iter().collect(),
                        });
                    }
                }
                copied.push(layer);
                kept.seen.has[layer as usize].clear();
                for slice in &own {
                    kept.seen.put(slice.tile, slice.prints[1]);
                    if let Some(runs) = work.add(slice, true, on_card) {
                        above.push(Job {
                            tile: slice.tile,
                            empties: false,
                            runs: vec![runs],
                        });
                    }
                }
                continue;
            }
            for slice in own {
                if kept.seen.is_there(slice.tile, slice.prints[1]) {
                    continue;
                }
                kept.seen.put(slice.tile, slice.prints[1]);
                let still = work.add(slice, false, on_card);
                remade += u64::from(still.is_some());
                let runs = still.into_iter().chain(work.add(slice, true, on_card));
                above.push(Job {
                    tile: slice.tile,
                    empties: true,
                    runs: runs.collect(),
                });
            }
        }
        if below.is_empty() && copied.is_empty() && above.is_empty() {
            return (is_new, 0, 0);
        }

        let Work {
            inputs,
            mut things,
            zones,
        } = work;
        // Something has to be there.
        things.resize(things.len().max(4), 0);
        let sent = (inputs.len() + things.len() + zones.len()) as u64;
        let usages = [
            wgpu::BufferUsages::UNIFORM,
            wgpu::BufferUsages::VERTEX,
            wgpu::BufferUsages::STORAGE,
        ];
        let of = self.buffers.iter_mut().zip([inputs, things, zones]);
        for ((there, bytes), usage) in of.zip(usages) {
            let needed = (bytes.len() as u64).max(APART as u64);
            let fits = there.take().filter(|there| there.size() >= needed);
            let there = there.insert(fits.unwrap_or_else(|| {
                gpu.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("shadows"),
                    size: needed.next_power_of_two(),
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            }));
            gpu.queue.write_buffer(there, 0, &bytes);
        }
        let [Some(input), Some(casters), Some(zones)] = &self.buffers else {
            return (is_new, sent, remade);
        };

        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        let draw = |encoder: &mut wgpu::CommandEncoder, to: &Row, jobs: &[Job]| {
            for jobs in jobs.chunk_by(|a, b| a.tile[0] == b.tile[0]) {
                let view = to.one(jobs[0].tile[0]);
                let (time, before) = (gpu.timed("shadows"), meshes.drawn()[0]);
                let is_whole = jobs[0].empties && jobs[0].tile[3] == plan.size;
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    timestamp_writes: time.writes(),
                    label: Some("shadows"),
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &view,
                        depth_ops: Some(wgpu::Operations {
                            load: match is_whole {
                                true => wgpu::LoadOp::Clear(0.0),
                                false => wgpu::LoadOp::Load,
                            },
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_vertex_buffer(1, casters.slice(..));
                for job in jobs {
                    let [_, x, y, size] = job.tile;
                    let [left, top, wide] = [x, y, size].map(|x| x as f32);
                    pass.set_viewport(left, top, wide, wide, 0.0, 1.0);
                    pass.set_scissor_rect(x, y, size, size);
                    if job.empties && !is_whole {
                        pass.set_pipeline(&empties);
                        pass.draw(0..3, 0..1);
                        gpu.drew(1);
                    }
                    for (at, own, runs) in &job.runs {
                        let zones = wgpu::BufferBinding {
                            buffer: zones,
                            offset: own.start as u64,
                            size: wgpu::BufferSize::new(own.len() as u64),
                        };
                        let input = (input, *at as u64);
                        let bindings = paints.bind(gpu, input, (rows, zones), None, (None, None));
                        pass.set_bind_group(0, &bindings, &[]);
                        let mut now = None;
                        for (looks, mesh, rows) in runs {
                            if now != Some(looks) {
                                paints.set_places(gpu, &mut pass, pictures, looks, Draws::Depth(1));
                                now = Some(looks);
                            }
                            meshes.draw(&mut pass, *mesh, rows.clone(), false);
                        }
                    }
                }
                drop(pass);
                gpu.drew(meshes.drawn()[0] - before);
            }
        };
        if let Some(still) = &kept.still {
            draw(&mut encoder, still, &below);
            for layer in copied {
                let one = |texture| wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer,
                    },
                    aspect: wgpu::TextureAspect::All,
                };
                let size = wgpu::Extent3d {
                    depth_or_array_layers: 1,
                    ..still.texture.size()
                };
                let (from, to) = (one(&still.texture), one(&kept.seen.texture));
                encoder.copy_texture_to_texture(from, to, size);
            }
        }
        draw(&mut encoder, &kept.seen, &above);
        gpu.queue.submit([encoder.finish()]);
        (is_new, sent, remade)
    }
}
