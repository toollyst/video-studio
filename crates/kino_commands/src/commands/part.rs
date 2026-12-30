//! What an entity is made of: shapes, lights, cameras and points that are put into it.

use kino_document::{
    Body, Entity, EntityId, Json, Names, Part, PartAt, Place, Step, Turn, TurnAxes,
};
use kino_math::{AxisOrder, Quat, add, cross, dot, unit};

use super::entity::{AHEAD, has_eyes, new_body, part_of};
use super::placement::{direction, size};
use super::turning::{order_named, too_far};
use crate::about::define;
use crate::envelope::Refusal;
use crate::shape::OrNull;
use crate::work::{Done, Work};

define! {
    /// Puts something into an entity: a shape, a light, a camera or a point. An entity can have as
    /// many as somebody wants, and wherever it goes all of them go along. A camera or a light
    /// looks where the front of the entity is, unless this says something else.
    Command "entity.attach" => attach, Edit, Quick,
        ["엔티티에 붙이기", "Put something into an entity"] when ["entity"],
    Attach {
        /// The entity.
        entity: EntityId,
        /// What sort of thing it is.
        kind: String where ["shape", "point", "camera", "light"],
        /// What it is made of, as in `entity.create`.
        body: Option<Json> => [
            r#"{"shape":"point","params":{"power":800,"temperature":2700}}"#,
            r#"{"shape":"cylinder","params":{"radius":0.02,"height":0.15}}"#,
        ],
        /// What it is called in there, in letters, digits, `-` and `_`. Without it `main` when that
        /// is free, and otherwise what it is.
        part: Option<String> => ["\"glow\""],
        /// What it is called for people.
        name: Option<String>,
        /// Where it is in the entity, or in its `parent`, in meters.
        p: Option<[f64; 3]> => ["[0,1.2,0]"],
        /// How it is turned there.
        q: Option<[f64; 4]> => ["[0,0,0,1]"],
        /// The same in degrees around x, y and z. This is kept as it is given.
        e: Option<[f64; 3]> => ["[0,45,0]"],
        /// In which order these turn it, the outermost axis first. Without it as before, or YXZ.
        order: Option<String> where ["XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"],
        /// How many times as large it is there.
        s: Option<[f64; 3]> => ["[1,1,1]"],
        /// The part that it goes along with.
        parent: Option<String>,
        /// The name of the material that a shape looks like. Without it the first shape looks like
        /// `main`, and every other one has its own, with the name of the part.
        material: Option<String>,
    }

    /// Takes something out of an entity. What goes along with it stays where it is. Keys that
    /// changed it stay as well, and count again when something with its name is put there.
    Command "entity.detach" => detach, Edit, Quick,
        ["엔티티에서 떼기", "Take something out of an entity"] when ["entity"],
    Detach {
        /// The entity.
        entity: EntityId,
        /// The name of the part.
        part: String => ["\"glow\""],
    }

    /// Changes where a part of an entity is and what it is called. Only what is given changes.
    /// What it is made of changes with `entity.setBody`.
    Command "entity.setPart" => set_part, Edit, Quick,
        ["붙은 것 바꾸기", "Change a part of an entity"] when ["entity"],
    SetPart {
        /// The entity.
        entity: EntityId,
        /// The name of the part. Without one `main`, or the only one that it has.
        part: Option<String> => ["\"glow\""],
        /// What it is called for people.
        name: Option<String>,
        /// Where it is in the entity, or in its `parent`, in meters.
        p: Option<[f64; 3]> => ["[0,1.2,0]"],
        /// How it is turned there.
        q: Option<[f64; 4]> => ["[0,0,0,1]"],
        /// The same in degrees around x, y and z. This is kept as it is given.
        e: Option<[f64; 3]> => ["[0,45,0]"],
        /// In which order these turn it, the outermost axis first. Without it as before, or YXZ.
        order: Option<String> where ["XYZ", "XZY", "YXZ", "YZX", "ZXY", "ZYX"],
        /// How many times as large it is there.
        s: Option<[f64; 3]> => ["[1,1,1]"],
        /// Whether it is there at all, with all that goes along with it.
        on: Option<bool>,
        /// The part that it goes along with, or `null` for none. It stays where its numbers say.
        parent: Option<OrNull<String>> => ["\"main\""],
        /// The name of the material that a shape looks like.
        material: Option<String>,
    }
}

