//! Questions about the surfaces of entities.

use kino_commands::Refusal;
use kino_commands::others::{MaterialNotDrawn, MaterialValues};
use kino_document::{
    Entity, EntityId, Field, Is, Json, Map, OPENPBR, Project, Property, Sort, Value,
};
use kino_evaluate::{Picture, maps_not_drawn, not_drawn};
use kino_math::color::{Space, on_screen};

use crate::ask::Around;
use crate::engine::pictures::said_smaller;
use crate::outline::{object, text};

fn there(project: &Project, id: EntityId) -> Result<&Entity, Refusal> {
    let entity = project.entities.get(&id);
    entity.ok_or_else(|| Refusal::unknown(format!("there is no entity {id}")))
}

/// The answer to `material.values`: one row for each name, as OpenPBR has them.
///
/// ```json
/// {"all":[{"name":"specular_roughness", "kind":"number", "unit":"", "default":0.3, "min":0,
///          "max":1, "value":0.4, "set":true, "drawn":true, "picture":true,
///          "map":{"is":{"asset":"9f86…"}, "uses":"data", "guessed":false, "width":256,
///                 "height":256, "state":"ready"}}]}
/// ```
pub fn answer_values(
    project: &Project,
    around: &Around,
    args: MaterialValues,
) -> Result<Json, Refusal> {
    let slot = args.slot.as_deref().unwrap_or("main");
    let entity = there(project, args.entity)?;
    let material = entity.materials.get(slot);
    let beyond = maps_not_drawn(entity);
    let all = OPENPBR.iter().map(|known| {
        let is = material.and_then(|material| material.base.get(known.name));
        let map = material.and_then(|material| material.maps.get(known.name));
        let why = beyond
            .iter()
            .find(|(in_slot, name, _)| (*in_slot, *name) == (slot, known.name));
        let map = map.map(|map| picture(around, known.name, map, why.map(|(.., why)| *why)));
        row(known, is, map)
    });
    Ok(object([("all", Is::List(all.collect()).into())]))
}

fn picture(around: &Around, name: &str, map: &Map, why: Option<&'static str>) -> Json {
    let state = Picture::of(name, map).map(|file| (around.picture)(&file));
    let found = state.as_ref().and_then(|state| state.found);
    let [width, height] = found.map_or([0; 2], |found| found.shape.size);
    let uses = found.map_or("", |found| {
        let mut all = Space::ALL
            .iter()
            .filter(|(_, is)| Some(*is) == found.shape.space);
        all.next().map_or("data", |(name, _)| name)
    });
    // What was chosen for normals is not kept with them.
    let uses = match map.space.as_str() {
        chosen if found.is_some() && !chosen.is_empty() => chosen,
        _ => uses,
    };
    let end = state.as_ref().and_then(|state| state.end.as_ref());
    let is = match end {
        None => "waiting",
        Some(Ok(())) => "ready",
        Some(Err(_)) => "wrong",
    };
    let mut all = vec![
        ("is", map.write()),
        ("uses", text(uses)),
        ("guessed", found.is_some_and(|found| found.guessed).write()),
        ("width", i64::from(width).write()),
        ("height", i64::from(height).write()),
        ("state", text(is)),
    ];
    let bad = end.and_then(|end| end.as_ref().err().map(String::as_str));
    let smaller = state.as_ref().and_then(said_smaller);
    all.extend(
        bad.or(why)
            .or(smaller.as_deref())
            .map(|why| ("why", text(why))),
    );
    grouped(all)
}

fn row(known: &Property, is: Option<&Value<Json>>, map: Option<Json>) -> Json {
    let usual = usual(known);
    let value = is.map_or_else(|| usual.clone(), Field::write);
    let why = is.and_then(|is| match is.fixed() {
        None => Some("changes"),
        Some(json) if known.read(json).is_none() => Some("badValue"),
        Some(_) => None,
    });
    let kind = match known.sort {
        Sort::Number => "number",
        Sort::Color => "color",
        Sort::Factor => "factor",
        Sort::Switch => "switch",
        Sort::Direction => "direction",
    };
    let mut all = vec![
        ("name", text(known.name)),
        ("kind", text(kind)),
        ("unit", text(known.unit)),
        ("default", usual),
    ];
    if known.sort != Sort::Direction {
        all.push(("min", known.least.write()));
        all.extend(known.most.map(|most| ("max", most.write())));
    }
    all.extend([
        ("value", value),
        ("set", is.is_some().write()),
        ("drawn", known.drawn.write()),
        ("picture", known.takes_picture().write()),
    ]);
    all.extend(why.map(|why| ("why", text(why))));
    all.extend(map.map(|map| ("map", map)));
    grouped(all)
}

fn grouped(all: Vec<(&str, Json)>) -> Json {
    let all = all.into_iter().map(|(name, json)| (name.into(), json));
    Is::Object(all.collect()).into()
}

/// What it is when nobody says anything. The usual colors are all grey, so the numbers of the
/// screen are easy to say.
fn usual(known: &Property) -> Json {
    match (known.sort, known.usual) {
        (Sort::Direction, _) | (_, []) => Is::Nothing.into(),
        (Sort::Number | Sort::Switch, [x, ..]) => x.write(),
        (Sort::Factor, all) => all.to_vec().write(),
        (Sort::Color, all) => {
            let shown = |x: &f64| (on_screen(*x) * 1e6).round() / 1e6;
            let v: Vec<f64> = all.iter().map(shown).collect();
            object([("space", text("srgb")), ("v", v.write())])
        }
    }
}

/// The answer to `material.notDrawn`, by entity and name.
///
/// ```json
/// {"all":[{"entity":"en_…", "slot":"main", "name":"subsurface_weight", "why":"notYet"}]}
/// ```
pub fn answer_not_drawn(
    project: &Project,
    around: &Around,
    args: MaterialNotDrawn,
) -> Result<Json, Refusal> {
    let entities = match args.entity {
        Some(id) => vec![there(project, id)?],
        None => project.entities.values().collect(),
    };
    let all = entities.into_iter().flat_map(|entity| {
        let values = not_drawn(entity).into_iter();
        let mut all: Vec<_> = values
            .map(|(slot, name, why)| (slot, name.into(), why))
            .collect();
        let maps = maps_not_drawn(entity)
            .into_iter()
            .chain(bad_pictures(around, entity));
        all.extend(maps.map(|(slot, name, why)| (slot, format!("maps.{name}"), why)));
        all.into_iter().map(|(slot, name, why)| {
            object([
                ("entity", text(entity.id)),
                ("slot", text(slot)),
                ("name", text(name)),
                ("why", text(why)),
            ])
        })
    });
    Ok(object([("all", Is::List(all.collect()).into())]))
}

fn bad_pictures<'a>(around: &Around, entity: &'a Entity) -> Vec<(&'a str, &'a str, &'static str)> {
    let mut all = Vec::new();
    for (slot, material) in entity.materials.iter() {
        for (name, map) in &material.maps {
            let wrong = |file| matches!((around.picture)(&file).end, Some(Err(_)));
            if map.not_drawn(name).is_none() && Picture::of(name, map).is_some_and(wrong) {
                all.push((slot.as_str(), name.as_str(), "badPicture"));
            }
        }
    }
    all
}
