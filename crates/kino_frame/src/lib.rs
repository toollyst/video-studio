//! One moment of a scene, in plain values: what is where, the light, and the camera.
//!
//! These are the words in which the half that knows projects tells the half that draws what
//! to draw. Neither files nor graphics cards appear here.
//!
//! x points right, y up, and a camera looks along its own −z. Lengths are in metres. Colours
//! are linear, with the primaries of sRGB.

mod camera;
mod fingerprint;

pub use camera::Camera;
use kino_math::Mat3;

/// Everything there is to see at one moment, and from where.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moment {
    /// What can be seen.
    pub things: Vec<Thing>,
    /// What lights it.
    pub lights: Vec<Light>,
    /// Where it is seen from.
    pub camera: Camera,
    /// The colour behind everything, as it ends up in the picture: 0 is black, 1 is white.
    pub background: [f32; 3],
}

/// Where something is, how it is turned and how large it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// Its origin.
    pub at: [f64; 3],
    /// Where its own axes point and how long they are.
    pub turn: Mat3,
}

/// Which shape: whoever makes the shape chooses the key. A changed shape needs a new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MeshKey(pub u64);

/// One shape at one place.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    /// Tells it from every other thing in the same moment.
    pub number: u32,
    /// Its shape.
    pub mesh: MeshKey,
    /// Where it is.
    pub place: Place,
    /// How much of the red, green and blue light it sends back, from 0 to 1.
    pub color: [f32; 3],
    /// Whether it is in the picture at all.
    pub seen: bool,
}

/// Something that lights a scene. `lux` is how much of it falls on a surface that faces it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    /// From one direction, the same everywhere.
    Sun {
        /// The way from the things to the sun. Its length does not matter.
        toward: [f32; 3],
        /// How bright. A clear noon has about 100,000.
        lux: f32,
        /// Its colour.
        color: [f32; 3],
    },
    /// The same from all around.
    Around {
        /// How bright.
        lux: f32,
        /// Its colour.
        color: [f32; 3],
    },
}
