//! From a color as it is written down to how much light that is.

use kino_document::{Entity, Is, Json, srgb};
use kino_math::pow;

/// The `color` in `json`: how much light a blank shot or a sky without a day gives. Black when
/// there is none.
pub fn color(json: &Json) -> Result<[f32; 3], String> {
    let unread = || "this color cannot be read".to_string();
    let color = match json.get("color") {
        Some(color) => srgb(color).ok_or_else(unread)?,
        None if matches!(json.is, Is::Object(_)) => [0.0; 3],
        None => return Err(unread()),
    };
    Ok(light(color))
}

/// What the material of a basic shape says about its color. `None` when it says nothing.
#[must_use]
pub fn base_color(entity: &Entity) -> Option<&Json> {
    let base = entity.materials.get("main")?.get("base")?;
    base.get("base_color")
}

/// How much of the light that falls on it a shape sends back. Half of it when nobody said.
pub fn sends_back(entity: &Entity) -> Option<[f32; 3]> {
    base_color(entity).map_or(Some([0.5; 3]), |color| srgb(color).map(light))
}

/// Halfway between dark and full on a screen, where nothing can be shown.
pub fn grey() -> [f32; 3] {
    light([0.5; 3])
}

/// The curve of sRGB, from what a screen gets to how much light that is.
fn light(color: [f64; 3]) -> [f32; 3] {
    color.map(|x| {
        let x = x.clamp(0.0, 1.0);
        let light = if x <= 0.040_45 {
            x / 12.92
        } else {
            pow((x + 0.055) / 1.055, 2.4)
        };
        light as f32
    })
}
