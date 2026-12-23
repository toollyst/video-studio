use kino_document::{Body, Entity, EntityId, Field, Is, Json, Place, Step};

use crate::args::{Args, missing};
use crate::envelope::Refusal;
use crate::work::{Done, Work, at_the_end};

type Group = Vec<(String, Json)>;

pub fn create(work: &mut Work, args: &mut Args) -> Done {
    let id: EntityId = args.take("id")?;
    let name = args.take("name")?;
    let kind: String = args.take("kind")?;
    let body = args.raw("body");
    let (category, body) = match kind.as_str() {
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
    let entity = Entity {
        id,
        name,
        order: at_the_end(work.project.entities.values().map(|entity| &entity.order))?,
        category: args
            .maybe("category")?
            .unwrap_or_else(|| category.to_string()),
        body: known(&kind, body)?,
        kind,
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
    Ok(body)
}
