//! From what a material says to what the half that draws needs to know of a surface.

use std::sync::Arc;

use std::borrow::Cow;

use kino_document::{
    Color, Entity, Json, Map, Material, Names, OPENPBR, Part, Property, Sort, Value,
};
use kino_frame::{Maps, PictureKey, Repeat, Slot, Surface, Take};
use kino_math::{Time, cos, sin};

use crate::layers::drawn::slows;
use crate::layers::keys::surface_value;
use crate::moves::material_moves;

/// What is written about a surface. `None` when that is nothing.
#[must_use]
pub fn written<'a>(entity: &'a Entity, slot: &str, name: &str) -> Option<&'a Value<Json>> {
    entity.materials.get(slot)?.base.get(name)
}

/// A file of a project, and what it is for: `kino_assets::prepare` knows the words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// The SHA-256 of the file.
    pub asset: String,
    /// What it is for.
    pub wanted: Cow<'static, str>,
}

impl Picture {
    /// The same for the same file and the same use, always.
    #[must_use]
    pub fn key(&self) -> PictureKey {
        let bytes = self.asset.bytes().chain(self.wanted.bytes());
        PictureKey(bytes.fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
            (sum ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        }))
    }

    /// The one for this value of a material.
    #[must_use]
    pub fn of(name: &str, map: &Map) -> Option<Self> {
        let known = Property::named(name)?;
        let [as_it_lies, upright] = match (known.sort, map.space.as_str()) {
            (Sort::Direction, "srgb" | "p3") => ["normal-curved", "normal-curved-upright"],
            (Sort::Direction, _) => ["normal", "normal-upright"],
            (Sort::Color, "") => ["file", "file-upright"],
            (_, "srgb") => ["srgb", "srgb-upright"],
            (_, "p3") => ["p3", "p3-upright"],
            (_, "linear") => ["linear", "linear-upright"],
            (_, "acescg") => ["acescg", "acescg-upright"],
            _ => ["data", "data-upright"],
        };
        let wanted = if map.way == 1 { as_it_lies } else { upright }.into();
        let asset = map.asset.clone();
        Some(Self { asset, wanted })
    }
}

/// The pictures on a surface, and which files those are.
#[derive(Clone, Debug, PartialEq)]
pub struct Pictured {
    pub(crate) maps: Arc<Maps>,
    pub(crate) files: Vec<Picture>,
    /// The values whose pictures are too many.
    beyond: Vec<&'static str>,
}

/// What the surface of a basic shape is like, whether its color is what is written, and the
/// pictures on it. A value that cannot be drawn is the usual one, and one that is out of its
/// range the nearest that is not: see [`not_drawn`].
///
/// Every thing that moves asks for this in every picture.
pub fn surface_of(
    materials: &Names<Material>,
    slot: &str,
    time: Time,
) -> (Surface, bool, Option<Pictured>) {
    if materials.is_empty() {
        return usual();
    }
    if slot != Part::MAIN {
        let own = materials.get(slot);
        return own.map_or_else(usual, |is| worked_out(is, time));
    }
    let always = always(materials, |is| is.surface.clone());
    always.unwrap_or_else(|| {
        let main = materials.get(Part::MAIN);
        main.map_or_else(usual, |is| worked_out(is, time))
    })
}

fn usual() -> (Surface, bool, Option<Pictured>) {
    (Surface::default(), true, None)
}

/// Whether something in the materials is another one at another moment.
pub(crate) fn changes(materials: &Names<Material>) -> bool {
    !materials.is_empty() && always(materials, |is| is.changes)
}

/// What follows from materials at any time.
struct Always {
    /// Unless there are keys for it.
    surface: Option<(Surface, bool, Option<Pictured>)>,
    changes: bool,
}

/// It stays with the materials until they change. They are not even looked for then, because ten
/// thousand things are ten thousand walks through memory.
fn always<T>(materials: &Names<Material>, take: impl Fn(&Always) -> T) -> T {
    let work_out = || Always {
        surface: match materials.get(Part::MAIN) {
            Some(main) if main.base.values().any(|is| matches!(is, Value::Keys(_))) => None,
            Some(main) => Some(worked_out(main, Time::default())),
            None => Some(usual()),
        },
        changes: materials.iter().any(|(_, is)| material_moves(is)),
    };
    materials.remember(work_out, take)
}

