use std::cell::RefCell;
use std::collections::BTreeMap;

use kino_frame::{Maps, PictureKey, PictureKind, PictureShape, Repeat, Slot, Take};
use kino_gpu::{Gpu, wgpu};
use kino_math::color::Space;

type List = Vec<(PictureKey, Repeat)>;

/// The pictures that are on the card, or on their way there.
#[derive(Default)]
pub struct Pictures {
    all: BTreeMap<PictureKey, OnCard>,
    /// What the shaders see of several together. They change when one of them does.
    groups: RefCell<BTreeMap<List, wgpu::BindGroup>>,
    /// Goes up when something changes about one of them.
    version: u64,
}

enum OnCard {
    Waiting(Texture),
    Ready(Texture),
    Wrong,
}

struct Texture {
    shape: PictureShape,
    texture: wgpu::Texture,
    /// So many of its largest levels are too large for the card.
    left_out: u32,
}

impl Pictures {
    /// Makes room for a picture. Gives how large it is there: one that is too large for the card
    /// begins with the first level that is not. Whatever had this key is gone.
    pub fn start(&mut self, gpu: &Gpu, key: PictureKey, shape: PictureShape) -> [u32; 2] {
        let most = gpu.device.limits().max_texture_dimension_2d;
        let fits = |level: &u32| shape.level(*level).iter().all(|side| *side <= most);
        let left_out = (0..shape.levels()).find(fits).unwrap_or(0);
        let [width, height] = shape.level(left_out);
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: extent([width, height]),
            mip_level_count: shape.levels() - left_out,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: match shape.kind {
                PictureKind::Curved8 => wgpu::TextureFormat::Rgba8UnormSrgb,
                PictureKind::Flat8 => wgpu::TextureFormat::Rgba8Unorm,
                PictureKind::Light16f => wgpu::TextureFormat::Rgba16Float,
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let texture = Texture {
            shape,
            texture,
            left_out,
        };
        self.change(key, Some(OnCard::Waiting(texture)));
        [width, height]
    }

    /// Whole rows of one of its levels. Gives `false` when they are none of a picture that is on
    /// its way.
    pub fn rows(
        &mut self,
        gpu: &Gpu,
        key: PictureKey,
        level: u32,
        first: u32,
        bytes: &[u8],
    ) -> bool {
        let Some(OnCard::Waiting(to)) = self.all.get(&key) else {
            return false;
        };
        let ([width, height], row) = (to.shape.level(level), to.shape.row(level));
        let rows = (bytes.len() / row) as u32;
        let fits = first.checked_add(rows).is_some_and(|end| end <= height);
        if !fits || level >= to.shape.levels() || !bytes.len().is_multiple_of(row) {
            return false;
        }
        if level >= to.left_out && rows > 0 {
            let to = wgpu::TexelCopyTextureInfo {
                texture: &to.texture,
                mip_level: level - to.left_out,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: first,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            };
            let layout = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row as u32),
                rows_per_image: None,
            };
            gpu.queue
                .write_texture(to, bytes, layout, extent([width, rows]));
            // Otherwise it keeps all of them until something is drawn.
            gpu.queue.submit([]);
        }
        true
    }

    /// From now on the picture is there, or it cannot be used.
    pub fn end(&mut self, key: PictureKey, fine: bool) {
        let there = self.change(key, None);
        let is = match there {
            Some(OnCard::Waiting(texture) | OnCard::Ready(texture)) if fine => {
                OnCard::Ready(texture)
            }
            _ => OnCard::Wrong,
        };
        self.change(key, Some(is));
    }

    /// Takes all others off the card.
    pub fn keep(&mut self, wanted: impl Fn(PictureKey) -> bool) {
        let others: Vec<_> = self
            .all
            .keys()
            .copied()
            .filter(|key| !wanted(*key))
            .collect();
        for key in others {
            if let Some(OnCard::Waiting(is) | OnCard::Ready(is)) = self.change(key, None) {
                // A browser keeps what is only dropped until it clears away.
                is.texture.destroy();
            }
        }
    }

    /// How many are ready.
    #[must_use]
    pub fn ready(&self) -> usize {
        let ready = |one: &&OnCard| matches!(one, OnCard::Ready(_));
        self.all.values().filter(ready).count()
    }

    pub(crate) fn version(&self) -> u64 {
        self.version
    }

    fn change(&mut self, key: PictureKey, to: Option<OnCard>) -> Option<OnCard> {
        self.version += 1;
        self.groups
            .borrow_mut()
            .retain(|list, _| list.iter().all(|(one, _)| *one != key));
        match to {
            Some(to) => self.all.insert(key, to),
            None => self.all.remove(&key),
        }
    }

    /// The pictures of a surface as the shaders see them.
    pub(crate) fn group(
        &self,
        gpu: &Gpu,
        blank: &Blank,
        list: &[(PictureKey, Repeat)],
    ) -> wgpu::BindGroup {
        if let Some(group) = self.groups.borrow().get(list) {
            return group.clone();
        }
        let view = |at: usize| match list.get(at).and_then(|(key, _)| self.all.get(key)) {
            Some(OnCard::Ready(is)) => is.texture.create_view(&Default::default()),
            _ => blank.view.clone(),
        };
        let views: [_; Maps::MOST] = std::array::from_fn(view);
        let textures = views.iter().map(wgpu::BindingResource::TextureView);
        let samplers = (0..Maps::MOST).map(|at| {
            let repeat = list.get(at).map_or(Repeat::Repeat, |(_, repeat)| *repeat);
            wgpu::BindingResource::Sampler(&blank.samplers[repeat as usize])
        });
        let entries: Vec<_> = (0..)
            .zip(textures.chain(samplers))
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pictures"),
            layout: &blank.layout,
            entries: &entries,
        });
        let mut groups = self.groups.borrow_mut();
        groups.insert(list.to_vec(), group.clone());
        group
    }

    /// A row of `kino_takes`. `None` when the surface itself says it as long as the picture is not
    /// there. `uvs` is whether the shape has coordinates.
    pub(crate) fn take(&self, maps: &Maps, take: &Take, uvs: bool) -> Option<[u32; 12]> {
        let (key, repeat) = maps.pictures.get(take.picture)?;
        let color = matches!(take.slot, Slot::BaseColor | Slot::EmissionColor);
        let (is, space) = match self.all.get(key) {
            Some(OnCard::Ready(is)) => (0, is.shape.space),
            Some(OnCard::Wrong) if color => (2, None),
            _ if color || matches!(take.slot, Slot::BaseWeight | Slot::Luminance) => (1, None),
            _ => return None,
        };
        let primaries = match space {
            None | Some(Space::Acescg) => 0,
            Some(Space::Srgb | Space::Linear) => 1,
            Some(Space::P3) => 2,
        };
        let yes = |is: bool, bit: u32| u32::from(is) << bit;
        let bits = take.slot as u32
            | (take.picture as u32) << 4
            | take.channel << 8
            | yes(take.sides || !uvs, 11)
            | yes(take.green_down, 12)
            | yes(*repeat == Repeat::Mirror, 13)
            | yes(space.is_some(), 14)
            | primaries << 15
            | is << 17;
        let [r, g, b] = take.instead.map(f32::to_bits);
        let [[a, c, x], [d, e, y]] = take.from.map(|row| row.map(f32::to_bits));
        Some([r, g, b, bits, a, c, x, 0, d, e, y, 0])
    }
}

