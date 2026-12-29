//! What stands between the suns and what a camera sees.
//!
//! The distance from the camera is cut into parts, each so many times as far away as the one
//! before, and the light of a sun is looked at once for each part in which something is. Where the
//! parts begin depends on the lens and on nothing else, and what is looked at only moves by whole
//! points of its picture (Valient, "Stable cascaded shadow maps", 2008). So no edge of a shadow
//! moves when the camera does, or something else.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use kino_frame::{Camera, Light, MeshKey, PaintKey};
use kino_gpu::{Gpu, wgpu};
use kino_math::{cross, dot, log2, pow, sqrt, unit};

use crate::Meshes;
use crate::paints::{Draws, Paints};
use crate::scene_pass::{Axes, Ready, THING_BYTES, bytes, seen_from};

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
/// The tangent of how much of the sky a sun takes up, from its middle to its edge.
const SUN: f64 = 0.004_625;

/// Part of what a camera sees, as one sun sees it.
pub(crate) struct Slice {
    /// What the shader needs to draw it, like the first of its inputs.
    input: [f32; 16],
    /// From the space of the camera to that of the light: three rows and how far to move.
    turn: [[f32; 4]; 3],
    /// What the shader needs to look it up.
    pub(crate) rows: [[f32; 12]; 2],
    /// What throws a shadow into it, by where it is in the list.
    casters: Vec<usize>,
}

/// All slices for one picture.
#[derive(Default)]
pub(crate) struct Plan {
    pub(crate) slices: Vec<Slice>,
    /// For each light the first of its slices, and how many it has.
    pub(crate) of: Vec<[usize; 2]>,
    /// How many points each picture has across and down.
    size: u32,
    /// How many suns would need more pictures than there can be.
    pub(crate) left_out: u32,
}

/// Through what all of it is seen. The lens is as in the shader.
pub(crate) struct Seen<'a> {
    pub(crate) axes: &'a Axes,
    pub(crate) camera: &'a Camera,
    pub(crate) lens: [f32; 3],
    pub(crate) size: [u32; 2],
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
fn corners(one: &Ready, meshes: &Meshes, pushes: bool) -> Option<Corners> {
    let [least, most] = meshes.get(one.mesh)??.ends.map(|end| end.map(f64::from));
    let [at, x, y, z] = [0, 1, 2, 3].map(|row: usize| one.values[row].map(f64::from));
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

/// Which slices there are, and what is in each.
pub(crate) fn plan(
    lights: &[Light],
    seen: &Seen<'_>,
    ready: &[Ready],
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
    if suns.is_empty() || !ready.iter().any(|one| one.shadow) {
        return plan;
    }
    let [sx, sy, near] = seen.lens.map(f64::from);
    // The longer the lens, the less there is to see from the side of each slice.
    let times = (1.0 + 4.3 / sx).clamp(1.5, 3.0);
    let step = log2(times);
    let slice_at = |far: f64| (log2(far) / step).floor().clamp(-64.0, 63.0) as i32;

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
            _ => paints.pushes(one.paint),
        };
        pushing = Some((one.paint, pushes));
        corners(one, meshes, pushes)
    });
    let boxes: Vec<Option<Corners>> = boxes.collect();
    let mut used = 0_u128;
    for corners in boxes.iter().flatten() {
        let Some([z, nearest]) = within(corners, &planes) else {
            continue;
        };
        let size = [0, 1, 2].map(|i| (corners[7][i] - corners[0][i]).powi(2));
        let inside = [0, 1, 2].iter().all(|i| {
            let all = corners.map(|at| at[*i]);
            all.iter().any(|x| *x <= 0.0) && all.iter().any(|x| *x >= 0.0)
        });
        let least = sqrt(size.iter().sum()) * INSIDE;
        let first = if inside { least } else { -nearest };
        let from = slice_at(first.max(least).max(near));
        let to = slice_at((-z).max(near) / BAND).max(from);
        for k in from..=to {
            used |= 1 << (k + 64);
        }
    }
    let used: Vec<i32> = (-64..64).filter(|k| used >> (k + 64) & 1 == 1).collect();
    let count = suns.len().min(MOST / used.len().max(1));
    plan.left_out = (suns.len() - count) as u32;
    let layers = count * used.len();
    if layers == 0 {
        return plan;
    }
    // At least as many points as the picture has.
    let wide = seen.size[0].max(seen.size[1]);
    plan.size = wide.next_power_of_two().clamp(256, 4096);
    while plan.size > 256 && u64::from(plan.size).pow(2) * 4 * layers as u64 > ROOM {
        plan.size /= 2;
    }
    let half = f64::from(plan.size) / 2.0;

    for (light, axes) in suns.into_iter().take(count) {
        plan.of[light] = [plan.slices.len(), used.len()];
        let turn = axes.map(|axis| seen_from(seen.axes, axis).map(f64::from));
        let casters = boxes.iter().enumerate().filter(|(at, _)| ready[*at].shadow);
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
            let row = |i: usize, by: f64, more: f64| {
                let [x, y, z] = turn[i].map(|x| (x * by) as f32);
                [x, y, z, more as f32]
            };
            // Nothing is behind the last one.
            let end = if Some(k) == used.last() { 1e30 } else { to };
            let mut rows = [[0.0; 12]; 2];
            let looked_up = [
                row(0, 1.0 / point, half - middle[0] / point),
                row(1, -1.0 / point, half + middle[1] / point),
                row(2, 1.0 / deep, -last / deep),
            ];
            rows[0].copy_from_slice(looked_up.as_flattened());
            rows[1][..4].copy_from_slice(&[end, to * BAND, point, deep].map(|x| x as f32));
            let scale = (1.0 / reach) as f32;
            let input = [
                [scale, scale, 0.0, 1.0],
                [
                    0.0,
                    0.0,
                    (1.0 / deep) as f32,
                    ((middle[2] - last) / deep) as f32,
                ],
                [0.0; 4],
                [0.0; 4],
            ];
            plan.slices.push(Slice {
                input: flat(input),
                turn: [0, 1, 2].map(|i| row(i, 1.0, -middle[i])),
                rows,
                casters: within_it,
            });
        }
    }
    plan
}

