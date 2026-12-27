//! One moment of a scene, in plain values: what is where, the light, and the camera.
//!
//! These are the words in which the half that knows projects tells the half that draws what
//! to draw. Neither files nor graphics cards appear here.
//!
//! x points right, y up, and a camera looks along its own −z. Lengths are in metres. Colours
//! are how much light that is, in the primaries of ACEScg.

use std::fmt;
use std::sync::Arc;

mod camera;
mod fingerprint;
mod finish;
mod picture;
mod sound;
mod surface;

pub use camera::{Camera, Flat};
pub use finish::{Finish, Transform};
use kino_math::Mat3;
pub use picture::{Maps, PictureKey, PictureKind, PictureShape, Repeat, Slot, Take};
pub use sound::{Heard, Joined, Sounding};
pub use surface::{PaintKey, Surface};

/// Everything there is to see at one moment, and from where. How it is split into what stands
/// still and what does not makes no difference: two are the same when they show the same.
#[derive(Clone, Default)]
pub struct Moment {
    /// What can be seen and may be different at another moment.
    pub things: Vec<Thing>,
    /// What can be seen and is the same at any moment. As long as nothing of it was changed it
    /// is the same `Arc`. Both are in the order of their numbers when both have some.
    pub still: Arc<Vec<Thing>>,
    /// What lights it.
    pub lights: Vec<Light>,
    /// Where it is seen from.
    pub camera: Camera,
    /// What is behind everything.
    pub background: Behind,
    /// How the light becomes a picture.
    pub finish: Finish,
}

impl Moment {
    /// Everything that can be seen, in the order of the numbers.
    pub fn all(&self) -> impl Iterator<Item = &Thing> + Clone {
        let mut things = self.things.iter().peekable();
        let mut still = self.still.iter().peekable();
        std::iter::from_fn(move || match (things.peek(), still.peek()) {
            (Some(one), Some(other)) if other.number < one.number => still.next(),
            (Some(_), _) => things.next(),
            _ => still.next(),
        })
    }
}

/// How bright white is: a camera set for a sunny day, exposure value 15 at ISO 100. The 1.2
/// is the usual allowance for what a lens keeps for itself. The shader has the same number.
pub const WHITE: f64 = 1.2 * 32768.0;

/// Written as if there was one list of things, because [`Moment::fingerprint`] is made of this.
impl fmt::Debug for Moment {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        struct All<'a>(&'a Moment);
        impl fmt::Debug for All<'_> {
            fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.debug_list().entries(self.0.all()).finish()
            }
        }
        // Whoever adds a field has to say here what it looks like.
        let Self {
            things: _,
            still: _,
            lights,
            camera,
            background,
            finish,
        } = self;
        f.debug_struct("Moment")
            .field("things", &All(self))
            .field("lights", lights)
            .field("camera", camera)
            .field("background", background)
            .field("finish", finish)
            .finish()
    }
}

impl PartialEq for Moment {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            things,
            still,
            lights,
            camera,
            background,
            finish,
        } = self;
        let split = Arc::ptr_eq(still, &other.still) && *things == other.things;
        (split || self.all().eq(other.all()))
            && *lights == other.lights
            && *camera == other.camera
            && *background == other.background
            && *finish == other.finish
    }
}

/// One colour behind everything.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Behind {
    /// Light like that of everything else, where 1 is white.
    Light([f32; 3]),
    /// The colour that the picture has there, whatever is done to the light: how much light a
    /// screen makes, from 0 to 1, in the primaries of sRGB.
    Screen([f32; 3]),
}

impl Default for Behind {
    fn default() -> Self {
        Self::Screen([0.0; 3])
    }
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
    /// What its surface is like.
    pub surface: Surface,
    /// The pictures that say so instead at each point.
    pub maps: Option<Arc<Maps>>,
    /// What says so once more at each point.
    pub paint: PaintKey,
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
