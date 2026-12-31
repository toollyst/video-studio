//! Questions about values that can change with time.

use kino_commands::others::{Explain, Gimbal, OverTime};
use kino_commands::{Refusal, order_named, too_far};
use kino_document::{
    ANGLES, Body, Clock, Entity, Field, Is, Json, Layer, Own, PLACES, Part, Project, Property,
    Turn, TurnAxes,
};
use kino_evaluate::{
    LAYERS, Picture, Said, TIME, Turning, angles_of, apart_at_most, fit, layer_of, maps_not_drawn,
    said, stays,
};
use kino_math::Quat;

use crate::ask::Around;
use crate::clock::{clock_of, seen};
use crate::outline::{object, or_nothing, text};

/// The answer to `value.explain`: what a value is and who says so, the one that counts first.
///
/// ```json
/// {"value":[0.5,0.5,0.5], "from":"time",
///  "layers":[{"layer":"time","value":[0.5,0.5,0.5]}, {"layer":"placement","value":[1,1,1]}],
///  "keys":[{"t":0,"own":0,"v":[0,0,0],"shape":"auto","in":null,"out":null}], "say":null}
/// ```
pub fn explain(project: &Project, args: Explain) -> Result<Json, Refusal> {
    let Explain { of: id, field, t } = args;
    let clock = clock_of(project, id)?;
    let said = said(project, id, &field, clock.own(t), None, true).ok_or_else(|| {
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
        ("keys", keys(&said, clock)),
        ("say", or_nothing(said.say.as_ref())),
    ]))
}

fn is_angle(field: &str) -> bool {
    ANGLES.contains(&field)
}

/// The answer to `motion.gimbal`: how much two of its three axes lie on each other, from 0 to
/// 100, now and at most, and when that is first. Something that does not turn over time is
/// always like that. With another `order` it is what `motion.setRotationOrder` would make, and
/// `differs` is by how many degrees that is off at most.
///
/// ```json
/// {"order":"YXZ", "now":34.5, "worst":88, "worstAt":846720000, "differs":0}
/// ```
pub fn gimbal(project: &Project, args: Gimbal) -> Result<Json, Refusal> {
    let Gimbal {
        placement: id,
        order,
        t,
        into,
    } = args;
    let clock = clock_of(project, id)?;
    let (scene, placement) = &project.placements[&id];
    let motion = project.motions.get(&(*scene, id));
    let layer = motion.and_then(|motion| layer_of(motion, into));
    // What adds stays in its own order.
    let layer = layer.filter(|layer| layer.mode != "add");
    let still = placement.at.q.fixed().copied();
    let angles = angles_of(project, id, None).zip(still);
    let ((e, is), still) =
        angles.ok_or_else(|| Refusal::bad("its direction is not a fixed value"))?;
    let none = TurnAxes {
        order: is,
        ..TurnAxes::default()
    };
    let axes = layer.and_then(Layer::turning).unwrap_or(&none);
    let still = match still {
        Turn::Quat(_) if axes.order == is => Turn::Angles(e, is),
        still => still,
    };
    let was = Turning {
        axes,
        still: &still,
    };
    let order = order.as_deref().map(order_named).transpose()?;
    let order = order.unwrap_or(axes.order);
    let new = Turn::Angles(order.near(Quat(still.q()), e), order);
    let made = (order != axes.order).then(|| fit(was, order, &new, &|q| q).ok_or_else(too_far));
    let made = made.transpose()?;
    let now = made
        .as_ref()
        .map_or(was, |axes| Turning { axes, still: &new });
    let (much, worst, at) = kino_evaluate::gimbal(now, clock.own(t));
    Ok(object([
        ("order", order.write()),
        ("now", much.write()),
        ("worst", worst.write()),
        (
            "worstAt",
            at.map_or(Is::Nothing.into(), |at| seen(clock, at).write()),
        ),
        ("differs", apart_at_most(was, now).write()),
    ]))
}

