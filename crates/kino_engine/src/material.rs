//! Questions about the surfaces of entities.

use kino_commands::Refusal;
use kino_commands::others::{MaterialNotDrawn, MaterialValues};
use kino_document::{Entity, EntityId, Field, Is, Json, OPENPBR, Project, Property, Sort, Value};
use kino_evaluate::not_drawn;
use kino_math::color::on_screen;

use crate::outline::{object, text};

fn there(project: &Project, id: EntityId) -> Result<&Entity, Refusal> {
    let entity = project.entities.get(&id);
    entity.ok_or_else(|| Refusal::unknown(format!("there is no entity {id}")))
}

/// The answer to `material.values`: one row for each name, as OpenPBR has them.
///
/// ```json
/// {"all":[{"name":"specular_roughness", "kind":"number", "unit":"", "default":0.3, "min":0,
///          "max":1, "value":0.4, "set":true, "drawn":true}]}
/// ```
pub fn answer_values(project: &Project, args: MaterialValues) -> Result<Json, Refusal> {
    let slot = args.slot.as_deref().unwrap_or("main");
    let material = there(project, args.entity)?.materials.get(slot);
    let all = OPENPBR.iter().map(|known| {
        let is = material.and_then(|material| material.base.get(known.name));
        row(known, is)
    });
    Ok(object([("all", Is::List(all.collect()).into())]))
}

fn row(known: &Property, is: Option<&Value<Json>>) -> Json {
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
    ]);
    all.extend(why.map(|why| ("why", text(why))));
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
pub fn answer_not_drawn(project: &Project, args: MaterialNotDrawn) -> Result<Json, Refusal> {
    let entities = match args.entity {
        Some(id) => vec![there(project, id)?],
        None => project.entities.values().collect(),
    };
    let all = entities.into_iter().flat_map(|entity| {
        not_drawn(entity).into_iter().map(|(slot, name, why)| {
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
