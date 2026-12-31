//! The fog of a scene at a moment.

use kino_document::{Scene, Value};
use kino_math::Time;

use crate::layers::keys::value_at;
use crate::look::color::{grey, shown};

/// What fog there is in a scene at this moment, however thin it is. `None` when nothing is said
/// about one.
#[must_use]
pub fn fog_at(scene: &Scene, time: Time) -> Option<kino_frame::Fog> {
    let fog = scene.fog.as_ref()?;
    let usual = kino_document::Fog::default();
    let value = |is: &Value<f64>, usual: &Value<f64>| {
        let is = value_at(is, time).filter(|x| x.is_finite());
        is.or_else(|| usual.fixed().copied()).unwrap_or_default()
    };
    let color = fog.color.as_ref();
    let color = color.map(|color| shown(Some(color)).unwrap_or_else(|_| grey()));
    let falloff = fog.falloff.as_ref().and_then(|is| value_at(is, time));
    Some(kino_frame::Fog {
        density: value(&fog.density, &usual.density).max(0.0),
        height: value(&fog.height, &usual.height),
        falloff: falloff.filter(|x| x.is_finite()),
        start: value(&fog.start, &usual.start).max(0.0),
        sun_glow: value(&fog.sun_glow, &usual.sun_glow).clamp(0.0, 1.0),
        max: value(&fog.max, &usual.max).clamp(0.0, 1.0),
        dims: value(&fog.dims, &usual.dims).max(0.0),
        ahead: value(&fog.ahead, &usual.ahead).clamp(-0.99, 0.99),
        color,
    })
}
