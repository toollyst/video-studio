use std::collections::BTreeMap;

use kino_document::{
    Body, Change, CodeId, Entity, EntityId, Field, Is, Json, Map, Material, OPENPBR, Part, Place,
    PlacementId, Project, Property, SceneId, Step, Value, range, way_to_body,
};
use kino_math::Time;

use super::placement::take_out;
use super::set::{born_again, find_ids, put_ids};

use crate::about::define;
use crate::args::{missing, within};
use crate::envelope::Refusal;
use crate::names::Called;
use crate::work::{Done, Work, between};

type Group = Vec<(String, Json)>;

define! {
    /// Makes something that can be put into scenes.
    Command "entity.create" => create, Edit, Quick, ["엔티티 만들기", "Make an entity"],
    Create {
        /// The new entity.
        id: EntityId = new,
        /// What it is called.
        name: Called,
        /// What it is from the start, as its part `main`. Without it the entity is empty, and
        /// `entity.attach` puts into it what somebody wants.
        kind: Option<String> where ["shape", "point", "camera", "light", "group"] => ["\"shape\""],
        /// What that is made of, with its measures in meters. A shape needs one. `origin` says
        /// what of it is where it is put: its `middle`, or the `floor` that it stands on, which
        /// is what a cylinder, a cone, a capsule, stairs and a ramp do unless this says something
        /// else. The `length` of a capsule is the straight part between its two round ends. A
        /// point is only seen while a film is made, and is in no picture. A light is a `sun` of so
        /// many lux, a `point` that shines all around, or a `spot` with a `cone` of so many
        /// degrees, of which the part `soft` gets darker towards the edge. The `power` of those
        /// two is in lumens, or with `"unit":"candela"` how bright their middle is. Each can have
        /// a `temperature` in kelvins and the `color` of something in front of it, and without
        /// `shadows` its light goes through everything. A group has a `scene`, and is all that
        /// stands in there.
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
            r#"{"scene":"sc_01kdvdna02e008000000000002"}"#,
            r#"{"shape":"sun","params":{"power":50000}}"#,
            r#"{"shape":"point","params":{"power":800,"temperature":2700}}"#,
            r#"{"shape":"spot","params":{"power":3000,"cone":30,"soft":0.2}}"#,
        ],
        /// Where it is found in the library. Without one, what its kind says.
        category: Option<String> where [
            "person", "vehicle", "prop", "background", "light", "camera", "sound", "title", "point"
        ],
    }

    /// Gives an entity another name.
    Command "entity.rename" => rename, Edit, Quick, ["엔티티 이름 바꾸기", "Rename an entity"],
    Rename {
        /// The entity.
        entity: EntityId,
        /// What it is called from now on.
        name: Called,
    }

    /// Says what an entity is for whoever makes the film. It is found under that in the library.
    Command "entity.setCategory" => set_category, Edit, Quick,
        ["종류 바꾸기", "Change what an entity counts as"],
    SetCategory {
        /// The entity.
        entity: EntityId,
        /// What it counts as from now on.
        category: String where [
            "person", "vehicle", "prop", "background", "light", "camera", "sound", "title", "point"
        ],
    }

    /// Says how fast an entity usually goes. Ways that are drawn with `motion.drawPath` from now on
    /// take as long as that says, and those that are there stay as they are.
    Command "entity.setCruise" => set_cruise, Edit, Quick,
        ["보통 빠르기", "Say how fast it usually goes"],
    SetCruise {
        /// The entity.
        entity: EntityId,
        /// In meters per second, more than 0. Without it as fast as its category: 1.4 for people,
        /// 13.9 for vehicles, and 1 for all others.
        speed: Option<f64> => ["1.4", "13.9"],
    }

    /// Makes another entity that is the same, right after it in the library. From then on
    /// neither changes with the other one. One that is made of others gets a scene of its own in
    /// which they stand, and only these others are the same entities in both. It stands nowhere
    /// yet.
    Command "entity.duplicate" => duplicate, Edit, Quick,
        ["엔티티 복제", "Duplicate an entity"],
    Duplicate {
        /// The new entity.
        id: EntityId = new,
        /// The one that it becomes the same as.
        entity: EntityId,
        /// What the new one is called. Without it as the old one, with the next number.
        name: Option<Called>,
    }

    /// Takes an entity out of the project, everywhere it stands and with all its motions. What
    /// looked at it goes on looking where it was last. What went along with it goes by itself,
    /// from where that is. A shot that it filmed has no camera then.
    Command "entity.delete" => delete, Delete, Quick, ["엔티티 지우기", "Delete an entity"],
    Remove {
        /// What goes away.
        entity: EntityId,
        /// The moment of its scenes at which nothing else moves by this. Without one the
        /// beginning.
        t: Option<Time>,
        /// Instead of `t` the moment of the film, as the shot on screen shows it. In all other
        /// scenes it is the beginning.
        film_t as "T": Option<Time>,
    }

    /// Changes what a part of an entity is made of. Only what is given changes. A new shape starts with
    /// its usual size, and stands where the old one did. A size that changes with time goes on
    /// doing that.
    Command "entity.setBody" => set_body, Edit, Quick,
        ["모양과 크기 바꾸기", "Change the shape of an entity"] when ["entity", "shape"],
    SetBody {
        /// The entity.
        entity: EntityId,
        /// Which part of it. Without one `main`, or the only one that it has.
        part: Option<String> => ["\"glow\""],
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
        /// The name of the material, as its shapes say it. Without one `main`.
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
        /// The name of the material, as its shapes say it. Without one `main`.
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
    let kinds = kind.as_deref().unwrap_or("shape");
    let usual = if ["camera", "light", "point"].contains(&kinds) {
        kinds
    } else {
        "prop"
    };
    let category = category.unwrap_or_else(|| usual.into());
    let name = name.some()?;
    let Some(kind) = kind else {
        if body.is_some() {
            let why = "a \"body\" needs a \"kind\" that says what it is";
            return Err(Refusal::bad(why));
        }
        return make(work, id, name, category, None);
    };
    let body = new_body(&kind, body)?;
    make(work, id, name, category, Some((kind, body)))
}

