use std::collections::BTreeMap;

use kino_document::{
    At, Body, Color, Entity, EntityId, Field, Film, FilmId, FoundSun, Is, Json, Length, Location,
    LocationId, Motion, Order, Part, Place, Placement, PlacementId, PlainDay, Project, Remark,
    Scene, SceneId, Shot, ShotId, Sky, Tone, Turn, Value, kind_at, version_of,
};

use kino_evaluate::{
    angles_of, daylight_of, ev_said, finish_of, goes_somewhere, only_follows, rig_shown, speed_of,
    written,
};

use kino_math::AxisOrder;

use crate::problems::count;

/// What the lists on the page show. The records stand in their order, and equal ones by id:
///
/// ```json
/// {"name":"", "shotNumbers":"tens",
///  "entities":[{"id":"", "order":"", "name":"", "kind":"", "category":"",
///               "color":{"space":"srgb","v":[0.8,0.2,0.1]},
///               "parts":[{"part":"main", "name":"", "kind":"shape", "on":true, "parent":null,
///                         "p":[0,0,0], "q":[0,0,0,1], "s":[1,1,1], "material":"main",
///                         "body":{"shape":"box", "size":[1,1,1]},
///                         "color":{"space":"srgb","v":[0.8,0.2,0.1]}}]}],
///  "locations":[{"id":"", "order":"", "name":"", "latlong":[37.5,127], "north":0, "zone":9}],
///  "scenes":[{"id":"", "order":"", "name":"", "number":"", "location":"", "sky":"color",
///             "skyColor":{"space":"p3","v":[0,0,0.2]}, "skyPhoto":null, "exposure":15,
///             "daylight":1,"sunShadows":true}],
///  "films":[{"id":"", "order":"", "name":"", "size":[1920,1080], "fps":[24,1],
///            "startTimecode":"00:00:00:00", "output":{"transform":"aces2","version":1},
///            "grade":{"bright":0, "contrast":1, "temperature":6500, "tint":0,
///                     "compress":false}}],
///  "shots":[{"id":"", "order":"", "film":"", "number":"", "kind":"", "scene":"", "camera":"",
///            "length":0, "rate":[1,1], "name":"", "note":"", "off":false}],
///  "placements":[{"id":"", "order":"", "scene":"", "entity":"", "label":"", "p":[0,0,0],
///                 "q":[0,0,0,1], "turn":{"e":[0,0,0],"order":"YXZ"}, "turns":false, "s":[1,1,1], "k":[0,0,0], "parent":null, "moves":false,
///                 "pinned":false, "shown":true}],
///  "notices":[{"file":"", "line":1, "say":""}], "problems":0,
///  "raised":[{"from":"project/1", "to":"project/5", "files":1}], "raisedHere":false,
///  "readOnly":null}
/// ```
///
/// `scene`, `camera` and `label` are `null` when there is none. So are the position `p`, the
/// direction `q` and the size `s` when they change with time or are calculated. `turn` is the same
/// direction as angles in degrees, as somebody gave them, and `turns` says whether one of them
/// has keys. `moves` says whether there is a point with a moment on its path. `sky` is `day`, `hour`, `color`, or `null` when the scene does not say or
/// only a newer version knows it.
///
/// `kind` is that of the first of its `parts`, or `empty`, and `color` that of its first shape.
/// The parts are those that are something by themselves, `main` first. `body` has all its measures, also the usual ones that stand in no file. The others are
/// `{"shape":"ball","radius":0.5}`, `{"shape":"plane","size":[1,1]}`,
/// `{"shape":"sun","power":100000}` and for a camera `{"lens":35, "aperture":2.8, "shutter":180,
/// "iso":800, "filter":0, "brighter":0, "sensor":[36,20.25], "keep":true}`. What changes with time is `null`, and so is all of a body that is not known. The colors are as
/// somebody wrote them, or `null` when there is none that can be read. `compress` is what is
/// really done, also when the film does not say.
pub fn outline(project: &Project, remarks: &[Remark]) -> Json {
    let entities = project.entities.iter();
    let entities = entities.map(|(id, it)| (&it.order, entity(project, *id, it)));
    let locations = project.locations.iter();
    let locations = locations.map(|(id, it)| (&it.order, location(*id, it)));
    let scenes = project.scenes.iter();
    let scenes = scenes.map(|(id, it)| (&it.order, scene(*id, it)));
    let films = project.films.iter();
    let films = films.map(|(id, it)| (&it.order, film(*id, it)));
    let shots = project.shots.iter();
    let shots = shots.map(|(id, (film, it))| (&it.order, shot(*id, *film, it)));
    let placements = project.placements.iter();
    let placements =
        placements.map(|(id, (scene, it))| (&it.order, placement(project, *id, *scene, it)));
    let notices = remarks.iter().map(|remark| {
        object([
            ("file", text(&remark.file)),
            ("line", number(remark.line)),
            ("say", text(&remark.say)),
        ])
    });
    object([
        ("name", called(&project.settings.name)),
        ("shotNumbers", text(&project.settings.shot_numbers)),
        ("entities", in_order(entities.collect())),
        ("locations", in_order(locations.collect())),
        ("scenes", in_order(scenes.collect())),
        ("films", in_order(films.collect())),
        ("shots", in_order(shots.collect())),
        ("placements", in_order(placements.collect())),
        ("notices", Is::List(notices.collect()).into()),
        ("problems", (count(project) as i64).write()),
        ("raised", raised(project)),
        ("raisedHere", project.formats.here.write()),
        ("readOnly", or_nothing(project.read_only())),
    ])
}