fn worked_out(material: &Material, time: Time) -> (Surface, bool, Option<Pictured>) {
    let mut all = Surface::default();
    let (mut weight, mut luminance, mut shines) = (1.0, 0.0, [1.0; 3]);
    let mut is_read = true;
    // Numbers that a graphics card can still multiply, however large they are in the file.
    let small = |x: f64| x.min(1e18) as f32;
    let slows = |x: f64| slows(x) as f32;
    for (name, value) in &material.base {
        let Some(known) = Property::named(name).filter(|known| known.drawn) else {
            continue;
        };
        let json = match value.fixed() {
            Some(json) => Some(Cow::Borrowed(json)),
            None => surface_value(known, value, time).map(Cow::Owned),
        };
        if known.sort == Sort::Color {
            let light = json.as_deref().and_then(Color::of);
            let light = light.map(|color| light_of(color, known));
            match name.as_str() {
                "base_color" => {
                    is_read = light.is_some();
                    all.base_color = light.map_or(all.base_color, |light| light.map(|x| x as f32));
                }
                _ => shines = light.unwrap_or(shines),
            }
            continue;
        }
        let Some([x, ..]) = json.and_then(|json| known.read(&json)) else {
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
            "geometry_opacity" => all.opacity = x as f32,
            _ => {}
        }
    }
    let pictured = pictured(material, |slot| {
        // Those that are multiplied with each other are apart then, so each has its own picture.
        match slot {
            Slot::BaseWeight => [std::mem::replace(&mut weight, 1.0); 3],
            Slot::BaseColor => std::mem::replace(&mut all.base_color, [1.0; 3]),
            Slot::Luminance => [small(std::mem::replace(&mut luminance, 1.0)); 3],
            Slot::EmissionColor => std::mem::replace(&mut shines, [1.0; 3]).map(small),
            _ => [1.0; 3],
        }
    });
    all.base_color = all.base_color.map(|x| x * weight);
    all.emission = shines.map(|x| small(x * luminance));
    (all, is_read, pictured)
}

fn slot(name: &str) -> Option<Slot> {
    Some(match name {
        "base_weight" => Slot::BaseWeight,
        "base_color" => Slot::BaseColor,
        "base_diffuse_roughness" => Slot::DiffuseRoughness,
        "base_metalness" => Slot::Metalness,
        "specular_weight" => Slot::SpecularWeight,
        "specular_roughness" => Slot::Roughness,
        "specular_ior" => Slot::Ior,
        "coat_weight" => Slot::CoatWeight,
        "coat_roughness" => Slot::CoatRoughness,
        "coat_ior" => Slot::CoatIor,
        "coat_darkening" => Slot::CoatDarkening,
        "emission_luminance" => Slot::Luminance,
        "emission_color" => Slot::EmissionColor,
        "geometry_normal" => Slot::Normal,
        "geometry_opacity" => Slot::Opacity,
        _ => return None,
    })
}

/// The pictures of a material in the order of [`OPENPBR`]. `instead` gives away what the surface
/// says in a slot.
fn pictured(material: &Material, mut instead: impl FnMut(Slot) -> [f32; 3]) -> Option<Pictured> {
    if material.maps.is_empty() {
        return None;
    }
    let mut maps = Maps::default();
    let (mut files, mut beyond) = (Vec::new(), Vec::new());
    for known in &OPENPBR {
        let there = material.maps.get(known.name).zip(slot(known.name));
        let Some((map, slot)) = there else {
            continue;
        };
        let drawn = matches!(map.not_drawn(known.name), None | Some("changes"));
        let Some(file) = Picture::of(known.name, map).filter(|_| drawn) else {
            continue;
        };
        let repeat = match map.repeat.as_str() {
            "mirror" => Repeat::Mirror,
            "edge" => Repeat::Edge,
            _ => Repeat::Repeat,
        };
        let one = (file.key(), repeat);
        let at = maps.pictures.iter().position(|is| *is == one);
        if at.is_none() {
            if maps.pictures.len() == Maps::MOST {
                beyond.push(known.name);
                continue;
            }
            maps.pictures.push(one);
            files.push(file);
        }
        maps.takes.push(Take {
            slot,
            instead: instead(slot),
            picture: at.unwrap_or(maps.pictures.len() - 1),
            from: placed(map),
            channel: match (map.channel.as_str(), known.sort) {
                ("", Sort::Color) => Take::ALL,
                ("g", _) => 1,
                ("b", _) => 2,
                ("a", _) => 3,
                // Where a picture has nothing, there is nothing.
                ("", _) if slot == Slot::Opacity => 3,
                _ => 0,
            },
            sides: map.lay == "sides" || map.uv != 0,
            green_down: map.green == "down",
        });
    }
    let maps = Arc::new(maps);
    Some(Pictured {
        maps,
        files,
        beyond,
    })
}