/// What something new is made of, when somebody says no more than this about it.
pub(super) fn new_body(kind: &str, body: Option<Json>) -> Done<Body> {
    let empty = || Json::from(Is::Object(Vec::new()));
    let body = match kind {
        "shape" => {
            let mut body = body.ok_or_else(|| missing("body"))?;
            let shape = body.get("shape").and_then(|shape| shape.is.text());
            let old = shape.is_none_or(|shape| ["box", "ball", "plane"].contains(&shape));
            let says = old || body.get("origin").is_some();
            if let (Is::Object(all), false) = (&mut body.is, says) {
                all.push(("origin".into(), Is::Text("floor".into()).into()));
            }
            body
        }
        "light" => body.unwrap_or_else(|| {
            let sun = ("shape".into(), Is::Text("sun".into()).into());
            Is::Object(vec![sun]).into()
        }),
        _ => body.unwrap_or_else(empty),
    };
    known(kind, body)
}

/// Makes an entity with this as its only part.
pub fn add(
    work: &mut Work,
    id: EntityId,
    name: String,
    kind: String,
    category: String,
    body: Body,
) -> Done {
    make(work, id, name, category, Some((kind, body)))
}

fn make(
    work: &mut Work,
    id: EntityId,
    name: String,
    category: String,
    is: Option<(String, Body)>,
) -> Done {
    let mut entity = is.map_or_else(Entity::default, |(kind, body)| {
        let entity = Entity::made_of(&kind, body);
        let has_eyes = has_eyes(&kind);
        let forward = if has_eyes { AHEAD } else { entity.forward };
        Entity { forward, ..entity }
    });
    entity.id = id;
    entity.name = name;
    entity.order = between(work.project.end(None), None)?;
    entity.category = category;
    work.create(Place::Entity(id), &entity)
}

/// Which way a camera looks and a light shines.
pub(super) const AHEAD: [f64; 3] = [0.0, 0.0, -1.0];

pub(super) fn has_eyes(kind: &str) -> bool {
    ["camera", "light"].contains(&kind)
}

/// The part that somebody means: the one with this name, or else `main` or the only one there is.
pub fn part_of<'a>(entity: &'a Entity, name: Option<&'a str>) -> Done<(&'a str, &'a Part)> {
    let mut all = entity.bodies();
    let found = match name {
        Some(name) => entity.parts.get(name).map(|part| (name, part)),
        None => match (all.next(), all.next()) {
            (Some(one), None) => Some(one),
            (first, _) => first.filter(|(name, _)| *name == Part::MAIN),
        },
    };
    found.ok_or_else(|| {
        let names: Vec<&str> = entity.parts.keys().map(String::as_str).collect();
        let why = match name {
            Some(name) => format!("\"{}\" has no part \"{name}\"", entity.name),
            None if names.is_empty() => format!("\"{}\" is empty", entity.name),
            None => format!("\"{}\" has more than one part", entity.name),
        };
        let fix = match names[..] {
            [] => "entity.attach puts something into it".to_string(),
            _ => format!("its parts are {}", names.join(", ")),
        };
        Refusal::bad(why).fix(fix)
    })
}

