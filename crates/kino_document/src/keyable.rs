//! Which fields can have another value at another time. The list comes from `record!` alone, so
//! a number, a color or a switch that begins to do something is in it at once.

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::change::{Place, does_not_fit};
use crate::entity_records::{Material, Part};
use crate::field::{Field, Inside, Names, Notes, Record};
use crate::files::Project;
use crate::id::PlacementId;
use crate::json::{Is, Json, Problem};
use crate::openpbr::{OPENPBR, Property, Sort};
use crate::records::{Body, Entity, Placement, Scene};
use crate::scene_records::{Channel, Corners, Fog, RowId, Target, WorldSun};
use crate::value::Key;

/// What sort of value it is, and so what can be between two keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyed {
    /// A number.
    Number,
    /// So many of them, each for itself.
    Numbers(usize),
    /// How much light.
    Color,
    /// Yes or no, with nothing between.
    Switch,
}

impl Keyed {
    /// What it is called in answers.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Numbers(_) => "numbers",
            Self::Color => "color",
            Self::Switch => "switch",
        }
    }
}

/// What does not change with keys though it could, and why.
pub const NOT_KEYED: [(&str, &str); 11] = [
    (
        "body.exposure.keep",
        "it says who decides how bright the pictures are",
    ),
    ("at.p", "its path says where it is"),
    ("at.q", "its path or what it looks at says how it is turned"),
    (
        "at.k",
        "it only keeps how something looks that goes along with something else",
    ),
    (
        "parent.inheritScale",
        "it is a part of what it goes along with",
    ),
    ("pinned", "it is nothing that a picture shows"),
    ("moves", "it only says whether there is a motion"),
    ("forward", "it says which side of the entity is its front"),
    ("pivot", "it says around what the entity turns"),
    (
        "cruise",
        "it only says how fast a new way is, and its points say how fast it goes",
    ),
    (
        "scale",
        "it says in which unit the entity was made, and at.s is how large it is",
    ),
];

/// What a value made of keys says of itself where they do not count.
pub(crate) const KEYS: &str = "is made of keys, which is not calculated yet";

/// All fields in `field` that keys can change, after the way to it.
fn walk(field: &mut dyn Field, path: &str, all: &mut Vec<(String, Keyed)>) {
    if let Some(keyed) = field.keyed() {
        if NOT_KEYED.iter().all(|(not, _)| *not != path) {
            all.push((path.into(), keyed));
        }
    } else if let Inside::Record(record) = field.inside() {
        for (name, _, asleep, field) in record.fields_mut().0 {
            if !asleep {
                let dot = if path.is_empty() { "" } else { "." };
                walk(field, &format!("{path}{dot}{name}"), all);
            }
        }
    }
}

/// Shows all keys in `field` to `see`, which may change them, and says whether it did.
fn each_keys(field: &mut dyn Field, see: &mut dyn FnMut(&mut Vec<Key<Json>>) -> bool) -> bool {
    if !field.is_there() {
        return false;
    }
    if field.keyed().is_some() {
        let all = field.write();
        let keys = all.get("keys").map(|keys| keys.clone().to());
        let Some(Ok(mut keys)) = keys else {
            return false;
        };
        let Is::Object(mut all) = all.is else {
            return false;
        };
        let changed = see(&mut keys);
        if let Some((_, is)) = all.iter_mut().find(|(name, _)| name == "keys") {
            *is = keys.write();
        }
        return changed
            && field
                .anew(Is::Object(all).into(), &mut Notes::new())
                .is_ok();
    }
    let mut changed = false;
    match field.inside() {
        Inside::Record(record) => {
            for (.., field) in record.fields_mut().0 {
                changed |= each_keys(field, see);
            }
        }
        Inside::List(list) => list.each(|_, field| changed |= each_keys(field, see)),
        Inside::Named(named) => {
            for (_, field) in named.all() {
                changed |= each_keys(field, see);
            }
        }
        _ => {}
    }
    changed
}

impl Scene {
    /// Shows all keys that say something of the scene itself to `see`, such as those of its sky.
    /// Gives the fields in which it changed some.
    pub fn each_keys(
        &mut self,
        mut see: impl FnMut(&mut Vec<Key<Json>>) -> bool,
    ) -> Vec<(&'static str, Json)> {
        let all = (self as &mut dyn Record).fields_mut().0.into_iter();
        let changed = all.filter_map(|(name, _, _, field)| {
            each_keys(field, &mut see).then(|| (name, field.write()))
        });
        changed.collect()
    }
}

