use kino_document::{Body, Entity, EntityId, Field, Is, Json, Place, Step};

use crate::args::{Args, check_color, missing};
use crate::envelope::Refusal;
use crate::work::{Done, Work, at_the_end};

type Group = Vec<(String, Json)>;

pub fn create(work: &mut Work, args: &mut Args) -> Done {
    let id: EntityId = args.take("id")?;
    let name = args.take("name")?;
    let kind: String = args.take("kind")?;
    let body = args.raw("body");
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
    let category = args.maybe("category")?;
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

pub fn rename(work: &mut Work, args: &mut Args) -> Done {
    let id = args.take("entity")?;
    let name: String = args.take("name")?;
    work.entity(id)?;
    work.set(Place::Entity(id), &[Step::Field("name")], &name)
}

/// Only what is given changes. A new shape starts with its usual size.
pub fn set_body(work: &mut Work, args: &mut Args) -> Done {
    let id = args.take("entity")?;
    let given = args.raw("body").ok_or_else(|| missing("body"))?;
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

/// Only what is given changes. A basic shape has one slot, and that is called `main`.
pub fn set_material(work: &mut Work, args: &mut Args) -> Done {
    let id = args.take("entity")?;
    let slot = args.maybe("slot")?.unwrap_or_else(|| "main".to_string());
    let values = args.raw("values").ok_or_else(|| missing("values"))?;
    let Is::Object(values) = values.is else {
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
        check_color(Some(&value))?;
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
