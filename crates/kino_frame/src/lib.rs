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
mod exposure;
mod fingerprint;
mod finish;
mod focus;
mod picture;
mod sky;
mod sound;
mod surface;

pub use camera::{Camera, Flat, Part};
pub use exposure::{Exposure, possible, white_at};
pub use finish::{Finish, Transform, Ways};
pub use focus::Sharp;
use kino_math::{Mat3, pow};
pub use picture::{Maps, PictureKey, PictureKind, PictureShape, Repeat, Slot, Take};
pub use sky::{Photo, Sky, SkySun};
pub use sound::{Heard, Joined, Sounding};
pub use surface::{PaintKey, Surface};

/// Everything there is to see at one moment, and from where. How it is split into what stands
/// still and what does not makes no difference: two are the same when they show the same.
#[derive(Clone)]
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
    /// The exposure value of a camera that sees the light of `background` as it is said. One with
    /// another sees it brighter or darker, but not the color of a screen.
    pub ev: f64,
    /// What lies between everything and the camera.
    pub fog: Option<Fog>,
    /// How much darker it is where things are near each other.
    pub corners: Corners,
    /// How the light becomes a picture.
    pub finish: Finish,
    /// What moves while the shutter is open, when that is to be seen.
    pub opened: Option<Opened>,
}

/// Where everything is when a shutter opens and when it closes.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened {
    /// The camera. What it is set to does not matter.
    pub cameras: [Camera; 2],
    /// The things of [`Moment::things`], in the same order. `None` stays where it is.
    pub places: Vec<Option<[Place; 2]>>,
}

impl Default for Moment {
    fn default() -> Self {
        Self {
            things: Vec::new(),
            still: Arc::default(),
            lights: Vec::new(),
            camera: Camera::default(),
            background: Behind::default(),
            ev: Camera::SUNNY,
            fog: None,
            corners: Corners::default(),
            finish: Finish::default(),
            opened: None,
        }
    }
}

impl Moment {
    /// How many times as bright `background` is for the camera.
    #[must_use]
    pub fn brighter(&self) -> f64 {
        pow(2.0, self.ev - self.camera.ev)
    }

    /// The fog that a picture of this moment has, when it has one.
    #[must_use]
    pub fn seen_fog(&self) -> Option<&Fog> {
        let fog = self.fog.as_ref()?;
        // In a plan it would only be in the way.
        (self.camera.flat.is_none() && fog.density > 0.0 && fog.max > 0.0).then_some(fog)
    }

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
            ev,
            fog,
            corners,
            finish,
            opened,
        } = self;
        f.debug_struct("Moment")
            .field("things", &All(self))
            .field("lights", lights)
            .field("camera", camera)
            .field("background", background)
            .field("ev", ev)
            .field("fog", fog)
            .field("corners", corners)
            .field("finish", finish)
            .field("opened", opened)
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
            ev,
            fog,
            corners,
            finish,
            opened,
        } = self;
        let split = Arc::ptr_eq(still, &other.still) && *things == other.things;
        (split || self.all().eq(other.all()))
            && *lights == other.lights
            && *camera == other.camera
            && *background == other.background
            && *ev == other.ev
            && *fog == other.fog
            && *corners == other.corners
            && *finish == other.finish
            && *opened == other.opened
    }
}

/// How much darker it is where little of the light from all around arrives. At first not at all.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corners {
    /// What is so many metres away or nearer takes light.
    pub reach: f64,
    /// Which part of what is taken is missing. More than 1 is more than there is in the world.
    pub amount: f64,
}

/// What makes everything fade the further away it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fog {
    /// Which part of the light gets lost on each metre.
    pub density: f64,
    /// Up to where it is as thick as that.
    pub height: f64,
    /// After how many metres above that it is half as thick, when it gets less at all.
    pub falloff: Option<f64>,
    /// How many metres in front of the camera it begins.
    pub start: f64,
    /// How much of the light of the sun goes straight on in it, from 0 to 1.
    pub sun_glow: f64,
    /// How straight that goes: near 1 it is seen only close around the sun, with 0 it goes
    /// everywhere, and below 0 it comes back.
    pub ahead: f64,
    /// The largest part of anything that it hides.
    pub max: f64,
    /// How many times as thick it is for light on its way to a thing as for what is seen in it.
    /// With 0 it only hides, and with 1 lights lose as much as things do.
    pub dims: f64,
    /// The colour that it has on a screen, as that of [`Behind::Screen`], whatever is done to the
    /// light. Without this it has the light of the sky and of the suns, and in front of a color of
    /// the screen what fades becomes that.
    pub color: Option<[f32; 3]>,
}