impl Body {
    /// Every value in it, also a usual one, by the way to it, and whether keys can change it.
    #[must_use]
    pub fn values(&self) -> Vec<(String, Json, bool)> {
        fn look(field: &mut dyn Field, path: &str, all: &mut Vec<(String, Json, bool)>) {
            if let Inside::Record(record) = field.inside() {
                for (name, _, asleep, field) in record.fields_mut().0 {
                    if !asleep {
                        let dot = if path.is_empty() { "" } else { "." };
                        look(field, &format!("{path}{dot}{name}"), all);
                    }
                }
            } else {
                let keyed = field.keyed().is_some() && !is_never("body.", path);
                all.push((path.into(), field.write(), keyed));
            }
        }
        let mut all = Vec::new();
        look(&mut self.clone(), "", &mut all);
        all
    }
}

impl Property {
    /// What keys can make of it, when pictures show it.
    #[must_use]
    pub fn keyed(&self) -> Option<Keyed> {
        self.drawn.then_some(())?;
        match self.sort {
            Sort::Number => Some(Keyed::Number),
            Sort::Factor => Some(Keyed::Numbers(3)),
            Sort::Color => Some(Keyed::Color),
            Sort::Switch => Some(Keyed::Switch),
            Sort::Direction => None,
        }
    }
}

/// One thing that stands somewhere, as far as time can change it. Only what does change is
/// copied.
#[derive(Clone, Debug)]
#[allow(missing_docs)]
pub struct Own<'a> {
    pub placement: Cow<'a, Placement>,
    pub entity: &'a Entity,
    /// Those of its parts that are different.
    parts: BTreeMap<String, Part>,
    pub materials: Cow<'a, Names<Material>>,
}

/// What a way that starts at a part leads to.
enum InPart<'b> {
    On,
    Body(&'b str),
}

/// The name of a part, and where the way goes on in it. The one called `main` is also what
/// `body.` alone is about, and only that.
fn in_part(path: &str) -> Option<(&str, InPart<'_>)> {
    if let Some(rest) = path.strip_prefix("body.") {
        return Some((Part::MAIN, InPart::Body(rest)));
    }
    let (name, rest) = path.strip_prefix("parts.")?.split_once('.')?;
    match rest.strip_prefix("body.") {
        Some(rest) if name != Part::MAIN => Some((name, InPart::Body(rest))),
        _ if rest == "on" => Some((name, InPart::On)),
        _ => None,
    }
}

/// The way to the body of a part in fields that keys can change, as [`in_part`] reads it.
#[must_use]
pub fn way_to_body(name: &str) -> String {
    match name {
        Part::MAIN => "body".into(),
        _ => format!("parts.{name}.body"),
    }
}

fn is_read(part: &Part) -> bool {
    !matches!(part.body, Body::Drawing(_) | Body::Other(_))
}

impl<'a> Own<'a> {
    /// As it is written.
    #[must_use]
    pub fn of(placement: &'a Placement, entity: &'a Entity) -> Self {
        Self {
            placement: Cow::Borrowed(placement),
            entity,
            parts: BTreeMap::new(),
            materials: Cow::Borrowed(&entity.materials),
        }
    }

    /// One of its parts as it is now.
    #[must_use]
    pub fn part(&self, name: &str) -> Option<&Part> {
        let own = self.parts.get(name);
        own.or_else(|| self.entity.parts.get(name))
    }

    /// Whether this field of the placement does something. Nobody sees a camera or a light itself,
    /// and they have no size, but a light that is not to be seen is off.
    fn has(&self, path: &str) -> bool {
        let mut kinds = self.entity.bodies().map(|(_, part)| part.kind.as_str());
        let is_empty = self.entity.bodies().next().is_none();
        let mut is_only = |of: &[&str]| !is_empty && kinds.all(|kind| of.contains(&kind));
        match path {
            "show.picture" => !is_only(&["camera"]),
            _ => !is_only(&["camera", "light"]),
        }
    }