fn flat(rows: [[f32; 4]; 4]) -> [f32; 16] {
    let mut all = [0.0; 16];
    all.copy_from_slice(rows.as_flattened());
    all
}

impl Plan {
    /// What the row of a sun says about its slices: the first, how many, and how wide the edge of a
    /// shadow gets for each metre.
    pub(crate) fn row_of(&self, light: usize) -> [f32; 3] {
        let [first, count] = self.of.get(light).copied().unwrap_or_default();
        [first as f32, count as f32, SUN as f32]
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

    /// Draws all slices. `rows` is what the shaders look up things in, of which only the first
    /// row is used. Gives whether the pictures are others than before.
    pub(crate) fn draw(
        &mut self,
        gpu: &Gpu,
        plan: &Plan,
        ready: &[Ready],
        meshes: &Meshes,
        paints: &Paints,
        rows: [&wgpu::Buffer; 4],
    ) -> bool {
        if plan.slices.is_empty() {
            return self.texture.take().is_some();
        }
        let texture = self.maps.of(gpu, plan.size, plan.slices.len() as u32);
        let is_new = self.texture.as_ref() != Some(&texture);
        self.texture = Some(texture.clone());

        let (mut inputs, mut things) = (Vec::new(), Vec::new());
        let mut runs: Vec<Vec<(PaintKey, MeshKey, Range<u32>)>> = Vec::new();
        for slice in &plan.slices {
            inputs.extend(bytes(&slice.input));
            inputs.resize(inputs.len().next_multiple_of(APART as usize), 0);
            let mut all: Vec<_> = slice.casters.iter().map(|at| &ready[*at]).collect();
            let key = |one: &Ready| {
                let paint = Some(one.paint).filter(|paint| paints.pushes(*paint));
                (paint.unwrap_or_default(), one.mesh, one.number)
            };
            kino_math::sort_by(&mut all, |a, b| key(a).cmp(&key(b)));
            let mut own: Vec<(PaintKey, MeshKey, Range<u32>)> = Vec::new();
            for one in all {
                let at = (things.len() as u64 / THING_BYTES) as u32;
                let (paint, mesh, _) = key(one);
                match own.last_mut() {
                    Some((p, m, rows)) if (*p, *m) == (paint, mesh) => rows.end = at + 1,
                    _ => own.push((paint, mesh, at..at + 1)),
                }
                let [place, x, y, z, ..] = one.values;
                let turned = |v: [f32; 3], more: f32| {
                    slice.turn.map(|[a, b, c, d]| {
                        a * v[0] + b * v[1] + c * v[2] + if more > 0.0 { d } else { 0.0 }
                    })
                };
                let values = [
                    turned(place, 1.0),
                    turned(x, 0.0),
                    turned(y, 0.0),
                    turned(z, 0.0),
                ];
                things.extend(bytes(values.as_flattened()));
                things.resize(things.len() + THING_BYTES as usize - 48, 0);
            }
            runs.push(own);
        }
        // Something has to be there.
        things.resize(things.len().max(THING_BYTES as usize), 0);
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

        let mut work = gpu.device.create_command_encoder(&Default::default());
        for (at, runs) in runs.iter().enumerate() {
            let view = texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer: at as u32,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let bindings = paints.bind(gpu, (input, at as u64 * APART), rows, None);
            let mut pass = work.begin_render_pass(&wgpu::RenderPassDescriptor {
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
            pass.set_bind_group(0, &bindings, &[]);
            pass.set_vertex_buffer(1, casters.slice(..));
            let mut now = None;
            for (paint, mesh, rows) in runs {
                if now != Some(*paint) {
                    pass.set_pipeline(&paints.places(gpu, *paint, Draws::Depth));
                    now = Some(*paint);
                }
                meshes.draw(&mut pass, *mesh, rows.clone());
            }
        }
        gpu.queue.submit([work.finish()]);
        is_new
    }
}