/// The older formats of files that are not written again yet, and how many have each.
pub fn raised(project: &Project) -> Json {
    let mut all: BTreeMap<(&str, u32), usize> = BTreeMap::new();
    for (path, from) in &project.formats.raised {
        *all.entry((kind_at(path), *from)).or_default() += 1;
    }
    let all = all.into_iter().map(|((kind, from), files)| {
        object([
            ("from", text(format!("{kind}/{from}"))),
            ("to", text(format!("{kind}/{}", version_of(kind)))),
            ("files", number(files)),
        ])
    });
    Is::List(all.collect()).into()
}

/// In which list of the outline a record is, its id there, and its row as it is now. A motion
/// is part of the row of what it moves. `None` when no list has such records.
pub fn row(project: &Project, at: Place) -> Option<(&'static str, String, Option<Json>)> {
    Some(match at {
        Place::Row(..)
        | Place::Code(..)
        | Place::Within(..)
        | Place::WithinMotion(..)
        | Place::Data(_) => return None,
        Place::Project => {
            let settings = object([
                ("name", called(&project.settings.name)),
                ("shotNumbers", text(&project.settings.shot_numbers)),
            ]);
            ("project", String::new(), Some(settings))
        }
        Place::Entity(id) => {
            let row = project.entities.get(&id).map(|it| entity(project, id, it));
            ("entities", id.to_string(), row)
        }
        Place::Location(id) => {
            let row = project.locations.get(&id).map(|it| location(id, it));
            ("locations", id.to_string(), row)
        }
        Place::Scene(id) => {
            let row = project.scenes.get(&id).map(|it| scene(id, it));
            ("scenes", id.to_string(), row)
        }
        Place::Film(id) => {
            let row = project.films.get(&id).map(|it| film(id, it));
            ("films", id.to_string(), row)
        }
        Place::Shot(_, id) => {
            let row = project.shots.get(&id);
            let row = row.map(|(film, it)| shot(id, *film, it));
            ("shots", id.to_string(), row)
        }
        Place::Placement(_, id) | Place::Motion(_, id) => {
            let row = project.placements.get(&id);
            let row = row.map(|(scene, it)| placement(project, id, *scene, it));
            ("placements", id.to_string(), row)
        }
    })
}

fn entity(project: &Project, id: EntityId, entity: &Entity) -> Json {
    let is_shape = |(_, part): &(&str, &Part)| part.body.origin().is_some();
    let first = entity.bodies().find(is_shape);
    let parts = entity.bodies().map(|(name, is)| part(entity, name, is));
    object([
        ("id", text(id)),
        ("order", text(entity.order.as_str())),
        ("name", called(&entity.name)),
        ("kind", text(entity.kind())),
        ("category", text(&entity.category)),
        ("cruise", entity.cruise.write()),
        ("speed", project.usual.speed(Some(entity)).write()),
        ("color", color(entity, first.map(|(_, part)| part))),
        ("camera", or_nothing(entity.camera().map(|(name, _)| name))),
        ("parts", Is::List(parts.collect()).into()),
    ])
}

/// The color that is written for a part, when it is a shape.
fn color(entity: &Entity, part: Option<&Part>) -> Json {
    let part = part.filter(|part| part.body.origin().is_some());
    let is = part.and_then(|part| written(entity, &part.material, "base_color"));
    as_written(is.and_then(Value::fixed))
}

fn part(entity: &Entity, name: &str, part: &Part) -> Json {
    let order = match part.at.q {
        Turn::Angles(_, order) => order,
        Turn::Quat(_) => AxisOrder::default(),
    };
    let e = part.at.q.angles(order);
    let turn = object([("e", e.write()), ("order", order.write())]);
    object([
        ("part", text(name)),
        ("name", text(&part.name)),
        ("kind", text(&part.kind)),
        ("on", part.on.write()),
        ("parent", or_nothing(part.parent.as_ref())),
        ("p", part.at.p.write()),
        ("q", part.at.q.q().write()),
        ("turn", turn),
        ("s", part.at.s.write()),
        ("material", text(&part.material)),
        ("body", body(&part.body)),
        ("color", color(entity, Some(part))),
    ])
}

