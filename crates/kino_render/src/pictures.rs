use std::cell::RefCell;
use std::collections::BTreeMap;

use kino_frame::{Maps, PictureKey, PictureKind, PictureShape, Repeat, Slot, Take};
use kino_gpu::{Gpu, wgpu};
use kino_math::color::Space;

use crate::Levels;

/// Which pictures, and from which of their levels on.
type List = Vec<(PictureKey, Repeat, u32)>;

/// The pictures that are on the card, or on their way there. Each has all of its levels from
/// some size on: the larger ones only come when something needs them.
#[derive(Default)]
pub struct Pictures {
    all: BTreeMap<PictureKey, OnCard>,
    /// What the shaders see of several together. They change when one of them does.
    groups: RefCell<BTreeMap<List, wgpu::BindGroup>>,
    /// What is drawn now looks up nothing finer than this, so that it does not matter what else
    /// is there.
    seen: RefCell<Levels>,
    /// Goes up when something changes about one of them, but not with every level.
    version: u64,
}

enum OnCard {
    Here(Texture),
    Wrong,
}

struct Texture {
    shape: PictureShape,
    texture: wgpu::Texture,
    /// Its largest level.
    base: u32,
    /// Which of its levels are whole, one bit for each.
    whole: u32,
}

impl Texture {
    /// Where this level begins.
    fn at(&self, level: u32) -> wgpu::TexelCopyTextureInfo<'_> {
        wgpu::TexelCopyTextureInfo {
            mip_level: level - self.base,
            ..self.texture.as_image_copy()
        }
    }

    /// The first level from which on all of them are there.
    fn first(&self) -> Option<u32> {
        let levels = self.shape.levels();
        let there = (0..levels)
            .rev()
            .take_while(|level| self.whole >> level & 1 == 1);
        there.last()
    }
}

impl Pictures {
    /// The first level of a picture that this card can have.
    #[must_use]
    pub fn largest(gpu: &Gpu, shape: &PictureShape) -> u32 {
        let most = gpu.device.limits().max_texture_dimension_2d;
        let fits = |level: &u32| shape.level(*level).iter().all(|side| *side <= most);
        (0..shape.levels()).find(fits).unwrap_or(0)
    }

