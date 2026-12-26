use kino_document::{
    Body, CameFrom, Entity, EntityId, Field, Is, Json, Map, Material, OPENPBR, Place, Property,
    Step, Value, range,
};

use crate::about::define;
use crate::args::{missing, within};
use crate::envelope::Refusal;
use crate::work::{Done, Work, between};

type Group = Vec<(String, Json)>;

define! {
    /// Makes something that can be put into scenes.
    Command "entity.create" => create, Edit, Quick, ["엔티티 만들기", "Make an entity"],
    Create {
        /// The new entity.
        id: EntityId = new,
        /// What it is called.
        name: String,
        /// What sort of thing it is.
        kind: String where ["shape", "point", "camera", "light"],
        /// What it is made of, with its measures in meters. A shape needs one. `origin` says
        /// what of it is where it is put: its `middle`, or the `floor` that it stands on, which
        /// is what a cylinder, a cone, a capsule, stairs and a ramp do unless this says something
        /// else. The `length` of a capsule is the straight part between its two round ends. A
        /// point is only seen while a film is made, and is in no picture.
        body: Option<Json> => [
            r#"{"shape":"box","origin":"floor","params":{"size":[1,2,3],"round":0.05}}"#,
            r#"{"shape":"ball","params":{"radius":0.5}}"#,
            r#"{"shape":"cylinder","params":{"radius":0.2,"height":1.5,"around":32}}"#,
            r#"{"shape":"cone","origin":"middle"}"#,
            r#"{"shape":"plane"}"#,
            r#"{"shape":"capsule","params":{"radius":0.25,"length":1.2}}"#,
            r#"{"shape":"stairs","params":{"size":[1.2,1.8,2.8],"steps":10}}"#,
            r#"{"shape":"ramp"}"#,
            r#"{"form":"arrow","color":{"space":"srgb","v":[0,0.6,1]}}"#,
            r#"{"lens":50}"#,
            r#"{"shape":"sun","params":{"power":50000}}"#,
        ],
        /// Where it is found in the library. Without one, what its kind says.
        category: Option<String>,
    }

    /// Gives an entity another name.
    Command "entity.rename" => rename, Edit, Quick, ["엔티티 이름 바꾸기", "Rename an entity"],
    Rename {
        /// The entity.
        entity: EntityId,
        /// What it is called from now on.
        name: String,
    }

    /// Changes what an entity is made of. Only what is given changes. A new shape starts with
    /// its usual size, and stands where the old one did.
    Command "entity.setBody" => set_body, Edit, Quick,
        ["모양과 크기 바꾸기", "Change the shape of an entity"] when ["entity", "shape"],
    SetBody {
        /// The entity.
        entity: EntityId,
        /// The part of its body that changes.
        body: Json => [
            r#"{"shape":"box","params":{"size":[1,2,3]}}"#,
            r#"{"shape":"ball"}"#,
            r#"{"origin":"floor","params":{"steps":12}}"#,
            r#"{"form":"ball"}"#,
            r#"{"lens":85}"#,
            r#"{"params":{"power":80000}}"#,
        ],
    }

    /// Changes how the surface of an entity looks. Only what is given changes. The names are
    /// those of OpenPBR Surface 1.1.
    Command "entity.setMaterial" => set_material, Edit, Quick,
        ["재질 바꾸기", "Change the material of an entity"] when ["entity", "shape"],
    SetMaterial {
        /// The entity.
        entity: EntityId,
        /// Which part of it. A basic shape has only `main`.
        slot: Option<String>,
        /// What changes. `material.values` has all names, and how far each number can go.
        values: Option<Json> => [
            r#"{"base_color":{"space":"srgb","v":[0.8,0.2,0.1]}}"#,
            r#"{"specular_roughness":0.2,"base_metalness":1}"#,
            r#"{"coat_weight":1,"subsurface_weight":0.5}"#,
        ],
        /// The pictures that values come from instead, by the same names. `picture.add` says what
        /// the `asset` of a file is. `null` takes one out.
        maps: Option<Json> => [
            r#"{"base_color":{"asset":"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08","size":[0.5,0.5]}}"#,
            r#"{"base_color":{"space":"p3"},"specular_roughness":null}"#,
        ],
    }

    /// Takes out what is written about the surface of an entity. It is grey plastic then.
    Command "entity.resetMaterial" => reset_material, Edit, Quick,
        ["재질을 처음으로", "Reset the material of an entity"] when ["entity", "shape"],
    ResetMaterial {
        /// The entity.
        entity: EntityId,
        /// Which part of it. A basic shape has only `main`.
        slot: Option<String>,
    }

    /// Writes down where an entity came from. Only what is given changes, and an empty text
    /// takes out what was there.
    Command "entity.setSourceInfo" => set_source, Edit, Quick,
        ["어디서 왔는지 적기", "Say where an entity came from"],
    SetSource {
        /// The entity.
        entity: EntityId,
        /// Who made it.
        by: Option<String>,
        /// What it may be used for: a name of SPDX such as `CC-BY-4.0`, or any other text.
        license: Option<String>,
        /// The address where it was found.
        url: Option<String>,
        /// When it was received, such as `2026-12-23`.
        date: Option<String>,
        /// Whether people made it, a model, or both.
        made: Option<String> where ["human", "mixed", "ai", "unknown"],
    }
}

