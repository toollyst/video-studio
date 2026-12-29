use kino_math::color::Space;

/// Which picture, made ready for which use: whoever makes it chooses the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PictureKey(pub u64);

/// How a point of a picture is kept. There are always red, green, blue and opacity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureKind {
    /// One byte each, along the curve of sRGB.
    Curved8,
    /// One byte each, from 0 to 1.
    Flat8,
    /// A float of 16 bits each.
    Light16f,
    /// Light without how opaque it is: 9 bits each, and 5 for one exponent of all three.
    Light9e5,
}

/// How large a picture is and what its numbers mean. Its levels follow from that: the largest
/// first, each next one half as large, down to a single point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureShape {
    /// Width and height of the largest level.
    pub size: [u32; 2],
    /// How a point is kept.
    pub kind: PictureKind,
    /// What its colors are, and nothing when they are no colors.
    pub space: Option<Space>,
}

impl PictureShape {
    /// What the numbers of a picture of a whole sky are to be multiplied with. Then it gives a
    /// level floor one lux. The sun in it would be too bright without that.
    pub const SKY: f32 = 16.0;

    /// How many levels there are.
    #[must_use]
    pub fn levels(&self) -> u32 {
        self.size[0].max(self.size[1]).max(1).ilog2() + 1
    }

    /// The size of one of them.
    #[must_use]
    pub fn level(&self, level: u32) -> [u32; 2] {
        self.size
            .map(|side| side.checked_shr(level).unwrap_or(0).max(1))
    }

    /// How many bytes a row of it has.
    #[must_use]
    pub fn row(&self, level: u32) -> usize {
        let point = if self.kind == PictureKind::Light16f {
            8
        } else {
            4
        };
        point * self.level(level)[0] as usize
    }

    /// How many bytes all levels have together.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.bytes_from(0) as usize
    }

    /// How many bytes all of them have together from this one on.
    #[must_use]
    pub fn bytes_from(&self, level: u32) -> u64 {
        let of = |level| self.row(level) as u64 * u64::from(self.level(level)[1]);
        (level..self.levels()).map(of).sum()
    }
}

/// What is beside the edges of a picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Repeat {
    /// The same once more.
    #[default]
    Repeat,
    /// The same, every other time mirrored.
    Mirror,
    /// The color of the edge.
    Edge,
}

/// The values of a surface that a picture can say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Slot {
    BaseWeight,
    BaseColor,
    DiffuseRoughness,
    Metalness,
    SpecularWeight,
    Roughness,
    Ior,
    CoatWeight,
    CoatRoughness,
    CoatIor,
    CoatDarkening,
    Luminance,
    EmissionColor,
    Normal,
    Opacity,
}

/// The pictures on a surface.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Maps {
    /// Each only once. There are at most [`Maps::MOST`].
    pub pictures: Vec<(PictureKey, Repeat)>,
    /// What is taken out of them.
    pub takes: Vec<Take>,
}

impl Maps {
    /// So many pictures can be on one surface.
    pub const MOST: usize = 8;
}

/// One value that comes from a picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Take {
    /// Which value.
    pub slot: Slot,
    /// What the surface has there while the picture is not ready: what it multiplies, since the
    /// surface itself has 1 there. Only the weight, the brightness and the two colors need it.
    pub instead: [f32; 3],
    /// Which of the pictures.
    pub picture: usize,
    /// From a place on the surface, with (0, 0) in the middle of the picture, to the place in the
    /// picture, counted from its middle: two rows of a matrix with three columns.
    pub from: [[f32; 3]; 2],
    /// 0 to 3 for red, green, blue and opacity, or [`Take::ALL`].
    pub channel: u32,
    /// From three sides, measured in metres, and not by the coordinates of the shape. Nothing is
    /// in the middle then: (0, 0) is the top left of the picture.
    pub sides: bool,
    /// Whether green points down in a picture of normals.
    pub green_down: bool,
}

impl Take {
    /// All three colors.
    pub const ALL: u32 = 4;
}