fn attach(work: &mut Work, args: Attach) -> Done {
    let id = args.entity;
    let entity = work.entity(id)?;
    let body = new_body(&args.kind, args.body)?;
    let is_empty = entity.bodies().next().is_none();
    let name = match args.part {
        Some(name) => name,
        None => free_name(entity, &args.kind),
    };
    is_name(&name, "a part")?;
    if entity.parts.contains_key(&name) {
        let why = format!("\"{}\" has a part \"{name}\" already", entity.name);
        return Err(Refusal::bad(why).fix("give the new one another name, or none"));
    }
    if let Some(parent) = &args.parent {
        part_of(entity, Some(parent))?;
    }
    let looks = || {
        let mut shapes = entity.bodies().map(|(_, part)| part.body.origin());
        let is_first = shapes.all(|origin| origin.is_none());
        let is_shape = body.origin().is_some();
        if is_first || !is_shape {
            Part::MAIN.to_string()
        } else {
            name.clone()
        }
    };
    let material = args.material.unwrap_or_else(looks);
    let mut was = PartAt::default();
    if has_eyes(&args.kind) && !is_empty && args.parent.is_none() {
        was.q = Turn::Quat(toward(entity.forward).0);
    }
    let q = turned(was.q, args.q, args.e, args.order.as_deref())?;
    let at = place(was, args.p, q, args.s)?;
    let part = Part {
        name: args.name.unwrap_or_default(),
        kind: args.kind,
        parent: args.parent,
        at,
        material,
        body,
        ..Part::default()
    };
    let turns = is_empty && has_eyes(&part.kind);
    work.set(Place::Entity(id), &way(&name), &part)?;
    if turns {
        work.set(Place::Entity(id), &[Step::Field("forward")], &AHEAD)?;
    }
    Ok(())
}

fn detach(work: &mut Work, args: Detach) -> Done {
    let id = args.entity;
    let entity = work.entity(id)?;
    let (_, gone) = part_of(entity, Some(&args.part))?;
    let gone = gone.clone();
    let mut parts: Names<Part> = entity.parts.clone();
    parts.remove(&args.part);
    let below = parts.values_mut();
    for part in below.filter(|is| is.parent.as_ref() == Some(&args.part)) {
        part.parent.clone_from(&gone.parent);
        part.at = through(&gone.at, &part.at);
        part.on &= gone.on;
    }
    work.set(Place::Entity(id), &[Step::Field("parts")], &parts)
}

fn set_part(work: &mut Work, args: SetPart) -> Done {
    let id = args.entity;
    let entity = work.entity(id)?;
    let (name, part) = part_of(entity, args.part.as_deref())?;
    let (name, mut part) = (name.to_string(), part.clone());
    if let Some(OrNull(Some(parent))) = &args.parent {
        part_of(entity, Some(parent))?;
    }
    let q = turned(part.at.q, args.q, args.e, args.order.as_deref())?;
    part.at = place(part.at, args.p, q, args.s)?;
    part.name = args.name.unwrap_or(part.name);
    part.on = args.on.unwrap_or(part.on);
    part.parent = args.parent.map_or(part.parent, |OrNull(parent)| parent);
    part.material = args.material.unwrap_or(part.material);
    work.set(Place::Entity(id), &way(&name), &part)
}

fn way(name: &str) -> [Step; 2] {
    [Step::Field("parts"), Step::Name(name.into())]
}