/// Where a point of the surface is in the picture. That is moved, turned to the left and made
/// larger, so this does the opposite in the other order. Down is the second number.
fn placed(map: &Map) -> [[f32; 3]; 2] {
    let [x, y] = *map.r#move.fixed().unwrap_or(&[0.0; 2]);
    let turn = map.turn.fixed().unwrap_or(&0.0).to_radians();
    let size = map.size.fixed().unwrap_or(&[1.0; 2]);
    let rows = [[cos(turn), -sin(turn)], [sin(turn), cos(turn)]];
    // The card can still multiply these.
    let near = |x: f64| x.clamp(-1e18, 1e18);
    let [x, y] = [x, y].map(near);
    [0, 1].map(|i| {
        let [a, b] = rows[i].map(|part| near(part / size[i]));
        [a, b, -(a * x + b * y)].map(|x| x as f32)
    })
}

/// How much light a color of a material is, in ACEScg.
pub(crate) fn light_of(Color { space, v, .. }: Color, known: &Property) -> [f64; 3] {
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
        let is_used = slot == Part::MAIN || entity.is_seen_as(slot);
        for (name, value) in &material.base {
            let known = Property::named(name).filter(|_| is_used);
            let read = |known: &Property| match value {
                Value::Keys(is) => is.keys.iter().all(|key| known.read(&key.v).is_some()),
                _ => value.fixed().is_some_and(|json| known.read(json).is_some()),
            };
            let changes = !matches!(value, Value::Fixed(_) | Value::Keys(_));
            let why = match known {
                None => "unknown",
                Some(known) if !known.drawn => "notYet",
                Some(_) if changes => "changes",
                Some(known) if read(known) => continue,
                Some(_) => "badValue",
            };
            all.push((slot.as_str(), name.as_str(), why));
        }
    }
    all
}