/// What all pictures have in common.
pub(crate) struct Blank {
    pub(crate) layout: wgpu::BindGroupLayout,
    /// Stands where there is no picture.
    view: wgpu::TextureView,
    /// In the order of [`Repeat`].
    samplers: [wgpu::Sampler; 3],
}

impl Blank {
    pub(crate) fn new(gpu: &Gpu) -> Self {
        let picture = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let most = Maps::MOST as u32;
        let entries: Vec<_> = (0..2 * most)
            .map(|binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: if binding < most { picture } else { sampler },
                count: None,
            })
            .collect();
        let layout = wgpu::BindGroupLayoutDescriptor {
            label: Some("pictures"),
            entries: &entries,
        };
        let blank = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("no picture"),
            size: extent([1, 1]),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let sampler = |mode| {
            gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: 16,
                ..Default::default()
            })
        };
        Self {
            layout: gpu.device.create_bind_group_layout(&layout),
            view: blank.create_view(&Default::default()),
            samplers: [
                wgpu::AddressMode::Repeat,
                wgpu::AddressMode::MirrorRepeat,
                wgpu::AddressMode::ClampToEdge,
            ]
            .map(sampler),
        }
    }
}

fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// The primaries of others in ours, for the shaders.
pub(crate) fn primaries() -> String {
    let matrix = |name: &str, space: Space| {
        let columns = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let numbers = columns.map(|one| space.to_acescg(one).map(|x| format!("{x:.9}")).join(", "));
        format!("const {name} = mat3x3f({});\n", numbers.join(", "))
    };
    matrix("kino_SRGB", Space::Linear) + &matrix("kino_P3", Space::P3)
}