fn create(work: &mut Work, args: Create) -> Done {
    let Create {
        id,
        name,
        kind,
        body,
        category,
    } = args;
    let (category_of_kind, body) = match kind.as_str() {
        "shape" => {
            let mut body = body.ok_or_else(|| missing("body"))?;
            let shape = body.get("shape").and_then(|shape| shape.is.text());
            let old = shape.is_none_or(|shape| ["box", "ball", "plane"].contains(&shape));
            let says = old || body.get("origin").is_some();
            if let (Is::Object(all), false) = (&mut body.is, says) {
                all.push(("origin".into(), Is::Text("floor".into()).into()));
            }
            ("prop", body)
        }
        "camera" | "point" => {
            let empty = || Is::Object(Vec::new()).into();
            (&*kind, body.unwrap_or_else(empty))
        }
        "light" => {
            let sun = || {
                Json::from(Is::Object(vec![(
                    "shape".into(),
                    Is::Text("sun".into()).into(),
                )]))
            };
            ("light", body.unwrap_or_else(sun))
        }
        _ => {
            let why = format!("nothing of the kind \"{kind}\" can be made");
            return Err(Refusal::bad(why).fix("the kinds are shape, point, camera and light"));
        }
    };
    let category = category.unwrap_or_else(|| category_of_kind.to_string());
    let body = known(&kind, body)?;
    add(work, id, name, kind, category, body)
}

pub fn add(
    work: &mut Work,
    id: EntityId,
    name: String,
    kind: String,
    category: String,
    body: Body,
) -> Done {
    let entity = Entity {
        id,
        name,
        order: between(work.project.end(None), None)?,
        kind,
        category,
        body,
        ..Entity::default()
    };
    work.create(Place::Entity(id), &entity)
}

fn rename(work: &mut Work, Rename { entity: id, name }: Rename) -> Done {
    work.entity(id)?;
    work.set(Place::Entity(id), &[Step::Field("name")], &name)
}

fn set_body(
    work: &mut Work,
    SetBody {
        entity: id,
        body: given,
    }: SetBody,
) -> Done {
    let entity = work.entity(id)?;
    if matches!(entity.body, Body::Drawing(_) | Body::Other(_)) {
        let why = "this version does not know what this entity is made of";
        return Err(Refusal::bad(why));
    }
    let mut body = group(entity.body.write())?;
    let given = group(given)?;
    let shape = |group: &Group| group.iter().find(|(name, _)| name == "shape").cloned();
    let (old, new) = (shape(&body), shape(&given));

    // Checked alone, because a newer version may have written more into the body than this one
    // knows, and that is fine.
    let mut alone = given.clone();
    alone.extend(old.clone().filter(|_| new.is_none()));
    known(&entity.kind, Is::Object(alone).into())?;

    if new.is_some() && new != old {
        body.retain(|(name, _)| name != "params");
    }
    put_over(&mut body, given);
    let body: Json = Is::Object(body).into();
    work.set(Place::Entity(id), &[Step::Field("body")], &body)
}

