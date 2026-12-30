//! Draws the fog over a picture, once everything else is there.

use std::cell::RefCell;
use std::f64::consts::LN_2;
use std::rc::Rc;

use kino_frame::{Behind, Fog, Light, Moment, Sky};
use kino_gpu::{Gpu, wgpu};
use kino_math::{cos, sin, unit};

use crate::around::{self, Around};
use crate::lamps::sent;
use crate::paints::shader;
use crate::scene_pass::{Axes, bytes};
use crate::sky::pipeline;

/// How much of a fog is where, for all who have to know it.
pub(crate) const WAYS: &str = kino_shade::wgsl!("fog_ways.wgsl");
const INPUT: u64 = (8 + 2 * Sky::MOST as u64) * 16;
/// What is drawn that says how much is left of what is behind everything.
const LEFT: wgpu::TextureFormat = wgpu::TextureFormat::R16Float;

struct Tools {
    layout: wgpu::BindGroupLayout,
    /// One that has a color, and one that lets what is behind everything through.
    pipelines: [wgpu::RenderPipeline; 2],
    left: wgpu::RenderPipeline,
    /// Where nothing is known of where the light comes from.
    none: wgpu::TextureView,
    sampler: wgpu::Sampler,
}

/// The fog of one picture.
#[derive(Default)]
pub(crate) struct Drawn {
    /// What draws it, for pictures with one sample at every point and with more. It is there as
    /// soon as there is a fog.
    tools: Rc<RefCell<[Option<Tools>; 2]>>,
    input: Option<wgpu::Buffer>,
}

/// The light that a fog has when nobody said its color.
pub(crate) struct Lit<'a> {
    /// Where it comes from, when that is not the same everywhere.
    pub sky: Option<&'a Around>,
    /// How much it is, where 1 is white, and by how many degrees it is turned to the right.
    pub much: [f32; 3],
    pub turn: f64,
}

/// What a white surface sends of the light of each sun, the brightest first, and the way to it. A
/// card has room for so many, and nobody would see more.
fn suns_of(moment: &Moment) -> Vec<[f32; 8]> {
    let suns = moment.lights.iter().filter_map(|light| {
        let Light::Sun {
            toward, lux, color, ..
        } = light
        else {
            return None;
        };
        let [x, y, z] = unit(toward.map(f64::from))?.map(|x| x as f32);
        let [r, g, b] = sent(*lux, *color, moment.camera.white())?;
        (*lux > 0.0).then_some((*lux, [x, y, z, 0.0, r, g, b, 0.0]))
    });
    let mut suns: Vec<_> = suns.collect();
    suns.sort_by(|a, b| b.0.total_cmp(&a.0));
    suns.truncate(Sky::MOST);
    suns.into_iter().map(|(_, sun)| sun).collect()
}

/// What draws the fog over a picture, and what draws how much is left of what is behind
/// everything.
pub(crate) struct Ready {
    pub(crate) over: wgpu::RenderPipeline,
    pub(crate) left: wgpu::RenderPipeline,
    pub(crate) group: wgpu::BindGroup,
}

impl Drawn {
    /// One for other pictures of the same format.
    pub fn another(&self) -> Self {
        Self {
            tools: Rc::clone(&self.tools),
            ..Self::default()
        }
    }

