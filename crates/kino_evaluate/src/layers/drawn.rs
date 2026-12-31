//! What pictures can use of a value. Keys and their handles can lead beyond it.

use kino_document::{Color, Field, Is, Json, Property, Sort};
use kino_frame::{Camera, Exposure};

use crate::look::surface::light_of;

/// What goes below nothing between two keys is gone for a while.
pub(crate) fn from_0(x: f64) -> f64 {
    x.max(0.0)
}

/// How much something slows light down.
pub(crate) fn slows(x: f64) -> f64 {
    x.clamp(1e-3, 1e6)
}

/// The value in `field` that a picture uses when keys say this one. It is the same to the last
/// letter when that is one that can be used.
#[must_use]
pub fn as_drawn(field: &str, json: &Json) -> Json {
    let each = |within: &dyn Fn(f64) -> f64| {
        let list = json.is.list();
        let one = std::slice::from_ref(json);
        let all = list.unwrap_or(one).iter().map(|x| x.clone().to().ok());
        let all: Vec<f64> = all.collect::<Option<_>>()?;
        let new: Vec<f64> = all.iter().map(|x| within(*x)).collect();
        let write = |new: Vec<f64>| {
            if list.is_some() {
                new.write()
            } else {
                new[0].write()
            }
        };
        (new != all).then(|| write(new))
    };
    let new = match field {
        _ if field.starts_with("body.params.") => each(&from_0),
        "body.lens" | "body.sensor" => each(&Camera::some),
        "body.exposure.aperture" | "body.exposure.iso" => each(&Exposure::above_0),
        "body.exposure.shutter" => each(&Exposure::open),
        "body.exposure.motionBlur" => each(&Exposure::blurs),
        "body.exposure.opens" => each(&Exposure::moment),
        _ => {
            let name = field.strip_prefix("materials.main.base.");
            name.and_then(Property::named)
                .and_then(|known| match known.sort {
                    Sort::Color => color(known, json),
                    Sort::Number if known.name.ends_with("_ior") => {
                        each(&|x| slows(known.within(x)))
                    }
                    Sort::Number | Sort::Factor => each(&|x| known.within(x)),
                    _ => None,
                })
        }
    };
    new.unwrap_or_else(|| json.clone())
}

/// The light of a color, when it is not all of what is written.
fn color(known: &Property, json: &Json) -> Option<Json> {
    let is = Color::of(json)?;
    let light = light_of(is, known);
    (light != is.space.to_acescg(is.v)).then(|| {
        let space = Json::from(Is::Text("acescg".into()));
        let mut all = vec![("space".into(), space), ("v".into(), light.write())];
        all.extend(json.get("nits").map(|nits| ("nits".into(), nits.clone())));
        Is::Object(all).into()
    })
}