fn rename(work: &mut Work, Rename { entity: id, name }: Rename) -> Done {
    work.entity(id)?;
    work.set(Place::Entity(id), &[Step::Field("name")], &name.some()?)
}

fn set_category(work: &mut Work, args: SetCategory) -> Done {
    work.entity(args.entity)?;
    let at = Place::Entity(args.entity);
    work.set(at, &[Step::Field("category")], &args.category)
}

fn set_cruise(work: &mut Work, args: SetCruise) -> Done {
    work.entity(args.entity)?;
    if args.speed.is_some_and(|is| !(is > 0.0 && is.is_finite())) {
        let why = Refusal::bad("\"speed\" is more than 0");
        return Err(why.fix("leave it out for the usual one of its category"));
    }
    let at = Place::Entity(args.entity);
    work.set(at, &[Step::Field("cruise")], &args.speed)
}

fn duplicate(work: &mut Work, args: Duplicate) -> Done {
    copied(work, args).map(|_| ())
}

/// Says also which id of the old one is which of the new one.
pub(super) fn copied(work: &mut Work, args: Duplicate) -> Done<BTreeMap<String, String>> {
    let Duplicate {
        id,
        entity: old,
        name,
    } = args;
    let entity = work.entity(old)?;
    let project = &*work.project;
    if project.within.values().any(|(group, _)| *group == old) {
        let why = format!(
            "\"{}\" is a group, which cannot be duplicated yet",
            entity.name
        );
        return Err(Refusal::bad(why));
    }
    let orders = project.entities.values().map(|one| &one.order);
    let after = orders.filter(|order| **order > entity.order).min();
    let order = between(Some(&entity.order), after)?;
    let name = name.map(Called::some).transpose()?;
    let name = name.unwrap_or_else(|| next_name(project, &entity.name));
    let mut json = entity.write();
    let mut ids = born_again(&mut json, &id.to_string(), &|n, kind| id.nth(n, kind));
    // Every scene in it is another one too, with all that stands there.
    let inside = scenes_in(project, entity, &name)?;
    let mut count = ids.len() as u64;
    for (_, is) in &inside {
        find_ids(Some(is), &mut |one| {
            if !ids.contains_key(one) {
                count += 1;
                ids.insert(one.into(), id.nth(count, &one[..2]));
            }
        });
    }
    put_ids(&mut json, &ids);
    let new = Entity {
        name,
        order,
        ..json.to()?
    };
    let codes = project.codes.iter().filter(|((of, _), _)| *of == old);
    let codes = codes.filter_map(|((_, code), text)| {
        let new = CodeId::parse(ids.get(&code.to_string())?)?;
        let is = Is::Object(vec![("text".into(), text.write())]).into();
        let at = Place::Code(id, new);
        Some(Change::Create { at, is })
    });
    let codes: Vec<_> = codes.collect();
    work.create(Place::Entity(id), &new)?;
    for code in codes {
        work.change(code)?;
    }
    for (at, mut is) in inside {
        put_ids(&mut is, &ids);
        let scene = |id: SceneId| ids.get(&id.to_string()).and_then(|id| SceneId::parse(id));
        let stands = |id: PlacementId| {
            ids.get(&id.to_string())
                .and_then(|id| PlacementId::parse(id))
        };
        let at = match at {
            Place::Scene(id) => scene(id).map(Place::Scene),
            Place::Placement(of, id) => scene(of)
                .zip(stands(id))
                .map(|(of, id)| Place::Placement(of, id)),
            Place::Motion(of, id) => scene(of)
                .zip(stands(id))
                .map(|(of, id)| Place::Motion(of, id)),
            _ => None,
        };
        if let Some(at) = at {
            work.change(Change::Create { at, is })?;
        }
    }
    Ok(ids)
}

