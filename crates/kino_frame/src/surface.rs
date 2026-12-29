/// Which program says what a surface is like at each point: whoever makes it chooses the key.
/// 0 is the one that leaves everything as the material says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct PaintKey(pub u64);

/// What a surface is like, and nothing about light. The words are those of OpenPBR Surface 1.1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    /// How much light it sends back, from 0 to 1.
    pub base_color: [f32; 3],
    /// 0 is something like plastic, 1 is metal.
    pub metalness: f32,
    /// How much its reflections are blurred, from 0 to 1.
    pub roughness: f32,
    /// How rough what lies below the reflections is, from 0 to 1.
    pub diffuse_roughness: f32,
    /// How strong its reflections are, where 1 is what `ior` says.
    pub specular_weight: f32,
    /// How much slower light is in it.
    pub ior: f32,
    /// How much of it is covered with a clear coat, from 0 to 1.
    pub coat_weight: f32,
    /// How much the reflections of the coat are blurred, from 0 to 1.
    pub coat_roughness: f32,
    /// How much slower light is in the coat.
    pub coat_ior: f32,
    /// How much darker it gets because the coat keeps light in, from 0 to 1.
    pub coat_darkening: f32,
    /// The light it makes itself, in cd/m².
    pub emission: [f32; 3],
    /// Below 0.5 nothing is there. Nothing can be seen through a little yet.
    pub opacity: f32,
}

impl Default for Surface {
    /// Grey plastic.
    fn default() -> Self {
        Self {
            base_color: [0.5; 3],
            metalness: 0.0,
            roughness: 0.3,
            diffuse_roughness: 0.0,
            specular_weight: 1.0,
            ior: 1.5,
            coat_weight: 0.0,
            coat_roughness: 0.0,
            coat_ior: 1.6,
            coat_darkening: 1.0,
            emission: [0.0; 3],
            opacity: 1.0,
        }
    }
}

impl Surface {
    /// All numbers in the order of the fields, which is how a graphics card gets them.
    #[must_use]
    pub fn numbers(&self) -> [f32; 16] {
        let ([r, g, b], [x, y, z]) = (self.base_color, self.emission);
        let coat = [self.coat_weight, self.coat_roughness, self.coat_ior];
        let mut all = [r, g, b, self.metalness, self.roughness].into_iter();
        let below = [self.diffuse_roughness, self.specular_weight, self.ior];
        let last = [self.coat_darkening, x, y, z, self.opacity];
        let mut rest = below.into_iter().chain(coat).chain(last);
        std::array::from_fn(|_| all.next().or_else(|| rest.next()).unwrap_or_default())
    }
}