/// Whether this can name `what`.
pub fn is_name(name: &str, what: &str) -> Done {
    let fits = |c: char| c.is_alphanumeric() || ['-', '_'].contains(&c);
    if !name.is_empty() && name.chars().all(fits) {
        return Ok(());
    }
    let why = format!("{what} cannot be called \"{name}\"");
    Err(Refusal::bad(why).fix("use letters, digits, - and _, and \"name\" for any other text"))
}

/// `main` or, when there is one already, what sort of thing it is, with a number.
fn free_name(entity: &Entity, kind: &str) -> String {
    let is_free = |name: &str| !entity.parts.contains_key(name);
    if is_free(Part::MAIN) {
        return Part::MAIN.into();
    }
    if is_free(kind) {
        return kind.into();
    }
    let mut n = 2;
    while !is_free(&format!("{kind}{n}")) {
        n += 1;
    }
    format!("{kind}{n}")
}

fn place(was: PartAt, p: Option<[f64; 3]>, q: Turn, s: Option<[f64; 3]>) -> Done<PartAt> {
    Ok(PartAt {
        p: p.unwrap_or(was.p),
        q,
        s: s.map(size).transpose()?.unwrap_or(was.s),
        ..was
    })
}

/// How it is turned from now on.
fn turned(was: Turn, q: Option<[f64; 4]>, e: Option<[f64; 3]>, order: Option<&str>) -> Done<Turn> {
    let order = order.map(order_named).transpose()?;
    let usual = match was {
        Turn::Angles(_, order) => order,
        Turn::Quat(_) => AxisOrder::default(),
    };
    match (q, e, order) {
        (None, None, None) => Ok(was),
        (Some(q), None, None) => Ok(was.changed_to(direction(q)?)),
        (None, Some(e), _) if e.iter().any(|angle| angle.abs() > TurnAxes::FAR) => Err(too_far()),
        (None, Some(e), order) => Ok(Turn::Angles(e, order.unwrap_or(usual))),
        _ => Err(Refusal::bad(
            "either \"q\" or \"e\" says how it is turned, and \"order\" is only for \"e\"",
        )),
    }
}

/// Where something is without what it went along with. One that is leant by that cannot be, and
/// so has the size that is the nearest.
fn through(that: &PartAt, own: &PartAt) -> PartAt {
    let turn = Quat(that.q.q());
    let far = [0, 1, 2].map(|i| that.s[i] * own.p[i]);
    PartAt {
        p: add(that.p, turn.turn(far)),
        q: own.q.changed_to(turn * Quat(own.q.q())),
        s: [0, 1, 2].map(|i| that.s[i] * own.s[i]),
        ..own.clone()
    }
}

/// The turn after which a camera looks that way.
fn toward(front: [f64; 3]) -> Quat {
    let front = unit(front).unwrap_or(AHEAD);
    let along = dot(AHEAD, front);
    if along < -1.0 + 1e-9 {
        // Straight back it goes around like somebody who turns.
        return Quat([0.0, 1.0, 0.0, 0.0]);
    }
    let [x, y, z] = cross(AHEAD, front);
    let turn = Quat([x, y, z, 1.0 + along]).unit();
    turn.unwrap_or(Quat([0.0, 0.0, 0.0, 1.0]))
}

/// Every body that can be put into an entity, as it is when nobody says more.
#[must_use]
pub fn bodies() -> Vec<(&'static str, Option<&'static str>, Body)> {
    let text = |shape: Option<&str>| match shape {
        Some(shape) => format!("{{\"shape\":\"{shape}\"}}"),
        None => "{}".into(),
    };
    let shapes = Body::SHAPES.into_iter().map(|shape| ("shape", Some(shape)));
    let lights = Body::LIGHTS.into_iter().map(|shape| ("light", Some(shape)));
    let all = shapes
        .chain(lights)
        .chain([("camera", None), ("point", None)]);
    let made = all.filter_map(|(kind, shape)| {
        let json = Json::read(&text(shape), 1).ok()?;
        Some((kind, shape, new_body(kind, Some(json)).ok()?))
    });
    made.collect()
}