/// The answer to `value.overTime`: the same for every value of a placement that can change.
/// `keys` are those of the layer that was asked for, and `off` is what it is when they go away,
/// which only one with keys has. `keyed` is whether any layer that is on
/// has some, and `say` why this is not what is seen, or not all of it.
///
/// ```json
/// {"all":[{"field":"body.lens", "kind":"number", "unit":"mm", "value":35, "from":"entity",
///          "keys":null, "off":null, "keyed":false, "say":null, "its":null, "coveredBy":null}]}
/// ```
pub fn over_time(project: &Project, around: &Around, args: OverTime) -> Result<Json, Refusal> {
    let OverTime { of: id, t, into } = args;
    let clock = clock_of(project, id)?;
    let own = clock.own(t);
    let placement = &project.placements[&id].1;
    let entity = project.entities.get(&placement.entity);
    let fields = entity.map_or(Vec::new(), |entity| Own::of(placement, entity).keyable());
    let fields = fields.into_iter().map(|(field, _)| field);
    let beyond = entity.map_or(Vec::new(), maps_not_drawn);
    // A picture that is there says it for every point of the surface.
    let is_pictured = |field: &str| {
        let (slot, name) = field.strip_prefix("materials.")?.split_once(".base.")?;
        let map = entity?.materials.get(slot)?.maps.get(name)?;
        let file = Picture::of(name, map)?;
        let is_drawn = !beyond
            .iter()
            .any(|(of, one, _)| (*of, *one) == (slot, name));
        let is_bad = matches!((around.picture)(&file).end, Some(Err(_)));
        (is_drawn && !is_bad).then_some("the picture is in its place")
    };
    let fields = fields
        .chain(PLACES.map(String::from))
        .chain(ANGLES.map(String::from));
    let all = fields.filter_map(|field| {
        let said = said(project, id, &field, own, into, true)?;
        let (from, value) = said.value();
        let off = said.channel.as_ref().map(|_| {
            let without = said.without_keys().value();
            // One of the three angles, which are no field of their own, can be hidden.
            let stays = |now: &Json| match is_angle(&field) {
                true => said.alone && said.say.is_none(),
                false => said.alone && stays(&field, said.keyed, now),
            };
            match said.all[TIME].as_ref().filter(|_| without.0 != "time") {
                // What lies on others leaves it to them, whatever it said last.
                Some(now) if stays(now) => now.clone(),
                _ => without.1,
            }
        });
        Some(object([
            ("kind", text(said.keyed.name())),
            (
                "unit",
                text(entity.map_or("", |entity| unit(entity, &field))),
            ),
            ("value", value),
            ("from", text(from)),
            ("keys", keys(&said, clock)),
            ("off", off.unwrap_or_else(|| Is::Nothing.into())),
            ("keyed", Is::Bool(said.has_keys).into()),
            (
                "say",
                or_nothing(is_pictured(&field).or(said.say.as_deref())),
            ),
            ("its", said.its.unwrap_or_else(|| Is::Nothing.into())),
            ("coveredBy", or_nothing(said.covered_by)),
            ("field", text(field)),
        ]))
    });
    Ok(object([("all", Is::List(all.collect()).into())]))
}

/// What stands behind its numbers.
pub fn unit<'a>(entity: &'a Entity, field: &str) -> &'a str {
    let (part, its) = match field
        .strip_prefix("parts.")
        .and_then(|is| is.split_once('.'))
    {
        Some((part, its)) => (part, its),
        None => (Part::MAIN, field),
    };
    let body = || Some(&entity.bodies().find(|(name, _)| *name == part)?.1.body);
    match its {
        "body.lens" | "body.sensor" => "mm",
        _ if is_angle(field) => "°",
        // The power of a sun is what arrives.
        "body.params.power" => body()
            .and_then(Body::unit)
            .map_or("lux", |unit| match unit {
                "lumen" => "lumens",
                unit => unit,
            }),
        "body.params.temperature" => "K",
        "body.params.cone" => "°",
        "body.params.size" if matches!(body(), Some(Body::Sun(_))) => "°",
        "body.params.color" | "body.params.soft" | "body.params.shadows" => "",
        _ if its.starts_with("body.params.") || field.starts_with("place.") => "m",
        _ => {
            let name = field.rsplit('.').next().unwrap_or(field);
            Property::named(name).map_or("", |known| known.unit)
        }
    }
}

/// `null` when it has none.
fn keys(said: &Said, clock: &Clock) -> Json {
    let Some(channel) = &said.channel else {
        return Is::Nothing.into();
    };
    let all = channel.keys.iter().map(|key| {
        object([
            ("t", seen(clock, key.t).write()),
            ("own", key.t.write()),
            ("v", key.v.clone()),
            ("shape", text(&key.shape)),
            ("in", key.r#in.write()),
            ("out", key.out.write()),
        ])
    });
    Is::List(all.collect()).into()
}