    /// Every field that keys can change, by the way to it, and what sort of value it is.
    #[must_use]
    pub fn keyable(&self) -> Vec<(String, Keyed)> {
        let mut all = Vec::new();
        walk(&mut self.placement.clone().into_owned(), "", &mut all);
        all.retain(|(path, _)| self.has(path));
        let mut slots = Vec::new();
        for (name, part) in self.entity.bodies() {
            if name.contains('.') {
                continue;
            }
            if name != Part::MAIN {
                all.push((format!("parts.{name}.on"), Keyed::Switch));
            }
            let part = self.part(name).unwrap_or(part);
            if is_read(part) {
                let (from, way) = (all.len(), way_to_body(name));
                walk(&mut part.body.clone(), "body", &mut all);
                for (path, _) in &mut all[from..] {
                    path.replace_range(.."body".len(), &way);
                }
            }
            if part.body.origin().is_some() && !slots.contains(&&part.material) {
                slots.push(&part.material);
            }
        }
        for slot in slots {
            let drawn = OPENPBR.iter().filter_map(|one| Some((one, one.keyed()?)));
            let way = |name| format!("materials.{slot}.base.{name}");
            all.extend(drawn.map(|(one, keyed)| (way(one.name), keyed)));
        }
        all
    }

    /// Which material and which value of it that is, when keys can change it.
    fn on_surface<'b>(&self, path: &'b str) -> Option<(&'b str, &'static Property, Keyed)> {
        let (slot, name) = surface_way(path)?;
        let property = Property::named(name).filter(|_| self.entity.is_seen_as(slot))?;
        Some((slot, property, property.keyed()?))
    }

    /// Any other field itself, in a copy. `None` when keys cannot change it.
    fn find(&mut self, path: &str) -> Option<(Keyed, &mut dyn Field)> {
        let (mut field, rest): (&mut dyn Field, _) = if let Some((name, what)) = in_part(path) {
            let part = self.entity.parts.get(name).filter(|is| is.is_something())?;
            let new = || part.clone();
            let part = self.parts.entry(name.into()).or_insert_with(new);
            match what {
                InPart::On => return Some((Keyed::Switch, &mut part.on)),
                InPart::Body(rest) if is_read(part) && !is_never("body.", rest) => {
                    (&mut part.body, rest)
                }
                InPart::Body(_) => return None,
            }
        } else {
            if is_never("", path) || !self.has(path) {
                return None;
            }
            (self.placement.to_mut(), path)
        };
        for name in rest.split('.') {
            let Inside::Record(record) = field.inside() else {
                return None;
            };
            let mut fields = record.fields_mut().0.into_iter();
            field = fields.find(|(is, _, asleep, _)| *is == name && !asleep)?.3;
        }
        Some((field.keyed()?, field))
    }

    /// What sort of value it is. `None` when keys cannot change it.
    #[must_use]
    pub fn keyed(&self, path: &str) -> Option<Keyed> {
        let surface = self.on_surface(path).map(|(.., keyed)| keyed);
        surface.or_else(|| Some(self.clone().find(path)?.0))
    }

    /// What is written there, and `None` when nothing is. Then it is [`Self::usual`].
    #[must_use]
    pub fn written(&self, path: &str) -> Option<Json> {
        let (whole, rest) = match (in_part(path), path.strip_prefix("materials.")) {
            (Some((name, InPart::Body(rest))), _) => (self.part(name)?.body.write(), rest),
            (Some((name, InPart::On)), _) => (self.part(name)?.write(), "on"),
            (None, Some(rest)) => (self.materials.write(), rest),
            _ => (self.placement.write(), path),
        };
        let mut names = rest.split('.');
        names.try_fold(whole, |is, name| is.get(name).cloned())
    }

    /// What it is when nobody says anything.
    #[must_use]
    pub fn usual(&self, path: &str) -> Option<Json> {
        if let Some((_, name)) = surface_way(path) {
            return Property::named(name).map(Property::usually);
        }
        Some(self.clone().find(path)?.1.write())
    }

    /// Makes it what `to` says here, if that says something.
    ///
    /// # Errors
    /// When keys cannot change it, or it cannot be that. Then it is as it was.
    pub fn change(
        &mut self,
        path: &str,
        to: impl FnOnce(Keyed) -> Option<Json>,
    ) -> Result<(), &'static str> {
        let made = if let Some((slot, property, keyed)) = self.on_surface(path) {
            // Often nobody has written it, and an empty one would be a value that is wrong.
            to(keyed).map_or(Ok(()), |to| {
                let value = to.to()?;
                let its = self
                    .materials
                    .to_mut()
                    .or_insert_with(slot.into(), Material::default);
                its.base.insert(property.name.into(), value);
                Ok(())
            })
        } else {
            let (keyed, field) = self.find(path).ok_or("it has no such value")?;
            to(keyed).map_or(Ok(()), |to| match to.is {
                // In a file that would be the same as no value.
                Is::Nothing => Err(does_not_fit()),
                _ => Ok(field.anew(to, &mut Notes::new())?),
            })
        };
        made.map_err(|_: Problem| "what is written there cannot be read")
    }
}

