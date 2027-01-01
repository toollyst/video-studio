//! Commands that anybody might give, in any order. They come from what every command says it
//! needs, so a new one is in the tests by itself. `kino_session` uses this file too.

use std::sync::LazyLock;

use kino_document::{
    ANGLES, EntityId, FilmId, Is, Json, Kept, LayerId, MarkerId, Own, PLACES, Place, PlacementId,
    PointId, Project, RowId, SceneId, TrackId, Value,
};
use kino_math::{FLICKS_PER_SECOND, Time};

use super::{About, Shape, about, names};

/// Random numbers that are the same in every run (SplitMix64).
pub struct Dice(pub u64);

impl Dice {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    }
    pub fn below(&mut self, end: usize) -> usize {
        (self.next() % end as u64) as usize
    }
    pub fn pick<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        (!all.is_empty()).then(|| all[self.below(all.len())])
    }
    pub fn number(&mut self) -> f64 {
        self.below(40_000) as f64 / 1000.0 - 20.0
    }
    pub fn point(&mut self) -> String {
        format!("[{},{},{}]", self.number(), self.number(), self.number())
    }
    pub fn id(&mut self, kind: &str) -> String {
        let id = EntityId::new(self.next(), [7; 10]).to_string();
        format!("\"{kind}{}\"", &id[2..])
    }
}

/// Any command, and arguments that look right. Nobody knows whether it can be done.
pub fn some_command(project: &Project, dice: &mut Dice) -> Option<(&'static str, String)> {
    inside(project, dice, 0)
}

/// `depth` is in how many batches it is.
fn inside(project: &Project, dice: &mut Dice, depth: u8) -> Option<(&'static str, String)> {
    // It is asked for hundreds of thousands of times.
    static ALL: LazyLock<[Vec<&About>; 2]> = LazyLock::new(|| {
        let all = || about().filter(|one| names().any(|name| name == one.name));
        [
            all().collect(),
            all().filter(|one| one.name != "batch").collect(),
        ]
    });
    let one = dice.pick(&ALL[usize::from(depth >= 2)])?;
    // Soon there would be nothing left to do anything with.
    let ends = ["entity.delete", "placement.pin", "placement.pinOthers"];
    if ends.contains(&one.name) && dice.below(8) > 0 {
        return inside(project, dice, depth);
    }
    if one.name == "value.set" && dice.below(8) > 0 {
        return Some((one.name, some_field(project, dice)?));
    }
    match some_args(one, project, dice, depth) {
        Some(args) => Some((one.name, args)),
        // There are no sounds in most projects, and most skies stay as they are.
        None if one.name.starts_with("audio.")
            || one.name.starts_with("marker.")
            || one.name == "scene.deleteHour" =>
        {
            inside(project, dice, depth)
        }
        None => None,
    }
}

/// Something in a scene that is made of others.
fn a_group(project: &Project, dice: &mut Dice) -> Option<(PlacementId, SceneId)> {
    let groups = project.placements.iter().filter_map(|(id, (_, is))| {
        let (_, scene) = project.entities.get(&is.entity)?.scenes().next()?;
        Some((*id, scene))
    });
    dice.pick(&groups.collect::<Vec<_>>())
}

/// Something that is in something else, and how it is different only in one of those.
fn only_here(project: &Project, dice: &mut Dice) -> Option<String> {
    let (placement, scene) = a_group(project, dice)?;
    let inside = project.placements.iter();
    let inside = inside.filter(|(_, (at, _))| *at == scene);
    let one = dice.pick(&inside.map(|(id, _)| *id).collect::<Vec<_>>())?;
    let (field, value) = dice.pick(&[
        ("show.picture", "false"),
        ("at.p", "[1,2,3]"),
        ("at.s", "[2,1,1]"),
        ("label", "null"),
    ])?;
    let seed = dice.id("sd");
    Some(format!(
        r#"{{"placement":"{placement}","inside":["{one}"],"field":"{field}","value":{value},"seed":{seed}}}"#
    ))
}