/// What is behind everything.
#[derive(Clone, Debug, PartialEq)]
pub enum Behind {
    /// Light like that of everything else, where 1 is white.
    Light([f32; 3]),
    /// The colour that the picture has there, whatever is done to the light: how much light a
    /// screen makes, from 0 to 1, in the primaries of sRGB.
    Screen([f32; 3]),
    /// A sky, and how much of its light there is.
    Sky(Arc<Sky>, f32),
    /// A photo of all that is around. As long as that is not there it is one grey that gives as
    /// much light.
    Photo(Photo),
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
    /// Whether it throws a shadow, which it only does when it is in the picture.
    pub shadow: bool,
}

impl Thing {
    /// Whether it is so clear that nothing of it is drawn, though it is in the picture. What has
    /// its holes from a picture or a paint has something to see somewhere.
    #[must_use]
    pub fn is_clear(&self) -> bool {
        let mut takes = self.maps.iter().flat_map(|maps| &maps.takes);
        self.surface.opacity < 0.5
            && self.paint == PaintKey::default()
            && !takes.any(|take| take.slot == Slot::Opacity)
    }
}

/// Something that lights a scene. `lux` is how much of it falls on a surface that faces it. Where
/// nothing is said about a colour, it is how much of each part of the light there is.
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
        /// The tangent of half of what it takes up of the sky: edges of shadows are as soft.
        size: f32,
        /// Whether things throw shadows in it.
        shadows: bool,
    },
    /// The same from all around.
    Around {
        /// How bright.
        lux: f32,
        /// Its colour.
        color: [f32; 3],
    },
    /// From all around, as a photo says it. As long as that is not there it is the same as from
    /// all around in white.
    Photo(Photo),
    /// From one place, and less with the square of the distance.
    Lamp(Lamp),
}

/// A bulb, or one that shines only one way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    /// Where it is.
    pub at: [f64; 3],
    /// How bright, in the middle when it does not shine all around.
    pub candela: f32,
    /// Its colour.
    pub color: [f32; 3],
    /// The radius of what shines. It is no brighter inside of that.
    pub size: f32,
    /// Which part of that is blurred at the edges of shadows. It is less than 1 when a picture is one
    /// of several, each lit from another place of what shines.
    pub blurs: f32,
    /// How far that place is from the middle of what shines.
    pub aside: [f32; 3],
    /// Beyond this it lights nothing. Without one that is where nobody sees it any more.
    pub reach: Option<f32>,
    /// Where it shines when that is not all around.
    pub cone: Option<Cone>,
    /// Whether things throw shadows in its light.
    pub shadows: bool,
}

impl Light {
    /// How large a sun is that is `wide` degrees from one side to the other.
    #[must_use]
    pub fn half(wide: f64) -> f32 {
        kino_math::tan(wide * std::f64::consts::PI / 360.0) as f32
    }
}

/// Part of all directions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    /// The way it shines.
    pub toward: [f32; 3],
    /// The cosines of the angles between the middle and where it begins to get darker, and between
    /// the middle and where it ends.
    pub cos: [f32; 2],
}

impl Cone {
    /// One that is `angle` degrees wide in all, of which the part `soft` gets darker and darker.
    #[must_use]
    pub fn new(toward: [f32; 3], angle: f64, soft: f64) -> Self {
        let half = angle.clamp(0.1, 360.0) / 2.0;
        let cos = [half * (1.0 - soft.clamp(0.0, 1.0)), half];
        let cos = cos.map(|x| kino_math::cos(x * std::f64::consts::PI / 180.0) as f32);
        Self { toward, cos }
    }

    /// How bright its middle is for each lumen that it sends in all.
    #[must_use]
    pub fn candela(&self) -> f64 {
        let [inside, outside] = self.cos.map(f64::from);
        // The edge gets darker with the square of the cosine, of which the mean is a third.
        let all = (1.0 - inside) + (inside - outside) / 3.0;
        1.0 / (2.0 * std::f64::consts::PI * all.max(1e-9))
    }
}

#[cfg(test)]
mod light_tests {
    use super::*;

    /// All the light of a cone, added up in rings, is what goes into it.
    #[test]
    fn a_cone_sends_all_of_its_light() {
        for angle in [1.0, 20.0, 45.0, 90.0, 180.0] {
            for soft in [0.0, 0.3, 1.0] {
                let cone = Cone::new([0.0, 0.0, -1.0], angle, soft);
                let [inside, outside] = cone.cos.map(f64::from);
                let rings = 100_000;
                let wide = (1.0 - outside) / f64::from(rings);
                let sum = (0..rings).map(|ring| {
                    let cos = outside + (f64::from(ring) + 0.5) * wide;
                    let edge = (cos - outside) / (inside - outside);
                    edge.min(1.0) * edge.min(1.0) * 2.0 * std::f64::consts::PI * wide
                });
                let all = sum.sum::<f64>() * cone.candela();
                assert!((all - 1.0).abs() < 1e-3, "{angle} {soft}: {all}");
            }
        }
    }
}