/// The same for the pictures in them, by the names of the values.
#[must_use]
pub fn maps_not_drawn(entity: &Entity) -> Vec<(&str, &str, &'static str)> {
    let mut all = Vec::new();
    for (slot, material) in entity.materials.iter() {
        let beyond = pictured(material, |_| [1.0; 3]).map_or(Vec::new(), |all| all.beyond);
        let is_used = slot == Part::MAIN || entity.is_seen_as(slot);
        for (name, map) in &material.maps {
            let why = match map.not_drawn(name) {
                _ if !is_used => "unknown",
                Some(why) => why,
                None if beyond.contains(&name.as_str()) => "tooMany",
                None => continue,
            };
            all.push((slot.as_str(), name.as_str(), why));
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use kino_document::{
        Body, EntityId, Is, OPENPBR, Placement, PlacementId, Project, Scene, SceneId,
    };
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
        let usual = (Surface::default(), true, None);
        assert_eq!(
            surface_of(&Names::default(), Part::MAIN, Time::default()),
            usual
        );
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
        assert_eq!(
            surface_of(&same("").materials, Part::MAIN, Time::default()),
            usual
        );
        for x in [r#""x""#, "null", "1e999", r#"{"space":"srgb","v":"x"}"#] {
            assert_eq!(
                surface_of(&same(x).materials, Part::MAIN, Time::default()),
                (usual.0, false, None),
                "{x}"
            );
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
        assert_eq!(
            surface_of(&far.materials, Part::MAIN, Time::default()),
            (near, true, None)
        );
    }

    /// It is done again whenever a material changes. The two are timed side by side, and the
    /// fastest of many counts, so that it does not depend on the computer.
    #[test]
    #[allow(clippy::disallowed_methods)]
    fn a_surface_takes_hardly_longer_than_reading_its_values() {
        let all = painted(
            r#""base_color":{"space":"srgb","v":[0.5,0.2,0.1]},"specular_roughness":0.4,
               "base_metalness":1,"coat_weight":1,"coat_roughness":0.1"#,
        );
        let base = &all.materials[Part::MAIN].base;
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
                std::hint::black_box(worked_out(
                    std::hint::black_box(&all.materials[Part::MAIN]),
                    Time::default(),
                ));
            }
            let took = start.elapsed().as_secs_f64();
            least = [least[0].min(read), least[1].min(took)];
        }
        let times = least[1] / least[0];
        println!("{times:.2} times as long");
        assert!(times < 2.0, "{times}");
    }
    #[test]
    fn a_surface_is_never_the_one_from_before() {
        let mut dice = crate::tests::Dice(5);
        let mut entity = Entity::default();
        for round in 0..2000 {
            let x = Json::from(Is::Number(dice.part().to_string()));
            let names = ["base_metalness", "coat_weight", "specular_roughness"];
            let name = names[dice.below(3) as usize].to_string();
            match dice.below(5) {
                0 => {
                    let main = entity
                        .materials
                        .or_insert_with(Part::MAIN.into(), Material::default);
                    main.base.insert(name, Value::Fixed(x));
                }
                1 => entity.materials = painted(&format!(r#""{name}":{}"#, dice.part())).materials,
                2 => _ = entity.materials.remove(Part::MAIN),
                3 => entity = entity.clone(),
                _ => {
                    if let Some(main) = entity.materials.get_mut(Part::MAIN) {
                        main.base.remove(&name);
                    }
                }
            }
            let new = entity
                .materials
                .get(Part::MAIN)
                .map(|is| worked_out(is, Time::default()));
            let usual = (Surface::default(), true, None);
            assert_eq!(
                surface_of(&entity.materials, Part::MAIN, Time::default()),
                new.unwrap_or(usual),
                "{round}"
            );
        }
    }

    /// `nice -n -20 cargo nextest run -p kino_evaluate --release --run-ignored only --no-capture`
    #[test]
    #[ignore = "measures time"]
    #[allow(clippy::disallowed_methods)]
    fn ten_thousand_painted_things_take_no_longer_than_grey_ones() {
        let color = r#""base_color":{"space":"srgb","v":[0.5,0.2,0.1]}"#;
        let more =
            r#""specular_roughness":0.4,"base_metalness":1,"coat_weight":1,"coat_roughness":0.1"#;
        let all = ["".into(), color.into(), format!("{color},{more}")].map(|base: String| {
            let mut project = Project::default();
            let scene = SceneId::default();
            project.scenes.insert(scene, Scene::default());
            for n in 0..10_000_u64 {
                let [entity, id] = [0, 1].map(|kind| (n * 2 + kind).to_be_bytes());
                let (entity, id) = (
                    EntityId::new(n, [[0; 2].as_slice(), &entity].concat().try_into().unwrap()),
                    PlacementId::new(n, [[0; 2].as_slice(), &id].concat().try_into().unwrap()),
                );
                let body = Json::read(r#"{"shape":"box"}"#, 1).unwrap();
                let is = Entity {
                    id: entity,
                    materials: match base.as_str() {
                        "" => Default::default(),
                        base => painted(base).materials,
                    },
                    ..Entity::made_of("shape", Body::of("shape", body).unwrap())
                };
                project.entities.insert(entity, is);
                let stands = Placement {
                    id,
                    entity,
                    ..Placement::default()
                };
                project.placements.insert(id, (scene, stands));
            }
            (project, scene)
        });
        // Taking turns, so that a computer that is busy for a while is so for all three.
        let mut least = [f64::MAX; 3];
        for _ in 0..40 {
            for (least, (project, scene)) in least.iter_mut().zip(&all) {
                let start = Instant::now();
                let is = crate::evaluate_scene(project, *scene, None, kino_math::Time::default());
                *least = least.min(start.elapsed().as_secs_f64() * 1000.0);
                assert_eq!(is.moment.still.len(), 10_000);
            }
        }
        println!("grey, one color, five values: {least:.2?} ms");
        assert!(least[2] < 14.5, "it takes too long");
        assert!(least[2] < least[0] * 1.1, "paint takes too long");
    }
}
