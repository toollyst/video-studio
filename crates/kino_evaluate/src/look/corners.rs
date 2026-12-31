//! How dark the corners of a scene are at a moment.

use kino_document::{Scene, Value};
use kino_math::Time;

use crate::layers::keys::value_at;

/// That of this scene, or what a new one has.
#[must_use]
pub fn corners_at(scene: Option<&Scene>, time: Time) -> kino_frame::Corners {
    let usual = kino_document::Corners::default();
    let is = scene.map_or(&usual, |scene| &scene.corners);
    let value = |is: &Value<f64>, usual: &Value<f64>| {
        let is = value_at(is, time).filter(|x| x.is_finite());
        is.or_else(|| usual.fixed().copied())
            .unwrap_or_default()
            .max(0.0)
    };
    kino_frame::Corners {
        reach: value(&is.reach, &usual.reach),
        amount: value(&is.amount, &usual.amount),
    }
}