/// The name of a material and that of a value of its surface.
pub(crate) fn surface_way(path: &str) -> Option<(&str, &str)> {
    path.strip_prefix("materials.")?.split_once(".base.")
}

fn is_never(before: &str, path: &str) -> bool {
    let is = |not: &str| not.strip_prefix(before) == Some(path);
    NOT_KEYED.iter().any(|(not, _)| is(not))
}

impl Channel {
    /// Whether it is about all of the placement that its motion moves, and not only a part.
    #[must_use]
    pub fn is_about(&self, own: PlacementId) -> bool {
        self.on.as_ref().is_none_or(|on| {
            let whole = Target {
                placement: Some(own),
                ..Target::default()
            };
            *on == whole
        })
    }
}

/// Whether the keys in this field count, which is at the end of `path`.
pub(crate) fn counts(at: Place, path: &[Json], keyed: Option<Keyed>, inside: &dyn Record) -> bool {
    let names: Vec<_> = path.iter().filter_map(|name| name.is.text()).collect();
    let is_keys = inside
        .columns()
        .first()
        .is_some_and(|one| one.name == "keys");
    let names = names.join(".");
    let counts = match at {
        Place::Entity(_) if let Some(rest) = names.strip_prefix("parts.") => {
            let rest = rest.split_once('.').map_or("", |(_, rest)| rest);
            rest.starts_with("body.") && !is_never("", rest)
        }
        Place::Placement(..) | Place::Entity(_) => !is_never("", &names),
        Place::Motion(..) => {
            ["takes.layers.weight", "takes.layers.focus.distance"].contains(&names.as_str())
        }
        Place::Row(_, RowId::Sound(_)) => names == "gain",
        Place::Scene(_) => match names.split_once('.') {
            Some(("fog", name)) => Fog::VALUES.contains(&name),
            Some(("corners", name)) => Corners::VALUES.contains(&name),
            Some(("sky", name)) if let Some(of) = name.strip_prefix("world.suns.") => {
                let of = of.split_once('.').map_or("", |(_, rest)| rest);
                WorldSun::VALUES.contains(&of.strip_prefix("way.").unwrap_or(of))
            }
            _ => ["sky.time", "sky.haze", "sky.clouds.cover"].contains(&names.as_str()),
        },
        _ => false,
    };
    counts && is_keys && keyed.is_some()
}

/// Takes back that the keys of a field with this name do not count.
pub(crate) fn calculated(notes: &mut Notes, from: usize, name: &str) {
    let about = |one: &crate::Problem| one.name.as_deref() == Some(name) && one.why == KEYS;
    if let Some(at) = notes[from..].iter().position(about) {
        notes.remove(from + at);
    }
}