    /// Gets everything ready. `axes` are those of the camera, and `lens` is what one metre takes up
    /// of half the picture one metre ahead, and the nearest distance.
    pub fn ready(
        &mut self,
        gpu: &Gpu,
        how: (wgpu::TextureFormat, u32),
        (moment, fog): (&Moment, &Fog),
        (axes, lens): (&Axes, [f32; 3]),
        (depth, lit): (&wgpu::TextureView, Lit<'_>),
    ) -> Ready {
        let mut tools = self.tools.borrow_mut();
        let tools = tools[usize::from(how.1 > 1)].get_or_insert_with(|| Tools::new(gpu, how));
        let input = self.input.get_or_insert_with(|| {
            gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("fog"),
                size: INPUT,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        // The last step of a picture puts a color of its own where this only hides.
        let is_own = fog.color.is_some();
        let suns = if is_own { Vec::new() } else { suns_of(moment) };
        let glow = fog.sun_glow.clamp(0.0, 1.0);
        let [x, y, z] = lit.much;
        let falloff = fog.falloff.map_or(0.0, |half| LN_2 / half.max(1e-6));
        let turn = lit.turn.to_radians();
        let high = fog.height - moment.camera.place.at[1];
        let mut numbers = Vec::new();
        for (axis, more) in axes.iter().zip(lens) {
            numbers.extend(axis.map(|x| x as f32));
            numbers.push(more);
        }
        numbers.extend([fog.density, high, falloff, fog.start].map(|x| x as f32));
        numbers.extend([x, y, z, fog.max as f32]);
        let around = lit.sky.filter(|_| !is_own);
        let has_sky = f32::from(u8::from(around.is_some()));
        numbers.extend([cos(turn) as f32, sin(turn) as f32, has_sky, 0.0]);
        numbers.extend([glow as f32, suns.len() as f32, fog.ahead as f32, 0.0]);
        numbers.extend(suns.as_flattened());
        gpu.queue.write_buffer(input, 0, &bytes(&numbers));
        let around = around.map_or(&tools.none, |is| &is.mirrored);
        let view = wgpu::BindingResource::TextureView;
        let all = [
            input.as_entire_binding(),
            view(depth),
            view(around),
            wgpu::BindingResource::Sampler(&tools.sampler),
        ];
        let entry = |(binding, resource)| wgpu::BindGroupEntry { binding, resource };
        let entries: Vec<_> = (0..).zip(all).map(entry).collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fog"),
            layout: &tools.layout,
            entries: &entries,
        });
        // What fades away in front of a color of the screen becomes that color.
        let fades = is_own || matches!(moment.background, Behind::Screen(_));
        Ready {
            over: tools.pipelines[usize::from(fades)].clone(),
            left: tools.left.clone(),
            group,
        }
    }
}

impl Tools {
    fn new(gpu: &Gpu, (format, samples): (wgpu::TextureFormat, u32)) -> Self {
        let all = [
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Depth,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: samples > 1,
            },
            around::CUBE,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ];
        let entry = |(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let entries: Vec<_> = (0..).zip(all).map(entry).collect();
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("fog"),
                entries: &entries,
            });
        let less = |src_factor| wgpu::BlendComponent {
            src_factor,
            dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
            operation: wgpu::BlendOperation::Add,
        };
        let over = wgpu::BlendState {
            color: less(wgpu::BlendFactor::One),
            alpha: less(wgpu::BlendFactor::One),
        };
        let fades = wgpu::BlendState {
            color: less(wgpu::BlendFactor::Zero),
            alpha: less(wgpu::BlendFactor::Zero),
        };
        // Of a point where two things meet, each part is as far away as what is there. Without
        // that there would be a bright line around what stands in front of the fog.
        let text = [WAYS, kino_shade::wgsl!("fog.wgsl")].concat();
        let (text, point) = match samples {
            1 => (text, "kino_seen"),
            _ => (
                text.replace("depth_2d", "depth_multisampled_2d"),
                "kino_seen_often",
            ),
        };
        let shader = shader(gpu, "fog", text);
        let pipelines = [over, fades].map(|blend| {
            let target = wgpu::ColorTargetState {
                blend: Some(blend),
                ..format.into()
            };
            pipeline(gpu, &shader, &layout, (point, (target, true, samples), &[]))
        });
        let count = [("kino_samples", f64::from(samples))];
        let left = pipeline(
            gpu,
            &shader,
            &layout,
            ("kino_left", (LEFT.into(), true, 1), &count),
        );
        Self {
            layout,
            pipelines,
            left,
            none: around::none(gpu),
            sampler: around::evenly(gpu),
        }
    }
}
