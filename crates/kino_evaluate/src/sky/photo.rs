//! A photo of all that is around a scene.

use kino_document::Sky;

use crate::surface::Picture;

/// What a scene says about the photo that its sky is.
#[derive(Clone, Debug, PartialEq)]
pub struct PhotoSky {
    /// What is seen of it behind everything, unless it is not to be seen.
    pub seen: Option<Picture>,
    /// What lights things.
    pub light: Picture,
    /// By how many degrees it is turned to the right.
    pub turn: f64,
    /// How much light a level floor gets from all of it.
    pub lux: f64,
    /// Whether the sun in it is a light of its own. Then it is not in `light`.
    pub sun: bool,
}

impl PhotoSky {
    /// The photo that this sky is, when it is one.
    #[must_use]
    pub fn of(sky: &Sky) -> Option<Self> {
        let kind = sky.kind.as_deref();
        let is = sky.photo.as_ref().filter(|_| kind == Some("photo"))?;
        let picture = |wanted| Picture {
            asset: is.asset.clone(),
            wanted,
        };
        let light = if is.sun { "sky-shade" } else { "sky-light" };
        Some(Self {
            seen: is.shown.then(|| picture("sky")),
            light: picture(light),
            turn: is.turn.clamp(-360.0, 360.0),
            lux: is.lux.clamp(0.0, 1e6),
            sun: is.sun,
        })
    }
}