impl Project {
    /// The keys in a motion that nothing comes of: they are about a part, or a field that they
    /// cannot change.
    pub(crate) fn idle_keys(&self, at: Place) -> Vec<Vec<Json>> {
        let Place::Motion(scene, id) = at else {
            return Vec::new();
        };
        let (motion, there) = (self.motions.get(&(scene, id)), self.placements.get(&id));
        let entity = there.and_then(|(_, is)| self.entities.get(&is.entity));
        let own = there
            .zip(entity)
            .map(|((_, is), entity)| Own::of(is, entity));
        let mut all = Vec::new();
        for (t, take) in motion.iter().flat_map(|is| is.takes.iter().enumerate()) {
            for (l, layer) in take.layers.iter().enumerate() {
                for (c, channel) in layer.channels.iter().enumerate() {
                    let keyed = own.as_ref().and_then(|own| own.keyed(&channel.field));
                    let counts = keyed.is_some() && channel.is_about(id);
                    if !counts && !channel.keys.is_empty() {
                        let name = |name: &str| Json::from(Is::Text(name.into()));
                        let number = |at: usize| Json::from(Is::Number(at.to_string()));
                        all.push(vec![
                            name("takes"),
                            number(t),
                            name("layers"),
                            number(l),
                            name("channels"),
                            number(c),
                            name("keys"),
                        ]);
                    }
                }
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::record;
    use crate::value::Value;

    record! {
        /// One that begins to do something is in the list without another word.
        Sample {
            number: f64 = 0.0, two: Value<[f64; 2]> = Value::Fixed([0.0; 2]), yes: bool = false,
            maybe: Option<f64> = None, name: String = String::new(), later: f64 = 0.0 => asleep,
        }
    }

    fn list(kind: &str, body: &str) -> Vec<String> {
        let body = Json::read(body, 1).unwrap();
        let entity = Entity::made_of(kind, Body::of(kind, body).unwrap());
        let placement = Placement::default();
        let own = Own::of(&placement, &entity);
        let all = own.keyable();
        for (path, keyed) in &all {
            assert_eq!(own.keyed(path), Some(*keyed), "{path}");
            assert!(own.usual(path).is_some(), "{path}");
        }
        for (path, why) in NOT_KEYED {
            assert!(own.keyed(path).is_none() && !why.is_empty(), "{path}");
        }
        let names = all
            .into_iter()
            .map(|(path, keyed)| format!("{path} {}", keyed.name()));
        names.collect()
    }

    #[test]
    fn the_list_comes_from_the_definitions() {
        let mut all = Vec::new();
        assert_eq!(NAMES.len(), 6);
        walk(&mut Sample::default(), "", &mut all);
        let is: Vec<_> = all
            .iter()
            .map(|(path, keyed)| (path.as_str(), *keyed))
            .collect();
        let two = Keyed::Numbers(2);
        assert_eq!(
            is,
            [
                ("number", Keyed::Number),
                ("two", two),
                ("yes", Keyed::Switch),
                ("maybe", Keyed::Number)
            ]
        );

        let here = ["at.s numbers", "show.picture switch", "show.shadow switch"];
        let drawn = OPENPBR
            .iter()
            .filter(|one| one.drawn && one.sort != Sort::Direction);
        let drawn: Vec<_> = drawn.map(|one| one.name).collect();
        assert!(drawn.len() > 8, "{drawn:?}");
        for (shape, own) in [
            ("box", &["size numbers", "round number"][..]),
            ("ball", &["radius number"]),
            ("cylinder", &["radius number", "height number"]),
            ("cone", &["radius number", "height number"]),
            ("plane", &["size numbers"]),
            ("capsule", &["radius number", "length number"]),
            ("stairs", &["size numbers"]),
            ("ramp", &["size numbers"]),
        ] {
            assert!(Body::SHAPES.contains(&shape));
            let is = list("shape", &format!(r#"{{"shape":"{shape}"}}"#));
            assert_eq!(is[..3], here);
            let (sizes, surface) = is[3..].split_at(own.len());
            let own = own.iter().map(|one| format!("body.params.{one}"));
            assert_eq!(sizes, own.collect::<Vec<_>>());
            let names = surface
                .iter()
                .map(|one| one.split([' ', '.']).nth(3).unwrap());
            assert_eq!(names.collect::<Vec<_>>(), drawn);
        }
        assert_eq!(list("point", "{}"), here);
        assert_eq!(
            list("camera", "{}"),
            [
                "body.sensor numbers",
                "body.lens number",
                "body.exposure.aperture number",
                "body.exposure.shutter number",
                "body.exposure.iso number",
                "body.exposure.filter number",
                "body.exposure.brighter number",
                "body.exposure.motionBlur number",
                "body.exposure.opens number",
            ]
        );
        let light = |shape: &str, more: &[&str]| {
            let is = list("light", &format!(r#"{{"shape":"{shape}"}}"#));
            let own = ["power number", "temperature number", "color color"];
            let own = own.iter().chain(more);
            let own = own.map(|one| format!("body.params.{one}"));
            assert_eq!(is[0], here[1]);
            assert_eq!(is[1..], own.collect::<Vec<_>>());
        };
        light("sun", &["size number", "shadows switch"]);
        light("point", &["size number", "reach number", "shadows switch"]);
        let all = [
            "size number",
            "reach number",
            "cone number",
            "soft number",
            "shadows switch",
        ];
        light("spot", &all);
        // What only a newer version knows takes everything, and so nothing.
        assert_eq!(list("shape", r#"{"shape":"torus","size":1}"#), here);
    }
}
