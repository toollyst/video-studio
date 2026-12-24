//! From what a material says to what the half that draws needs to know of a surface.

use kino_document::{Color, Entity, Json, Property, Sort, Value};
use kino_frame::Surface;

/// The part of a basic shape that has a material. There is no other.
const MAIN: &str = "main";

/// What is written about the surface of a basic shape. `None` when that is nothing.
#[must_use]
pub fn written<'a>(entity: &'a Entity, name: &str) -> Option<&'a Value<Json>> {
    entity.materials.get(MAIN)?.base.get(name)
}

/// What the surface of a basic shape is like, and whether its color is what is written. A value
/// that cannot be drawn is the usual one, and one that is out of its range the nearest that is
/// not: see [`not_drawn`].
///
/// This is done for every thing in every picture, so what is written is gone through once.
pub fn surface_of(entity: &Entity) -> (Surface, bool) {
    let mut all = Surface::default();
    let Some(material) = entity.materials.get(MAIN) else {
        return (all, true);
    };
    let (mut weight, mut luminance, mut shines) = (1.0, 0.0, [1.0; 3]);
    let mut is_read = true;
    // Numbers that a graphics card can still multiply, however large they are in the file.
    let small = |x: f64| x.min(1e18) as f32;
    let slows = |x: f64| x.clamp(1e-3, 1e6) as f32;
    for (name, value) in &material.base {
        let Some(known) = Property::named(name).filter(|known| known.drawn) else {
            continue;
        };
        let json = value.fixed();
        if known.sort == Sort::Color {
            let light = json.and_then(Color::of).map(|color| light(color, known));
            match name.as_str() {
                "base_color" => {
                    is_read = light.is_some();
                    all.base_color = light.map_or(all.base_color, |light| light.map(|x| x as f32));
                }
                _ => shines = light.unwrap_or(shines),
            }
            continue;
        }
        let Some([x, ..]) = json.and_then(|json| known.read(json)) else {
            continue;
        };
        let x = known.within(x);
        match name.as_str() {
            "base_weight" => weight = x as f32,
            "base_metalness" => all.metalness = x as f32,
            "base_diffuse_roughness" => all.diffuse_roughness = x as f32,
            "specular_weight" => all.specular_weight = small(x),
            "specular_roughness" => all.roughness = x as f32,
            "specular_ior" => all.ior = slows(x),
            "coat_weight" => all.coat_weight = x as f32,
            "coat_roughness" => all.coat_roughness = x as f32,
            "coat_ior" => all.coat_ior = slows(x),
            "coat_darkening" => all.coat_darkening = x as f32,
            "emission_luminance" => luminance = x,
            _ => {}
        }
    }
    all.base_color = all.base_color.map(|x| x * weight);
    all.emission = shines.map(|x| small(x * luminance));
    (all, is_read)
}

/// How much light a color of a material is, in ACEScg.
fn light(Color { space, v, .. }: Color, known: &Property) -> [f64; 3] {
    // Only what counts light can be more than a screen shows.
    let most = if space.is_light() { f64::MAX } else { 1.0 };
    let light = space.to_acescg(v.map(|x| known.within(x).min(most)));
    light.map(|x| known.within(x))
}

/// What is written in the materials of an entity and is not seen in pictures: the slot, the name
/// and why. `unknown` is a name or a slot that nobody here knows, `notYet` one that is only kept
/// so far, `badValue` what cannot be read, and `changes` what is calculated or changes with time.
#[must_use]
pub fn not_drawn(entity: &Entity) -> Vec<(&str, &str, &'static str)> {
    let mut all = Vec::new();
    for (slot, material) in entity.materials.iter() {
        for (name, value) in &material.base {
            let known = Property::named(name).filter(|_| slot == MAIN);
            let why = match (known, value.fixed()) {
                (None, _) => "unknown",
                (Some(known), _) if !known.drawn => "notYet",
                (Some(known), Some(json)) if known.read(json).is_some() => continue,
                (Some(_), Some(_)) => "badValue",
                (Some(_), None) => "changes",
            };
            all.push((slot.as_str(), name.as_str(), why));
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use kino_document::OPENPBR;
    use kino_math::color::Space;

    use super::*;

    fn painted(base: &str) -> Entity {
        let all = Json::read(&format!(r#"{{"main":{{"base":{{{base}}}}}}}"#), 1);
        Entity {
            materials: all.unwrap().to().unwrap(),
            ..Entity::default()
        }
    }

    #[test]
    fn a_value_is_read_kept_in_its_range_or_the_usual_one() {
        let usual = (Surface::default(), true);
        assert_eq!(surface_of(&Entity::default()), usual);
        let same = |x: &str| {
            let one = |known: &Property| match (known.sort, known.usual) {
                (Sort::Color, [y, ..]) if x.is_empty() => {
                    let v = format!("[{y},{y},{y}]");
                    format!(r#""{}":{{"space":"acescg","v":{v}}}"#, known.name)
                }
                (_, [y, ..]) if x.is_empty() => format!(r#""{}":{y}"#, known.name),
                _ => format!(r#""{}":{x}"#, known.name),
            };
            let all = OPENPBR.iter().filter(|known| !known.usual.is_empty());
            painted(&all.map(one).collect::<Vec<_>>().join(","))
        };
        assert_eq!(surface_of(&same("")), usual);
        for x in [r#""x""#, "null", "1e999", r#"{"space":"srgb","v":"x"}"#] {
            assert_eq!(surface_of(&same(x)), (usual.0, false), "{x}");
        }
        let far = painted(
            r#""base_color":{"space":"linear","v":[9,9,9]},"base_weight":0.5,"base_metalness":-1,
               "specular_roughness":7,"specular_ior":0,"coat_ior":1e300,"specular_weight":1e300,
               "emission_luminance":10,"emission_color":{"space":"acescg","v":[0,0.5,4]}"#,
        );
        let near = Surface {
            base_color: [0.5; 3],
            metalness: 0.0,
            roughness: 1.0,
            ior: 1e-3,
            coat_ior: 1e6,
            specular_weight: 1e18,
            emission: [0.0, 5.0, 40.0],
            ..usual.0
        };
        assert_eq!(surface_of(&far), (near, true));
    }

    /// It is done for every thing in every picture. The two are timed side by side, and the
    /// fastest of many counts, so that it does not depend on the computer.
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn a_surface_takes_hardly_longer_than_reading_its_values() {
        let all = painted(
            r#""base_color":{"space":"srgb","v":[0.5,0.2,0.1]},"specular_roughness":0.4,
               "base_metalness":1,"coat_weight":1,"coat_roughness":0.1"#,
        );
        let base = &all.materials[MAIN].base;
        let mut least = [f64::MAX; 2];
        for _ in 0..300 {
            let start = Instant::now();
            for _ in 0..20 {
                for value in base.values() {
                    let json = value.fixed().unwrap();
                    let color = Color::of(json).map(|color| Space::Srgb.to_acescg(color.v));
                    let number = color.is_none().then(|| json.clone().to::<f64>());
                    std::hint::black_box((color, number.map(Result::unwrap)));
                }
            }
            let read = start.elapsed().as_secs_f64();
            let start = Instant::now();
            for _ in 0..20 {
                std::hint::black_box(surface_of(std::hint::black_box(&all)));
            }
            let took = start.elapsed().as_secs_f64();
            least = [least[0].min(read), least[1].min(took)];
        }
        let times = least[1] / least[0];
        println!("{times:.2} times as long");
        assert!(times < 2.0, "{times}");
    }
}
