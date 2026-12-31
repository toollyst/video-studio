//! A photo of all that is around a scene.

use std::borrow::Cow;

use kino_document::{FoundSun, Sky};

use crate::look::surface::Picture;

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
    /// How many degrees that is wide.
    pub size: f64,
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
        let of = &is.finds;
        let numbers = |of: &FoundSun| [of.glare, of.beside, of.brighter, of.part];
        let light: Cow<str> = match numbers(of) == numbers(&FoundSun::default()) {
            true => light.into(),
            false => {
                let [glare, beside, brighter, part] = numbers(of);
                format!("{light}-{glare}-{beside}-{brighter}-{part}").into()
            }
        };
        Some(Self {
            seen: is.shown.then(|| picture("sky".into())),
            light: picture(light),
            turn: is.turn.clamp(-360.0, 360.0),
            lux: is.lux.clamp(0.0, 1e6),
            sun: is.sun,
            size: of.size,
        })
    }
}