/// Arguments for this one. Nothing when it needs something the project does not have.
pub fn some_args(of: &About, project: &Project, dice: &mut Dice, depth: u8) -> Option<String> {
    if of.name == "layer.mergeDown" {
        // Any two of them hardly ever go together.
        let above = project.motions.iter().flat_map(|((_, id), motion)| {
            let layers = motion.layers().iter().skip(1);
            layers.map(move |layer| (*id, layer.id))
        });
        if let Some((placement, layer)) = dice.pick(&above.collect::<Vec<_>>()) {
            return Some(format!(
                r#"{{"placement":"{placement}","layer":"{layer}"}}"#
            ));
        }
    }
    if of.name == "entity.detach" && dice.below(4) > 0 {
        let all = project.entities.values().flat_map(|entity| {
            let names = entity.parts.keys();
            names.map(|name| (entity.id, name.as_str()))
        });
        let all: Vec<_> = all.collect();
        let (entity, part) = dice.pick(&all)?;
        return Some(format!(r#"{{"entity":"{entity}","part":"{part}"}}"#));
    }
    if of.name == "placement.ungroup"
        && dice.below(8) > 0
        && let Some((id, _)) = a_group(project, dice)
    {
        let seed = dice.id("sd");
        return Some(format!(r#"{{"placement":"{id}","seed":{seed}}}"#));
    }
    if of.name == "placement.setInside"
        && dice.below(8) > 0
        && let Some(args) = only_here(project, dice)
    {
        return Some(args);
    }
    if of.name == "scene.deleteHour" && dice.below(4) > 0 {
        // Only what is there can be taken out.
        let scenes = project.scenes.values().flat_map(|scene| {
            let keys = match &scene.sky.time {
                Value::Keys(is) => &is.keys[..],
                _ => &[],
            };
            keys.iter().map(move |key| (scene.id, key.t))
        });
        let (scene, t) = dice.pick(&scenes.collect::<Vec<_>>())?;
        return Some(format!(r#"{{"scene":"{scene}","t":{}}}"#, t.flicks()));
    }
    if of.name == "marker.add" && dice.below(8) > 0 {
        let (id, film) = (dice.id("mk"), one_of(&project.films, dice)?);
        let place = some_place(project, dice);
        return Some(format!(r#"{{"id":{id},"film":{film},"name":"M",{place}}}"#));
    }
    if of.name == "marker.set" && dice.below(8) > 0 {
        let marker = dice.pick(&markers(project))?;
        let place = some_place(project, dice);
        return Some(format!(r#"{{"marker":"{marker}",{place}}}"#));
    }
    let mut all = Vec::new();
    let key = some_key(of.name, project, dice);
    let has_level = of.args.iter().any(|arg| arg.name == "level");
    let rig = (has_level && dice.below(8) > 0).then(|| some_rig(project, dice));
    let has_track = of.args.iter().any(|arg| arg.name == "track");
    let on = if has_track {
        Some(dice.pick(&tracks(project))?)
    } else {
        None
    };
    // How much, or from when to when, and hardly anybody says both.
    let of_two = of.name == "motion.copyKeys";
    let of_many = of_two || of.name == "motion.moveKeys";
    let ways = [
        "motion.shift",
        "motion.stretch",
        "motion.setStay",
        "motion.moveKeys",
    ];
    let is_much = dice.below(2) == 0;
    let one_way = ways.contains(&of.name) && dice.below(8) > 0;
    for arg in of.args {
        let needed = match arg.name {
            "by" | "rate" | "stay" => one_way.then_some(is_much),
            "from" | "t" => one_way.then_some(!is_much),
            "T" => one_way.then_some(false),
            _ => None,
        };
        if needed == Some(false) {
            continue;
        }
        if let Some(rig) = &rig {
            if let Some((_, value)) = rig.iter().find(|(name, _)| *name == arg.name) {
                all.push(format!(r#""{}":{value}"#, arg.name));
                continue;
            }
            if ["values", "p", "target", "seed", "placement"].contains(&arg.name) {
                continue;
            }
        }
        // Most of the time it only is about what is followed, and there is not one of many yet.
        let rare = ["span", "kind", "blend", "into"].contains(&arg.name);
        if of.name == "camera.follow" && rare && dice.below(4) > 0 {
            continue;
        }
        match (arg.name, on) {
            ("film", Some((film, _))) => {
                all.push(format!(r#""film":"{film}""#));
                continue;
            }
            ("track", Some((_, track))) if arg.needed => {
                all.push(format!(r#""track":"{track}""#));
                continue;
            }
            _ => {}
        }
        // It goes only with some others.
        let rare = ["early", "t", "T"].contains(&arg.name);
        if of.name == "motion.setFacing" && rare && dice.below(6) > 0 {
            continue;
        }
        // Many that follow each other over long times would take the tests most of their time.
        if of.name == "camera.follow" && arg.name == "soft" && dice.below(8) > 0 {
            all.push(r#""soft":0.1"#.into());
            continue;
        }
        match (arg.name, &key) {
            ("of", Some((of, ..))) => all.push(format!(r#""of":"{of}""#)),
            ("from", Some((of, ..))) if of_two => all.push(format!(r#""from":"{of}""#)),
            ("from", Some((.., t))) => all.push(format!(r#""from":{}"#, t.flicks())),
            ("keys", Some((_, field, t))) => {
                all.push(format!(
                    r#""keys":[{{"field":{field:?},"at":[{}]}}]"#,
                    t.flicks()
                ));
            }
            ("field", Some((_, field, _))) => all.push(format!(r#""field":{field:?}"#)),
            // A key that is there has the moment that is written with it.
            ("own", Some((.., t))) => all.push(format!(r#""own":{}"#, t.flicks())),
            ("t", Some((.., t))) if of.name == "motion.setValueKey" => {
                all.push(format!(r#""t":{}"#, t.flicks()));
            }
            _ => {}
        }
        let said = ["of", "field", "own", "from", "keys"].contains(&arg.name)
            || (!of_many && ["t", "T"].contains(&arg.name));
        if key.is_some() && said {
            continue;
        }
        if !arg.needed && needed.is_none() && dice.below(2) == 0 {
            continue;
        }
        let value = match dice.pick(arg.examples) {
            Some(example)
                if matches!(arg.is, Shape::Any) || arg.name == "asset" || dice.below(2) == 0 =>
            {
                example.into()
            }
            _ if arg.new => some_id(&arg.is, dice),
            _ => value(&arg.is, project, dice, depth)?,
        };
        all.push(format!(r#""{}":{value}"#, arg.name));
    }
    Some(format!("{{{}}}", all.join(",")))
}

/// Puts into any field what stands in another one of that record, or something close to it.
fn some_field(project: &Project, dice: &mut Dice) -> Option<String> {
    let at = dice.pick(&project.pointing())?;
    let mut all = vec![(String::new(), project.record(&at)?)];
    let mut next = 0;
    while let Some((way, json)) = all.get(next).cloned() {
        let inside: Vec<(String, Json)> = match json.is {
            Is::Object(all) => all
                .into_iter()
                .map(|(name, is)| (format!("{name:?}"), is))
                .collect(),
            Is::List(all) => (0..).map(|at: usize| at.to_string()).zip(all).collect(),
            _ => Vec::new(),
        };
        let comma = if way.is_empty() { "" } else { "," };
        all.extend(
            inside
                .into_iter()
                .map(|(step, is)| (format!("{way}{comma}{step}"), is)),
        );
        next += 1;
    }
    all.remove(0);
    let (way, is) = &all[dice.below(all.len())];
    let mut to = String::new();
    match (dice.below(4), &is.is) {
        (0, _) => all[dice.below(all.len())].1.write_line(&mut to),
        (_, Is::Bool(is)) => to = (!is).to_string(),
        (_, Is::Number(_)) if dice.below(2) == 0 => to = dice.below(9).to_string(),
        (_, Is::Number(_)) => to = dice.number().to_string(),
        (1, _) => to = "null".into(),
        _ => is.write_line(&mut to),
    }
    let of = match at {
        Place::Motion(..) | Place::WithinMotion(..) => format!("{}/motion", at.id()),
        _ => at.id(),
    };
    Some(format!(r#"{{"of":"{of}","path":[{way}],"to":{to}}}"#))
}

fn some_id(shape: &Shape, dice: &mut Dice) -> String {
    let Shape::Id(kind) = shape else { panic!() };
    dice.id(kind)
}

fn value(shape: &Shape, project: &Project, dice: &mut Dice, depth: u8) -> Option<String> {
    let list = |of: &Shape, count: usize, dice: &mut Dice| {
        let all = (0..count).map(|_| value(of, project, dice, depth));
        Some(format!("[{}]", all.collect::<Option<Vec<_>>>()?.join(",")))
    };
    let odd = dice.below(16) == 0;
    Some(match shape {
        Shape::Text if odd => dice.pick(&[r#""""#, r#""\n""#, r#""é \"$x\" ""#])?.into(),
        Shape::Text => format!(r#""Some {}""#, dice.below(1000)),
        Shape::Yes => ["true", "false"][dice.below(2)].into(),
        Shape::Number if odd => dice.pick(&["0", "1e300", "-9007199254740993"])?.into(),
        Shape::Number => dice.number().to_string(),
        Shape::Whole if odd => dice.pick(&["0", "9007199254740993"])?.into(),
        Shape::Whole => (dice.below(40) as i64 - 20).to_string(),
        Shape::Count if odd => dice.pick(&["1", "4294967295"])?.into(),
        Shape::Count => (1 + dice.below(2000)).to_string(),
        Shape::Time if odd => dice.pick(&["0", "9007199254740993"])?.into(),
        Shape::Time => {
            let frames = dice.below(200) as i64 - 20;
            (frames * FLICKS_PER_SECOND / 24).to_string()
        }
        Shape::Id(kind) if odd => dice.id(kind),
        Shape::Id(kind) => match *kind {
            "en" => one_of(&project.entities, dice)?,
            "lo" => one_of(&project.locations, dice)?,
            "sc" => one_of(&project.scenes, dice)?,
            "pl" => one_of(&project.placements, dice)?,
            "fi" => one_of(&project.films, dice)?,
            "sh" => one_of(&project.shots, dice)?,
            // Hardly any project has some.
            "da" => one_of(&project.data, dice).unwrap_or_else(|| dice.id(kind)),
            "pt" => match dice.pick(&points(project)) {
                Some(point) => format!("\"{point}\""),
                None => dice.id(kind),
            },
            // Many projects have none.
            "mk" => match dice.pick(&markers(project)) {
                Some(marker) => format!("\"{marker}\""),
                None => dice.id(kind),
            },
            "ly" => match dice.pick(&layers(project)) {
                Some(layer) => format!("\"{layer}\""),
                None => dice.id(kind),
            },
            "au" => format!("\"{}\"", dice.pick(&sounds(project))?),
            _ => dice.id(kind),
        },
        Shape::Row(count, of) => list(of, *count, dice)?,
        Shape::List(of) => {
            let count = dice.below(4);
            list(of, count, dice)?
        }
        Shape::OrNull(_) if dice.below(4) == 0 => "null".into(),
        Shape::OrNull(of) | Shape::Named(_, of) => value(of, project, dice, depth)?,
        Shape::Group(parts) => {
            let parts = parts.iter().filter(|part| part.needed);
            let all = parts.map(|part| {
                let value = value(&part.is, project, dice, depth)?;
                Some(format!(r#""{}":{value}"#, part.name))
            });
            format!("{{{}}}", all.collect::<Option<Vec<_>>>()?.join(","))
        }
        Shape::Either(all) => value(&dice.pick(all)?, project, dice, depth)?,
        Shape::Word(_) if odd => r#""none of these""#.into(),
        Shape::Word(all) => format!(r#""{}""#, dice.pick(all)?),
        Shape::Any => "{}".into(),
        Shape::Commands => {
            let some = (0..1 + dice.below(4)).filter_map(|_| inside(project, dice, depth + 1));
            let some = some.map(|(name, args)| format!(r#"{{"name":"{name}","args":{args}}}"#));
            format!("[{}]", some.collect::<Vec<_>>().join(","))
        }
    })
}

/// Every track with its film. By chance hardly any two of them go together.
fn tracks(project: &Project) -> Vec<(FilmId, TrackId)> {
    let films = project.films.values();
    let all = films.flat_map(|film| film.audio.tracks.iter().map(|track| (film.id, track.id)));
    all.collect()
}

fn sounds(project: &Project) -> Vec<RowId> {
    let all = project.rows.keys().copied();
    all.filter(|id| matches!(id, RowId::Sound(_))).collect()
}

fn layers(project: &Project) -> Vec<LayerId> {
    let takes = project.motions.values().flat_map(|motion| &motion.takes);
    let layers = takes.flat_map(|take| &take.layers);
    layers.map(|layer| layer.id).collect()
}

fn markers(project: &Project) -> Vec<MarkerId> {
    let all = project.rows.keys().filter_map(|id| match id {
        RowId::Marker(id) => Some(*id),
        _ => None,
    });
    all.collect()
}

/// What a marker goes along with, and when: hardly any two of these fit by chance.
fn some_place(project: &Project, dice: &mut Dice) -> String {
    let t = (dice.below(120) as i64 - 10) * FLICKS_PER_SECOND / 24;
    let to = ["film", "shot", "scene", "marker"][dice.below(4)];
    let of = match to {
        "shot" => one_of(&project.shots, dice),
        "scene" => one_of(&project.scenes, dice),
        "marker" => dice.pick(&markers(project)).map(|id| format!("\"{id}\"")),
        _ => None,
    };
    match of {
        Some(of) if dice.below(3) > 0 => format!(r#""to":"{to}","of":{of},"at":{t}"#),
        Some(of) if to == "marker" => format!(r#""to":"{to}","of":{of},"t":{t}"#),
        _ if to != "marker" => format!(r#""to":"{to}","t":{t}"#),
        _ => format!(r#""t":{t}"#),
    }
}

/// Every point of every path.
fn points(project: &Project) -> Vec<PointId> {
    let takes = project.motions.values().flat_map(|motion| &motion.takes);
    let layers = takes.flat_map(|take| &take.layers);
    let paths = layers.filter_map(|layer| layer.position.as_ref()?.path.as_ref());
    let points = paths.flat_map(|path| &path.points);
    points.map(|point| point.id).collect()
}

/// A value that can change and a moment, or one that has a key already when that is needed. By
/// chance hardly any command would be about one.
fn some_key(name: &str, project: &Project, dice: &mut Dice) -> Option<(PlacementId, String, Time)> {
    if name == "motion.setValueKey" {
        let all: Vec<_> = project.placements.values().map(|(_, one)| one).collect();
        let one = dice.pick(&all)?;
        let fields = Own::of(one, project.entities.get(&one.entity)?).keyable();
        let fields = fields.into_iter().map(|(field, _)| field);
        let fields = fields.chain(ANGLES.map(String::from));
        let fields: Vec<_> = fields.chain(PLACES.map(String::from)).collect();
        let field = fields.get(dice.below(fields.len()))?.clone();
        let frame = dice.below(200) as i64;
        return Some((
            one.id,
            field,
            Time::from_flicks(frame * FLICKS_PER_SECOND / 24),
        ));
    }
    let about = [
        "motion.setKeyShape",
        "motion.deleteKeys",
        "motion.moveKeys",
        "motion.copyKeys",
    ];
    if !about.contains(&name) {
        return None;
    }
    let mut all = Vec::new();
    for ((_, of), motion) in &project.motions {
        let layers = motion.takes.iter().flat_map(|take| &take.layers);
        for channel in layers.flat_map(|layer| &layer.channels) {
            let field = &channel.field[..];
            all.extend(channel.keys.iter().map(|key| (*of, field, key.t)));
        }
        let layers = motion.takes.iter().flat_map(|take| &take.layers);
        for axes in layers.filter_map(|layer| layer.going()) {
            for (field, axis) in PLACES.into_iter().zip(axes.all()) {
                all.extend(axis.keys.iter().map(|key| (*of, field, key.t)));
            }
        }
        let layers = motion.takes.iter().flat_map(|take| &take.layers);
        for axes in layers.filter_map(|layer| layer.turning()) {
            for (field, axis) in ANGLES.into_iter().zip(axes.all()) {
                all.extend(axis.keys.iter().map(|key| (*of, field, key.t)));
            }
        }
    }
    let (of, field, t) = dice.pick(&all)?;
    Some((of, field.into(), t))
}

/// A camera, and what one level under it can do. By chance hardly any of that goes together.
fn some_rig(project: &Project, dice: &mut Dice) -> Vec<(&'static str, String)> {
    let placed = project.placements.values().map(|(_, one)| one);
    let is_camera = |id| {
        project
            .entities
            .get(id)
            .is_some_and(|is| is.kind() == "camera")
    };
    let cameras: Vec<_> = placed.filter(|one| is_camera(&one.entity)).collect();
    let (level, kind, name, value) = [
        ("base", "stay", "p", "[1,2,3]"),
        ("arm", "arm", "values", r#"{"length":2,"raise":30}"#),
        ("head", "turn", "values", r#"{"pan":10}"#),
        ("hand", "shake", "seed", "5"),
        ("fix", "add", "p", "[0,0.5,0]"),
    ][dice.below(5)];
    let camera = dice
        .pick(&cameras)
        .map(|one| ("placement", format!("\"{}\"", one.id)));
    let all = [("level", level), ("kind", kind)].map(|(name, is)| (name, format!("\"{is}\"")));
    all.into_iter()
        .chain(camera)
        .chain([(name, value.into())])
        .collect()
}

/// The whole command as one line. What is about a moment of a film needs a shot on screen, and
/// what is about a camera goes for all shots that are taken with it.
pub fn envelope(project: &Project, name: &str, args: &str) -> String {
    let shot = project.shots.keys().next();
    let shot = shot.filter(|_| args.contains(r#""T":"#));
    let seen = shot.map(|id| format!(r#","seenShot":"{id}""#));
    let seen = seen.unwrap_or_default();
    format!(r#"{{"name":"{name}","args":{args},"by":"pe_me","scope":"all"{seen}}}"#)
}

fn one_of<K: ToString, V>(all: &Kept<K, V>, dice: &mut Dice) -> Option<String> {
    let at = (!all.is_empty()).then(|| dice.below(all.len()))?;
    Some(format!("\"{}\"", all.keys().nth(at)?.to_string()))
}