/// The scenes that are in an entity, and what stands and moves there, as they are written. Those
/// that are called as it is are called `name`.
fn scenes_in(project: &Project, entity: &Entity, name: &str) -> Done<Vec<(Place, Json)>> {
    let scenes = entity.parts.values().filter_map(|part| match &part.body {
        Body::Group(body) => Some(body.scene),
        _ => None,
    });
    let (mut all, mut order) = (Vec::new(), None);
    for id in kino_math::set(scenes) {
        let Some(scene) = project.scenes.get(&id) else {
            continue;
        };
        let last = order.take().or_else(|| {
            project
                .scenes
                .values()
                .map(|scene| scene.order.clone())
                .max()
        });
        let mut new = scene.clone();
        new.order = between(last.as_ref(), None)?;
        order = Some(new.order.clone());
        if new.name == entity.name {
            new.name = name.into();
        }
        all.push((Place::Scene(id), new.write()));
        let stands = project.placements.iter().filter(|(_, (of, _))| *of == id);
        all.extend(stands.map(|(one, (_, is))| (Place::Placement(id, *one), is.write())));
        let moves = project.motions.iter().filter(|((of, _), _)| *of == id);
        all.extend(moves.map(|((_, one), is)| (Place::Motion(id, *one), is.write())));
    }
    Ok(all)
}

/// "Box 2" after "Box" and after "Box 1", or the first number above that which is still free.
fn next_name(project: &Project, name: &str) -> String {
    let number = |text: &str| text.parse::<u32>().ok().filter(|n| *n < u32::MAX);
    let split = name.rsplit_once(' ');
    let split = split.and_then(|(name, last)| Some((name, number(last)?)));
    let (name, mut n) = split.unwrap_or((name, 1));
    loop {
        n += 1;
        let next = format!("{name} {n}");
        if project.entities.values().all(|one| one.name != next) || n == u32::MAX {
            return next;
        }
    }
}

fn delete(work: &mut Work, args: Remove) -> Done {
    let id = args.entity;
    work.entity(id)?;
    let all = work.project.placements.iter();
    let all = all.filter(|(_, (_, one))| one.entity == id);
    let all: Vec<_> = all.map(|(id, _)| *id).collect();
    take_out(work, &all, args.t, args.film_t)?;
    let project = &*work.project;
    // What stands in a group is a part of it.
    let moves = project.within_motions.keys().filter(|(of, _)| *of == id);
    let moves = moves.map(|(of, one)| Place::WithinMotion(*of, *one));
    let inside = project.within.iter().filter(|(_, (of, _))| *of == id);
    let inside = inside.map(|(one, _)| Place::Within(id, *one));
    let codes = project.codes.keys().filter(|(of, _)| *of == id);
    let codes = codes.map(|(of, code)| Place::Code(*of, *code));
    let its: Vec<Place> = moves.chain(inside).chain(codes).collect();
    for at in its {
        work.delete(at)?;
    }
    work.delete(Place::Entity(id))
}

pub fn set_body(
    work: &mut Work,
    SetBody {
        entity: id,
        part,
        body: given,
    }: SetBody,
) -> Done {
    let entity = work.entity(id)?;
    let (name, part) = part_of(entity, part.as_deref())?;
    let (name, kind) = (name.to_string(), &*part.kind);
    if matches!(part.body, Body::Drawing(_) | Body::Other(_)) {
        let why = "this version does not know what this entity is made of";
        return Err(Refusal::bad(why));
    }
    let mut body = group(part.body.write())?;
    let given = group(given)?;
    let shape = |group: &Group| group.iter().find(|(name, _)| name == "shape").cloned();
    let (old, new) = (shape(&body), shape(&given));

    // Checked alone, because a newer version may have written more into the body than this one
    // knows, and that is fine.
    let mut alone = given.clone();
    alone.extend(old.clone().filter(|_| new.is_none()));
    known(kind, Is::Object(alone).into())?;

    if new.is_some() && new != old {
        let to = new.as_ref().and_then(|(_, shape)| shape.is.text());
        let from = old.as_ref().and_then(|(_, shape)| shape.is.text());
        // Another sort of light keeps what it has as well.
        let stays = match (from, to) {
            _ if kind != "light" => &[][..],
            (Some("sun"), _) | (_, Some("sun")) => &["temperature", "color", "shadows"],
            _ => &[
                "temperature",
                "color",
                "power",
                "unit",
                "size",
                "reach",
                "shadows",
            ],
        };
        body.retain_mut(|(name, is)| {
            if let (Is::Object(all), "params") = (&mut is.is, &**name) {
                all.retain(|(name, _)| stays.contains(&&**name));
                return !all.is_empty();
            }
            true
        });
    }
    put_over(&mut body, given);
    let body: Json = Is::Object(body).into();
    let way = [
        Step::Field("parts"),
        Step::Name(name.as_str().into()),
        Step::Field("body"),
    ];
    work.set(Place::Entity(id), &way, &body)?;
    sizes_fit(work, id, &name)
}

