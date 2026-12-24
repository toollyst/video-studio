use kino_document::{Body, Entity, EntityId, Field, Is, Json, Place, Step};

use crate::about::define;
use crate::args::{check_color, missing};
use crate::envelope::Refusal;
use crate::work::{Done, Work, at_the_end};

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
        kind: String where ["shape", "camera", "light"],
        /// What it is made of, with its measures in meters. A shape needs one.
        body: Option<Json> => [
            r#"{"shape":"box","params":{"size":[1,2,3]}}"#,
            r#"{"shape":"ball","params":{"radius":0.5}}"#,
            r#"{"shape":"plane"}"#,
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
    /// its usual size.
    Command "entity.setBody" => set_body, Edit, Quick,
        ["모양과 크기 바꾸기", "Change the shape of an entity"] when ["entity", "shape"],
    SetBody {
        /// The entity.
        entity: EntityId,
        /// The part of its body that changes.
        body: Json => [
            r#"{"shape":"box","params":{"size":[1,2,3]}}"#,
            r#"{"shape":"ball"}"#,
            r#"{"lens":85}"#,
            r#"{"params":{"power":80000}}"#,
        ],
    }

    /// Changes how the surface of an entity looks. Only what is given changes.
    Command "entity.setMaterial" => set_material, Edit, Quick,
        ["색 바꾸기", "Change the color of an entity"] when ["entity", "shape"],
    SetMaterial {
        /// The entity.
        entity: EntityId,
        /// Which part of it. A basic shape has only `main`.
        slot: Option<String>,
        /// What changes.
        values: Json => [r#"{"base_color":{"space":"srgb","v":[0.8,0.2,0.1]}}"#],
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
        "shape" => ("prop", body.ok_or_else(|| missing("body"))?),
        "camera" => (
            "camera",
            body.unwrap_or_else(|| Is::Object(Vec::new()).into()),
        ),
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
            return Err(Refusal::bad(why).fix("the kinds are shape, camera and light"));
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
        order: at_the_end(work.project.entities.values().map(|entity| &entity.order))?,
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
    if matches!(entity.body, Body::Other(_)) {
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
    let id = args.entity;
    let slot = args.slot.unwrap_or_else(|| "main".to_string());
    let Is::Object(values) = args.values.is else {
        return Err(Refusal::bad("\"values\" should be a group in { }"));
    };
    let entity = work.entity(id)?;
    if !matches!(entity.body, Body::Box(_) | Body::Ball(_) | Body::Plane(_)) {
        let why = format!("nothing on a \"{}\" of this sort has a color", entity.kind);
        return Err(Refusal::bad(why));
    }
    let mut materials = entity.materials.clone();
    for (name, value) in values {
        if name != "base_color" {
            let why = format!("\"{name}\" is not known in \"values\"");
            return Err(Refusal::bad(why).fix("what can be set is base_color"));
        }
        check_color(Some(&value), true)?;
        let base = inside(inside(&mut materials, &slot)?, "base")?;
        *inside(base, &name)? = value;
    }
    work.set(Place::Entity(id), &[Step::Field("materials")], &materials)
}

/// What a group has under this name, which is an empty group when there was nothing.
fn inside<'a>(json: &'a mut Json, name: &str) -> Done<&'a mut Json> {
    let Is::Object(all) = &mut json.is else {
        return Err(Refusal::bad("the materials there cannot be read"));
    };
    let at = all.iter().position(|(is, _)| is == name);
    let at = at.unwrap_or_else(|| {
        all.push((name.into(), Is::Object(Vec::new()).into()));
        all.len() - 1
    });
    Ok(&mut all[at].1)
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
    let body = Body::of(kind, json).map_err(|problem| problem.named("body"))?;
    let unknown = match &body {
        Body::Box(body) => [&body.unknown, &body.params.unknown],
        Body::Ball(body) => [&body.unknown, &body.params.unknown],
        Body::Plane(body) => [&body.unknown, &body.params.unknown],
        Body::Camera(body) => [&body.unknown, &body.unknown],
        Body::Sun(body) => {
            if body.params.power.fixed().is_some_and(|power| *power < 0.0) {
                return Err(Refusal::range("\"power\" cannot be below 0"));
            }
            [&body.unknown, &body.params.unknown]
        }
        Body::Other(_) => {
            let why = "there is no such \"shape\" in the body";
            return Err(
                Refusal::bad(why).fix("the shapes are box, ball and plane, and sun for a light")
            );
        }
    };
    if let Some((name, _)) = unknown.into_iter().flatten().next() {
        let why = format!("\"{name}\" is not known in this body");
        return Err(Refusal::bad(why));
    }
    has_size(&body)?;
    Ok(body)
}

/// What has no size cannot be seen. A file in which it stands can be opened all the same.
pub fn has_size(body: &Body) -> Done {
    let (name, all) = match body {
        Body::Box(body) => ("size", body.params.size.fixed().map(|all| all.to_vec())),
        Body::Plane(body) => ("size", body.params.size.fixed().map(|all| all.to_vec())),
        Body::Ball(body) => ("radius", body.params.radius.fixed().map(|r| vec![*r])),
        Body::Camera(body) if body.sensor.iter().any(|x| *x <= 0.0) => ("sensor", Some(vec![0.0])),
        Body::Camera(body) => ("lens", body.lens.fixed().map(|lens| vec![*lens])),
        Body::Sun(_) | Body::Other(_) => return Ok(()),
    };
    if all.is_some_and(|all| all.iter().any(|x| *x <= 0.0)) {
        return Err(Refusal::range(format!("\"{name}\" has to be more than 0")));
    }
    Ok(())
}