fn set_material(work: &mut Work, args: SetMaterial) -> Done {
    let group = |name, given: Option<Json>| match given.map(|json| json.is) {
        None => Ok(Group::new()),
        Some(Is::Object(all)) => Ok(all),
        Some(_) => Err(Refusal::bad(format!(
            "\"{name}\" should be a group in {{ }}"
        ))),
    };
    let (values, maps) = (group("values", args.values)?, group("maps", args.maps)?);
    for (name, value) in &values {
        check_value(name, value)?;
    }
    change_material(work, args.entity, args.slot, |material| {
        for (name, value) in values {
            material.base.insert(name, value.to()?);
        }
        for (name, given) in maps {
            property(&name, "maps")?;
            let old = material.maps.remove(&name);
            if given.is != Is::Nothing {
                let new = changed_map(old, given)?;
                material.maps.insert(name, new);
            }
        }
        Ok(())
    })
}

/// Checks only what is given, so that a picture from a newer version can still be moved.
fn changed_map(old: Option<Map>, given: Json) -> Done<Map> {
    let Is::Object(given) = given.is else {
        return Err(Refusal::bad("a picture should be a group in { } or null"));
    };
    for (field, json) in &given {
        if let Some((_, words)) = Map::WORDS.iter().find(|(name, _)| name == field) {
            let is: String = json.clone().to().map_err(|problem| problem.named(field))?;
            if !words.contains(&is.as_str()) {
                let words: Vec<_> = words.iter().map(|word| format!("\"{word}\"")).collect();
                let why = format!("\"{field}\" cannot be \"{is}\"");
                return Err(Refusal::bad(why).fix(format!("it is one of {}", words.join(", "))));
            }
        } else if field == "way" {
            let is: i64 = json.clone().to().map_err(|problem| problem.named(field))?;
            if !(1..=2).contains(&is) {
                let why = format!("\"way\" cannot be {is}");
                return Err(Refusal::bad(why).fix("it is 1 or 2"));
            }
        } else if !["asset", "name", "uv", "move", "size", "turn"].contains(&field.as_str()) {
            return Err(Refusal::bad(format!("a picture has no \"{field}\"")));
        }
    }
    let says_way = given.iter().any(|(field, _)| field == "way");
    let old = old.unwrap_or_default();
    let mut all = match old.write().is {
        Is::Object(all) => all,
        _ => Group::new(),
    };
    put_over(&mut all, given);
    let mut new: Map = Json::from(Is::Object(all)).to()?;
    // The same file may be turned by hand already, so only another one stands upright.
    if !says_way && new.asset != old.asset {
        new.way = 2;
    }
    if !Map::is_asset(&new.asset) {
        let why = "\"asset\" should be the SHA-256 of a picture, 64 digits from 0 to f";
        return Err(Refusal::bad(why).fix("picture.add answers with it"));
    }
    within(range::picture(&new))?;
    Ok(new)
}

fn reset_material(work: &mut Work, args: ResetMaterial) -> Done {
    change_material(work, args.entity, args.slot, |material| {
        material.base.clear();
        Ok(())
    })
}

/// Lets `change` change the material of one part. One that says nothing is not written.
fn change_material(
    work: &mut Work,
    id: EntityId,
    slot: Option<String>,
    change: impl FnOnce(&mut Material) -> Done,
) -> Done {
    let entity = work.entity(id)?;
    if entity.body.origin().is_none() {
        let why = format!("a \"{}\" of this sort has no surface", entity.kind);
        return Err(Refusal::bad(why));
    }
    let slot = slot.unwrap_or_else(|| "main".to_string());
    if slot != "main" {
        let why = format!("a basic shape has no part \"{slot}\"");
        return Err(Refusal::bad(why).fix("its only part is main"));
    }
    let mut materials = entity.materials.clone();
    let mut material = materials.get(&slot).cloned().unwrap_or_default();
    let nothing = material == Material::default();
    change(&mut material)?;
    if material != Material::default() {
        materials.insert(slot, material);
    } else if !nothing {
        materials.remove(&slot);
    }
    work.set(Place::Entity(id), &[Step::Field("materials")], &materials)
}

/// Whether this can be written about a surface. What changes with time or is calculated goes
/// everywhere, and a fixed value has to be of the right sort and in its range.
pub fn check_value(name: &str, json: &Json) -> Done {
    let known = property(name, "values")?;
    let value: Value<Json> = json.clone().to().map_err(|problem| problem.named(name))?;
    value
        .fixed()
        .map_or(Ok(()), |json| within(range::value(known, json)))
}