fn body(body: &Body) -> Json {
    if matches!(body, Body::Drawing(_) | Body::Other(_)) {
        return Is::Nothing.into();
    }
    let mut all: Vec<(String, Json)> = Vec::new();
    let name = |path: &str| path.rsplit('.').next().unwrap_or_default().to_string();
    let shape = body.write().get("shape").cloned();
    all.extend(shape.map(|shape| ("shape".into(), shape)));
    for (path, is) in body.lengths().into_iter().flatten() {
        let numbers = |all: &[f64]| match (is, all) {
            (Length::One(_), [one]) => one.write(),
            _ => all.to_vec().write(),
        };
        let is = is.fixed().map_or(Is::Nothing.into(), numbers);
        all.push((name(path), is));
    }
    let counts = body.counts().into_iter().flatten();
    all.extend(counts.map(|(path, is, _)| (name(path), is.write())));
    let origin = body.origin().map(|origin| ("origin".into(), text(origin)));
    all.extend(origin);
    match body {
        Body::Camera(body) => all.extend([
            ("sensor".into(), body.sensor.write()),
            ("keep".into(), body.exposure.keep.write()),
        ]),
        Body::Group(body) => all.push(("scene".into(), text(body.scene))),
        Body::Point(body) => all.extend([
            ("form".into(), text(&body.form)),
            ("color".into(), as_written(body.color.as_ref())),
        ]),
        _ => {}
    }
    let shadows = match body {
        Body::Sun(body) => Some(body.params.shadows),
        Body::Bulb(body) => Some(body.params.shadows),
        Body::Spot(body) => Some(body.params.shadows),
        _ => None,
    };
    if let Some(shadows) = shadows {
        all.push(("shadows".into(), Is::Bool(shadows).into()));
    }
    if let Some(tone) = body.tone() {
        let tone = tone.fixed().map(|Tone(json)| json);
        all.push(("color".into(), as_written(tone)));
    }
    if let Some(unit) = body.unit() {
        all.push(("unit".into(), text(unit)));
        if !all.iter().any(|(name, _)| name == "reach") {
            all.push(("reach".into(), Is::Nothing.into()));
        }
    }
    Is::Object(all).into()
}

pub fn as_written(color: Option<&Json>) -> Json {
    let color = color.filter(|color| Color::of(color).is_some());
    color.map_or(Is::Nothing.into(), Field::write)
}

fn location(id: LocationId, location: &Location) -> Json {
    object([
        ("id", text(id)),
        ("order", text(location.order.as_str())),
        ("name", called(&location.name)),
        ("latlong", location.latlong.write()),
        ("north", location.north.write()),
        ("zone", location.zone.write()),
    ])
}

fn scene(id: SceneId, scene: &Scene) -> Json {
    let Sky {
        kind, color, photo, ..
    } = &scene.sky;
    let photo = photo.as_ref().map(|is| {
        object([
            ("asset", text(&is.asset)),
            ("name", text(&is.name)),
            ("turn", is.turn.write()),
            ("lux", is.lux.write()),
            ("shown", is.shown.write()),
            ("sun", is.sun.write()),
            ("finds", finds(&is.finds)),
        ])
    });
    let sky = kind
        .as_ref()
        .filter(|kind| ["day", "hour", "photo", "color"].contains(&kind.as_str()));
    object([
        ("id", text(id)),
        ("order", text(scene.order.as_str())),
        ("name", called(&scene.name)),
        ("number", text(&scene.number)),
        ("location", text(scene.location)),
        ("sky", or_nothing(sky)),
        ("skyColor", as_written(color.as_ref())),
        ("skyPhoto", photo.write()),
        ("skyPlain", plain(&scene.sky.plain)),
        ("exposure", ev_said(scene).write()),
        ("exposureAuto", scene.exposure_auto.write()),
        ("daylight", daylight_of(scene).write()),
        ("sunShadows", scene.sun_shadows.write()),
    ])
}

fn finds(is: &FoundSun) -> Json {
    object([
        ("glare", is.glare.write()),
        ("beside", is.beside.write()),
        ("brighter", is.brighter.write()),
        ("part", is.part.write()),
        ("size", is.size.write()),
    ])
}

fn plain(is: &PlainDay) -> Json {
    object([
        ("lux", is.lux.write()),
        ("toward", is.toward.write()),
        ("size", is.size.write()),
        ("color", is.color.write()),
        ("around", is.around.write()),
        ("aroundColor", is.around_color.write()),
        ("behind", is.behind.write()),
    ])
}