/// The size of a plane is two numbers and that of a box three, so what changes it over time does
/// not say anything of the other one. It keeps its width and its depth, and is as high as it is
/// without it.
fn sizes_fit(work: &mut Work, id: EntityId, part: &str) -> Done {
    let way = format!("{}.params.size", way_to_body(part));
    let usual = match &part_of(work.entity(id)?, Some(part))?.1.body {
        Body::Plane(_) => None,
        Body::Box(is) => is.params.size.fixed(),
        Body::Stairs(is) => is.params.size.fixed(),
        Body::Ramp(is) => is.params.size.fixed(),
        _ => return Ok(()),
    };
    let high = usual.map(|size| size[1]);
    let fit = |json: &mut Json, high: Option<f64>| match (json.clone().to::<Vec<f64>>(), high) {
        (Ok(is), None) if is.len() == 3 => *json = [is[0], is[2]].write(),
        (Ok(is), Some(high)) if is.len() == 2 => *json = [is[0], high, is[1]].write(),
        _ => {}
    };
    let project = &*work.project;
    let its = |own: &PlacementId| {
        project
            .placements
            .get(own)
            .is_some_and(|is| is.1.entity == id)
    };
    let all = project.motions.iter().filter(|((_, own), _)| its(own));
    let mut changed = Vec::new();
    for ((scene, own), motion) in all {
        for (take, is) in motion.takes.iter().enumerate() {
            for (layer, is) in is.layers.iter().enumerate() {
                let rows = is.channels.iter().enumerate();
                for (row, channel) in rows.filter(|(_, row)| row.field == way) {
                    let mut keys = channel.keys.clone();
                    // One that adds to the size does not make it higher, and a handle says how
                    // much further it is than its key.
                    let own_high = high.map(|high| if is.mode == "add" { 0.0 } else { high });
                    for key in &mut keys {
                        fit(&mut key.v, own_high);
                        for handle in [&mut key.r#in, &mut key.out].into_iter().flatten() {
                            fit(&mut handle.v, high.map(|_| 0.0));
                        }
                    }
                    if keys != channel.keys {
                        let field = Step::Field;
                        let [take, layer, row] = [take, layer, row].map(Step::At);
                        let layer = [field("takes"), take, field("layers"), layer];
                        let row = [field("channels"), row, field("keys")];
                        let way = [&layer[..], &row].concat();
                        changed.push((Place::Motion(*scene, *own), way, keys));
                    }
                }
            }
        }
    }
    for (at, way, keys) in changed {
        work.set(at, &way, &keys)?;
    }
    Ok(())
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

/// The material that somebody means: the one with this name, or else `main` or the only one that
/// a shape in there looks like.
pub fn slot_of(entity: &Entity, slot: Option<String>) -> Done<String> {
    let shapes = entity.bodies().map(|(_, part)| part);
    let shapes = shapes.filter(|part| part.body.origin().is_some());
    let mut names: Vec<&str> = shapes.map(|part| &*part.material).collect();
    names.dedup();
    if names.is_empty() {
        let why = format!("a \"{}\" of this sort has no surface", entity.kind());
        return Err(Refusal::bad(why));
    }
    let slot = slot.unwrap_or_else(|| {
        // Of only one it is clear which one is meant.
        let only = names.first().filter(|_| names.len() == 1);
        only.map_or(Part::MAIN, |name| name).to_string()
    });
    if !names.contains(&&*slot) {
        let why = format!("no shape in it looks like a material \"{slot}\"");
        return Err(Refusal::bad(why).fix(format!("they look like {}", names.join(", "))));
    }
    Ok(slot)
}

/// Lets `change` change the material of one part. One that says nothing is not written.
fn change_material(
    work: &mut Work,
    id: EntityId,
    slot: Option<String>,
    change: impl FnOnce(&mut Material) -> Done,
) -> Done {
    let entity = work.entity(id)?;
    let slot = slot_of(entity, slot)?;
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
            ) if ["params", "exposure"].contains(&name.as_str()) => put_over(old, new),
            (Some((_, old)), new) => *old = new,
            (None, new) => all.push((name, new)),
        }
    }
}

/// Reads a body in which this version knows everything.
pub fn known(kind: &str, json: Json) -> Done<Body> {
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
        let lights = Body::LIGHTS.join(", ");
        let fix = format!("the shapes are {all}, and for a light {lights}");
        return Err(Refusal::bad(why).fix(fix));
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