    /// Makes room for all levels of a picture from `level` on, which has to be one that the card
    /// can have. When it is there already it only gets larger or smaller, and keeps what it has.
    pub fn start(&mut self, gpu: &Gpu, key: PictureKey, shape: PictureShape, level: u32) {
        let base = level.min(shape.levels() - 1);
        let old = match self.all.remove(&key) {
            Some(OnCard::Here(old)) if old.shape == shape => Some(old),
            _ => None,
        };
        if old.as_ref().is_some_and(|old| old.base == base) {
            self.all.extend(old.map(|old| (key, OnCard::Here(old))));
            return;
        }
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: extent(shape.level(base)),
            mip_level_count: shape.levels() - base,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: match shape.kind {
                PictureKind::Curved8 => wgpu::TextureFormat::Rgba8UnormSrgb,
                PictureKind::Flat8 => wgpu::TextureFormat::Rgba8Unorm,
                PictureKind::Light16f => wgpu::TextureFormat::Rgba16Float,
                PictureKind::Light9e5 => wgpu::TextureFormat::Rgb9e5Ufloat,
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let mut new = Texture {
            shape,
            texture,
            base,
            whole: 0,
        };
        let was_ready = old.as_ref().is_some_and(|old| old.first().is_some());
        if let Some(old) = old {
            let mut work = gpu.device.create_command_encoder(&Default::default());
            for level in base.max(old.base)..shape.levels() {
                if old.whole >> level & 1 == 0 {
                    continue;
                }
                work.copy_texture_to_texture(
                    old.at(level),
                    new.at(level),
                    extent(shape.level(level)),
                );
                new.whole |= 1 << level;
            }
            gpu.queue.submit([work.finish()]);
            // A browser keeps what is only dropped until it clears away.
            old.texture.destroy();
        }
        self.version += u64::from(!was_ready || new.first().is_none());
        self.forget_groups(key);
        self.all.insert(key, OnCard::Here(new));
    }

    /// Whole rows of one of its levels, one piece after the other from the top on. Gives `false`
    /// when they are none of a picture that is on its way. Those of a level that is too large for
    /// the room it has are not needed.
    pub fn rows(
        &mut self,
        gpu: &Gpu,
        key: PictureKey,
        level: u32,
        first: u32,
        bytes: &[u8],
    ) -> bool {
        let Some(OnCard::Here(to)) = self.all.get_mut(&key) else {
            return false;
        };
        let ([width, height], row) = (to.shape.level(level), to.shape.row(level));
        let rows = (bytes.len() / row) as u32;
        let end = first.checked_add(rows).filter(|end| *end <= height);
        let fits = end.is_some() && level < to.shape.levels();
        if !fits || !bytes.len().is_multiple_of(row) {
            return false;
        }
        if level < to.base || rows == 0 {
            return true;
        }
        let texture = wgpu::TexelCopyTextureInfo {
            origin: wgpu::Origin3d {
                x: 0,
                y: first,
                z: 0,
            },
            ..to.at(level)
        };
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row as u32),
            rows_per_image: None,
        };
        gpu.queue
            .write_texture(texture, bytes, layout, extent([width, rows]));
        // Otherwise it keeps all of them until something is drawn.
        gpu.queue.submit([]);
        if end == Some(height) {
            let was_ready = to.first().is_some();
            to.whole |= 1 << level;
            if !was_ready && to.first().is_some() {
                self.version += 1;
                self.forget_groups(key);
            }
        }
        true
    }

    /// This one cannot be used.
    pub fn is_wrong(&mut self, key: PictureKey) {
        self.take_away(key);
        self.version += 1;
        self.all.insert(key, OnCard::Wrong);
    }

    /// The first level from which on all of them are there. `None` as long as there is nothing to
    /// see of it.
    #[must_use]
    pub fn first(&self, key: PictureKey) -> Option<u32> {
        match self.all.get(&key)? {
            OnCard::Here(is) => is.first(),
            OnCard::Wrong => None,
        }
    }

    /// The level from which on there is room for it.
    #[must_use]
    pub fn room(&self, key: PictureKey) -> Option<u32> {
        match self.all.get(&key)? {
            OnCard::Here(is) => Some(is.base),
            OnCard::Wrong => None,
        }
    }

    /// How many bytes all of them have on the card.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        let of = |one: &OnCard| match one {
            OnCard::Here(is) => is.shape.bytes_from(is.base),
            OnCard::Wrong => 0,
        };
        self.all.values().map(of).sum()
    }

    /// What is drawn from now on looks up nothing finer than these levels. One that is not named
    /// is seen as fine as it is there.
    pub fn see(&self, levels: Levels) {
        *self.seen.borrow_mut() = levels;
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
            self.take_away(key);
        }
    }

    /// How many can be seen.
    #[must_use]
    pub fn ready(&self) -> usize {
        let ready = |one: &&OnCard| matches!(one, OnCard::Here(is) if is.first().is_some());
        self.all.values().filter(ready).count()
    }

    pub(crate) fn version(&self) -> u64 {
        self.version
    }

    fn take_away(&mut self, key: PictureKey) {
        self.version += 1;
        self.forget_groups(key);
        if let Some(OnCard::Here(is)) = self.all.remove(&key) {
            // A browser keeps what is only dropped until it clears away.
            is.texture.destroy();
        }
    }

    fn forget_groups(&self, key: PictureKey) {
        let mut groups = self.groups.borrow_mut();
        groups.retain(|list, _| list.iter().all(|(one, ..)| *one != key));
    }

    /// One of them as it is drawn now, and from which of its levels on. `None` as long as there is
    /// nothing to see of it.
    pub(crate) fn alone(&self, key: PictureKey) -> Option<(u32, wgpu::TextureView)> {
        let level = self.level(key)?;
        let Some(OnCard::Here(is)) = self.all.get(&key) else {
            return None;
        };
        let view = is.texture.create_view(&wgpu::TextureViewDescriptor {
            base_mip_level: level - is.base,
            ..Default::default()
        });
        Some((level, view))
    }

    /// From which of its levels on it is drawn now.
    fn level(&self, key: PictureKey) -> Option<u32> {
        let first = self.first(key)?;
        let seen = self.seen.borrow();
        Some(seen.get(&key).map_or(first, |level| first.max(*level)))
    }

    /// The pictures of a surface as the shaders see them.
    pub(crate) fn group(
        &self,
        gpu: &Gpu,
        blank: &Blank,
        list: &[(PictureKey, Repeat)],
    ) -> wgpu::BindGroup {
        let list: List = list
            .iter()
            .map(|(key, repeat)| (*key, *repeat, self.level(*key).unwrap_or(0)))
            .collect();
        if let Some(group) = self.groups.borrow().get(&list) {
            return group.clone();
        }
        let view = |at: usize| match list.get(at).and_then(|(key, ..)| self.all.get(key)) {
            Some(OnCard::Here(is)) if is.first().is_some() => {
                is.texture.create_view(&wgpu::TextureViewDescriptor {
                    base_mip_level: list[at].2 - is.base,
                    ..Default::default()
                })
            }
            _ => blank.view.clone(),
        };
        let views: [_; Maps::MOST] = std::array::from_fn(view);
        let textures = views.iter().map(wgpu::BindingResource::TextureView);
        let samplers = (0..Maps::MOST).map(|at| {
            let repeat = list
                .get(at)
                .map_or(Repeat::Repeat, |(_, repeat, _)| *repeat);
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
        groups.insert(list, group.clone());
        group
    }

    /// A row of `kino_takes`. `None` when the surface itself says it as long as the picture is not
    /// there. `uvs` is whether the shape has coordinates.
    pub(crate) fn take(&self, maps: &Maps, take: &Take, uvs: bool) -> Option<[u32; 12]> {
        let (key, repeat) = maps.pictures.get(take.picture)?;
        let color = matches!(take.slot, Slot::BaseColor | Slot::EmissionColor);
        let (is, space) = match self.all.get(key) {
            Some(OnCard::Here(is)) if is.first().is_some() => (0, is.shape.space),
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