fn film(id: FilmId, film: &Film) -> Json {
    let grade = &film.grade;
    let compress = finish_of(Some(film)).compress;
    object([
        ("id", text(id)),
        ("order", text(film.order.as_str())),
        ("name", called(&film.name)),
        ("size", film.size.write()),
        ("fps", film.fps.write()),
        ("startTimecode", text(&film.start_timecode)),
        ("output", film.output.write()),
        (
            "grade",
            object([
                ("bright", grade.bright.write()),
                ("contrast", grade.contrast.write()),
                ("temperature", grade.temperature.write()),
                ("tint", grade.tint.write()),
                ("middle", grade.middle.write()),
                ("compress", compress.write()),
            ]),
        ),
    ])
}

fn shot(id: ShotId, film: FilmId, shot: &Shot) -> Json {
    object([
        ("id", text(id)),
        ("order", text(shot.order.as_str())),
        ("film", text(film)),
        ("number", text(&shot.number)),
        ("kind", text(&shot.kind)),
        ("scene", or_nothing(shot.scene)),
        ("camera", or_nothing(shot.camera)),
        ("length", number(shot.length.flicks())),
        ("rate", speed_of(shot).write()),
        ("name", text(&shot.name)),
        ("note", text(&shot.note)),
        ("off", Is::Bool(shot.off).into()),
    ])
}

fn placement(project: &Project, id: PlacementId, scene: SceneId, placement: &Placement) -> Json {
    let At { p, q, s, k, .. } = &placement.at;
    let parent = placement.parent.as_ref().map(|it| {
        object([
            ("placement", text(it.placement)),
            ("inheritScale", it.inherit_scale.write()),
        ])
    });
    let motion = project.motions.get(&(scene, id));
    let moves = motion.is_some_and(goes_somewhere);
    let follows = motion.is_some_and(only_follows);
    let rig = motion.is_some_and(|motion| rig_shown(motion, None).is_some());
    let turn = angles_of(project, id, None);
    let turn = turn.map(|(e, order)| object([("e", e.write()), ("order", order.write())]));
    let layers = motion.map_or(&[][..], Motion::layers);
    let turns = layers.iter().any(|layer| layer.turning().is_some());
    object([
        ("id", text(id)),
        ("order", text(placement.order.as_str())),
        ("scene", text(scene)),
        ("entity", text(placement.entity)),
        ("label", or_nothing(placement.label.as_ref())),
        ("p", fixed(p)),
        ("q", q.fixed().map_or(Is::Nothing.into(), |q| q.q().write())),
        ("turn", turn.unwrap_or_else(|| Is::Nothing.into())),
        ("turns", Is::Bool(turns).into()),
        ("s", fixed(s)),
        ("k", k.write()),
        ("parent", parent.unwrap_or_else(|| Is::Nothing.into())),
        ("moves", Is::Bool(moves).into()),
        ("follows", Is::Bool(follows).into()),
        ("rig", Is::Bool(rig).into()),
        ("pinned", Is::Bool(placement.pinned).into()),
        ("shown", Is::Bool(placement.show.picture).into()),
        ("only", only_here(placement)),
    ])
}

/// What of all that is in it is different only here.
fn only_here(placement: &Placement) -> Json {
    let all = placement.overrides.iter().filter_map(|one| {
        let inside = one.on.as_ref().map(|on| &on.inside)?;
        let value = one.value.clone().filter(|_| one.how == "value")?;
        let field = text(&one.field);
        let (inside, value) = (inside.write(), value);
        Some(object([
            ("inside", inside),
            ("field", field),
            ("value", value),
        ]))
    });
    let all: Vec<Json> = all.collect();
    (!all.is_empty())
        .then(|| Is::List(all).into())
        .unwrap_or_else(|| Is::Nothing.into())
}

fn fixed<T: Field>(value: &Value<T>) -> Json {
    value.fixed().map_or(Is::Nothing.into(), Field::write)
}

/// They come by id, and equal ones stay that way.
fn in_order(mut all: Vec<(&Order, Json)>) -> Json {
    kino_math::sort_by(&mut all, |a, b| a.0.cmp(b.0));
    Is::List(all.into_iter().map(|(_, one)| one).collect()).into()
}

pub fn object<const N: usize>(fields: [(&str, Json); N]) -> Json {
    Is::Object(fields.map(|(name, value)| (name.into(), value)).into()).into()
}

/// What has no name in its file can be found and called something all the same.
fn called(name: &str) -> Json {
    text(if name.is_empty() { "(no name)" } else { name })
}

pub fn text(text: impl ToString) -> Json {
    Is::Text(text.to_string()).into()
}

pub fn or_nothing(it: Option<impl ToString>) -> Json {
    it.map_or_else(|| Is::Nothing.into(), text)
}

fn number(number: impl ToString) -> Json {
    Is::Number(number.to_string()).into()
}