/// The value with this name, which stands in the group `of`.
fn property(name: &str, of: &str) -> Done<&'static Property> {
    Property::named(name).ok_or_else(|| {
        // The first word is the group that a value belongs to.
        let group = name.split('_').next().unwrap_or(name);
        let names = OPENPBR.iter().map(|one| one.name);
        let near: Vec<_> = names
            .filter(|one| one.split('_').next() == Some(group))
            .collect();
        let why = format!("\"{name}\" is not known in \"{of}\"");
        let fix = match near[..] {
            [] => "material.values has all names".into(),
            _ => format!("there are {}", near.join(", ")),
        };
        Refusal::bad(why).fix(fix)
    })
}

fn set_source(work: &mut Work, args: SetSource) -> Done {
    let id = args.entity;
    let mut source = work.entity(id)?.source.clone();
    if let Some(made) = &args.made
        && !CameFrom::MADE.contains(&made.as_str())
    {
        let why = format!("\"made\" cannot be \"{made}\"");
        return Err(Refusal::bad(why).fix(format!("it is one of {}", CameFrom::MADE.join(", "))));
    }
    for (to, is) in [
        (&mut source.by, args.by),
        (&mut source.license, args.license),
        (&mut source.url, args.url),
        (&mut source.date, args.date),
        (&mut source.made, args.made),
    ] {
        *to = is.unwrap_or_else(|| std::mem::take(to));
    }
    work.set(Place::Entity(id), &[Step::Field("source")], &source)
}

fn group(json: Json) -> Done<Group> {
    match json.is {
        Is::Object(all) => Ok(all),
        _ => Err(Refusal::bad("\"body\" should be a group in { }")),
    }
}

fn put_over(all: &mut Group, given: Group) {
    for (name, new) in given {
        match (all.iter_mut().find(|(is, _)| *is == name), new) {
            (
                Some((
                    _,
                    Json {
                        is: Is::Object(old),
                        ..
                    },
                )),
                Json {
                    is: Is::Object(new),
                    ..
                },
            ) if name == "params" => put_over(old, new),
            (Some((_, old)), new) => *old = new,
            (None, new) => all.push((name, new)),
        }
    }
}

/// Reads a body in which this version knows everything.
fn known(kind: &str, json: Json) -> Done<Body> {
    let shape = json.get("shape").cloned();
    let body = Body::of(kind, json).map_err(|problem| {
        // A number that is not whole cannot even be read, so nothing else says how many there
        // can be.
        let shape = shape.map(|shape| ("shape".into(), shape));
        let usual = Body::of(kind, Is::Object(shape.into_iter().collect()).into());
        let counts = usual.map(|body| body.counts()).unwrap_or_default();
        let name = problem.name.clone().unwrap_or_default();
        let mut counts = counts.into_iter().flatten();
        let is = counts.find(|(path, ..)| path.rsplit('.').next() == Some(&*name));
        let refusal = Refusal::from(problem.named("body"));
        match is {
            Some((_, _, [least, most])) => {
                refusal.fix(format!("write a whole number from {least} to {most}"))
            }
            None => refusal,
        }
    })?;
    if matches!(body, Body::Drawing(_) | Body::Other(_)) {
        let why = "there is no such \"shape\" in the body";
        let all = Body::SHAPES.join(", ");
        return Err(Refusal::bad(why).fix(format!("the shapes are {all}, and sun for a light")));
    }
    if let Some(name) = body.stranger() {
        let why = format!("\"{name}\" is not known in this body");
        return Err(Refusal::bad(why));
    }
    let form = match &body {
        Body::Point(point) => Some(&*point.form),
        _ => None,
    };
    for (name, is, words) in [
        ("origin", body.origin(), &Body::ORIGINS[..]),
        ("form", form, &Body::FORMS),
    ] {
        if let Some(is) = is.filter(|is| !words.contains(is)) {
            let why = format!("\"{name}\" cannot be \"{is}\"");
            let fix = format!("it is one of {}", words.join(", "));
            return Err(Refusal::bad(why).fix(fix));
        }
    }
    within(range::body(&body))?;
    Ok(body)
}
