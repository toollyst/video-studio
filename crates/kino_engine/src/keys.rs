//! Questions about values that can change with time.

use kino_commands::Refusal;
use kino_commands::others::{Explain, OverTime};
use kino_document::{Field, Is, Json, Own, Project, Property};
use kino_evaluate::{LAYERS, Said, TIME, said, stays};

use crate::ask::there;
use crate::outline::{object, text};

/// The answer to `value.explain`: what a value is and who says so, the one that counts first.
///
/// ```json
/// {"value":[0.5,0.5,0.5], "from":"time",
///  "layers":[{"layer":"time","value":[0.5,0.5,0.5]}, {"layer":"placement","value":[1,1,1]}],
///  "keys":[{"t":0,"v":[0,0,0],"shape":"auto","in":null,"out":null}]}
/// ```
pub fn explain(project: &Project, args: Explain) -> Result<Json, Refusal> {
    let Explain { of: id, field, t } = args;
    there(project, id)?;
    let said = said(project, id, &field, t, None, true).ok_or_else(|| {
        let why = format!("\"{field}\" of {id} cannot change with time");
        Refusal::bad(format!("{why}. value.overTime lists all that can"))
    })?;
    let layers = LAYERS.iter().zip(&said.all).filter_map(|(name, says)| {
        let value = says.clone()?;
        Some(object([("layer", text(name)), ("value", value)]))
    });
    let layers = Is::List(layers.collect()).into();
    let (from, value) = said.value();
    Ok(object([
        ("value", value),
        ("from", text(from)),
        ("layers", layers),
        ("keys", keys(&said)),
    ]))
}

/// The answer to `value.overTime`: the same for every value of a placement that can change.
/// `keys` are those of the layer that was asked for, and `off` is what it is when they go away,
/// which only one with keys has. `keyed` is whether any layer that is on
/// has some.
///
/// ```json
/// {"all":[{"field":"body.lens", "kind":"number", "unit":"mm", "value":35, "from":"entity",
///          "keys":null, "off":null, "keyed":false}]}
/// ```
pub fn over_time(project: &Project, args: OverTime) -> Result<Json, Refusal> {
    let OverTime { of: id, t, into } = args;
    there(project, id)?;
    let placement = &project.placements[&id].1;
    let entity = project.entities.get(&placement.entity);
    let fields = entity.map_or(Vec::new(), |entity| Own::of(placement, entity).keyable());
    let all = fields.into_iter().filter_map(|(field, _)| {
        let said = said(project, id, &field, t, into, true)?;
        let (from, value) = said.value();
        let off = said.channel.as_ref().map(|_| {
            let without = said.without_keys().value();
            match said.all[TIME].as_ref().filter(|_| without.0 != "time") {
                // What lies on others leaves it to them, whatever it said last.
                Some(now) if said.alone && stays(&field, said.keyed, now) => now.clone(),
                _ => without.1,
            }
        });
        Some(object([
            ("kind", text(said.keyed.name())),
            ("unit", text(unit(&field))),
            ("value", value),
            ("from", text(from)),
            ("keys", keys(&said)),
            ("off", off.unwrap_or_else(|| Is::Nothing.into())),
            ("keyed", Is::Bool(said.has_keys).into()),
            ("field", text(field)),
        ]))
    });
    Ok(object([("all", Is::List(all.collect()).into())]))
}

/// What stands behind its numbers.
fn unit(field: &str) -> &'static str {
    match field {
        "body.lens" | "body.sensor" => "mm",
        "body.params.power" => "lux",
        _ if field.starts_with("body.params.") => "m",
        _ => {
            let name = field.rsplit('.').next().unwrap_or(field);
            Property::named(name).map_or("", |known| known.unit)
        }
    }
}

/// `null` when it has none.
fn keys(said: &Said) -> Json {
    let Some(channel) = &said.channel else {
        return Is::Nothing.into();
    };
    let all = channel.keys.iter().map(|key| {
        object([
            ("t", key.t.write()),
            ("v", key.v.clone()),
            ("shape", text(&key.shape)),
            ("in", key.r#in.write()),
            ("out", key.out.write()),
        ])
    });
    Is::List(all.collect()).into()
}
