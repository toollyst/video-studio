//! A set: what stands in a scene, as one file that can be put into any scene of any project.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use kino_document::{
    Body, Calc, Change, Channel, Entity, EntityId, Field, Is, Json, Layer, Motion, Order, Place,
    Placement, PlacementId, PointBody, Project, SceneId, SeedId, Sky, Step, Unfolded, Value, is_id,
    number_of, own_ids, raise, version_of,
};
use kino_evaluate::{goes_somewhere, rig_shown};

use super::motion::{Spot, widen};
use super::scene::is_kind_of_sky;
use crate::about::define;
use crate::args::Args;
use crate::envelope::Refusal;
use crate::work::{Done, Work, at_the_end, between};

/// What [`set_of`] makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    /// The file.
    pub text: String,
    /// How many things stand in it.
    pub placed: usize,
    /// How many entities these are.
    pub entities: usize,
    /// How many lines of the scene, and lights of its sky, are not in it, because they are about
    /// something else than what stands there, and how many things that stand in its groups.
    pub left_out: usize,
}

/// Makes a set from a scene. The records are as they stand in the files of the project, with
/// their ids. The same project always gives the same bytes. What stands in a group stands in the
/// set itself, and the group is an empty thing that it goes along with.
///
/// ```json
/// {"format":"set/32", "name":"Blocks", "calc":{"path":1}, "sky":{"kind":"day"}, "camera":"pl_…",
///  "entities":[], "placements":[], "motions":[], "codes":{"cd_…":"…"}}
/// ```
///
/// # Errors
/// When there is no such scene, or something in it points at what is not there.
pub fn set_of(project: &Project, scene: SceneId) -> Result<Set, String> {
    let unfolded = project.has_groups().then(|| Unfolded::of(project));
    let project = unfolded.as_ref().map_or(project, Unfolded::project);
    let there = project.scenes.get(&scene);
    let is = there.ok_or_else(|| format!("there is no scene {scene}"))?;
    let all = project.placements.values();
    let placed = all.filter(|(stands_in, _)| *stands_in == scene);
    let mut placed: Vec<&Placement> = placed.map(|(_, placement)| placement).collect();
    kino_math::sort_by(&mut placed, |a, b| (&a.order, a.id).cmp(&(&b.order, b.id)));
    let places: Vec<_> = placed
        .iter()
        .map(|p| Place::Placement(scene, p.id))
        .collect();
    if let Some((from, to)) = project.loose(&places).first() {
        return Err(format!(
            "{} needs {}, which is not there",
            from.id(),
            to.id()
        ));
    }

    let mut used: BTreeSet<EntityId> = BTreeSet::new();
    let of = placed.iter().flat_map(|one| [Some(one.entity), one.was]);
    let mut open: Vec<EntityId> = of.flatten().collect();
    while let Some(id) = open.pop() {
        if !used.insert(id) {
            continue;
        }
        for one in &project.entities[&id].wearing {
            if !project.entities.contains_key(&one.entity) {
                return Err(format!("{id} needs {}, which is not there", one.entity));
            }
            open.push(one.entity);
        }
    }
    let entities = used.iter().map(|id| empty(&project.entities[id]));
    let entities: Vec<Cow<Entity>> = entities.collect();
    let mut entities: Vec<&Entity> = entities.iter().map(AsRef::as_ref).collect();
    kino_math::sort_by(&mut entities, |a, b| {
        (&a.order, a.id).cmp(&(&b.order, b.id))
    });
    let motions = placed
        .iter()
        .filter_map(|p| project.motions.get(&(scene, p.id)));

    let mut set = vec![
        (
            "format".into(),
            format!("set/{}", version_of("set")).write(),
        ),
        ("name".into(), is.name.write()),
        ("calc".into(), project.settings.calc.write()),
    ];
    // A light that was deleted would keep the set out of every scene.
    let mut sky = is.sky.clone();
    let gone = |light: &mut PlacementId| placed.iter().all(|placement| placement.id != *light);
    let gone = [&mut sky.sun, &mut sky.moon].map(|light| light.take_if(gone));
    let has_sky = sky != Sky::default();
    set.extend(has_sky.then(|| ("sky".into(), sky.write())));
    let camera = first_camera(project, &placed);
    set.extend(camera.map(|id| ("camera".into(), id.write())));
    set.push(("entities".into(), list(&entities)));
    set.push(("placements".into(), list(&placed)));
    let motions: Vec<&Motion> = motions.collect();
    if !motions.is_empty() {
        set.push(("motions".into(), list(&motions)));
    }
    let codes = project.codes.iter().filter(|(at, _)| used.contains(&at.0));
    let codes = codes.map(|((_, id), text)| (id.to_string(), text.write()));
    let codes: Vec<(String, Json)> = codes.collect();
    if !codes.is_empty() {
        set.push(("codes".into(), Is::Object(codes).into()));
    }
    let within = project.within.values();
    let within = within.filter(|(group, _)| used.contains(group)).count();
    let mut text = String::new();
    Json::from(Is::Object(set)).write_file(&mut text);
    Ok(Set {
        text,
        placed: placed.len(),
        entities: entities.len(),
        left_out: project.more_in(scene) + gone.into_iter().flatten().count() + within,
    })
}

/// A group without what is in it.
fn empty(entity: &Entity) -> Cow<'_, Entity> {
    if entity.scenes().next().is_none() {
        return Cow::Borrowed(entity);
    }
    let mut entity = entity.clone();
    for part in entity.parts.values_mut() {
        if matches!(part.body, Body::Group(_)) {
            (part.kind, part.body) = ("point".into(), Body::Point(PointBody::default()));
        }
    }
    Cow::Owned(entity)
}

fn list<T: Field>(all: &[&T]) -> Json {
    Is::List(all.iter().map(|one| one.write()).collect()).into()
}

/// The camera of the first shot that shows the scene, and otherwise the first one that stands
/// in it.
fn first_camera(project: &Project, placed: &[&Placement]) -> Option<PlacementId> {
    let is_camera = |p: &&&Placement| project.entities[&p.entity].camera().is_some();
    let cameras: Vec<PlacementId> = placed.iter().filter(is_camera).map(|p| p.id).collect();
    let shots = project.shots.iter().filter_map(|(id, (film, shot))| {
        let camera = shot.camera.filter(|camera| cameras.contains(camera))?;
        let film = project.films.get(film).map(|it| (&it.order, it.id));
        Some(((film, &shot.order, *id), camera))
    });
    let shot = shots.min_by_key(|(at, _)| *at);
    shot.map(|(_, camera)| camera).or(cameras.first().copied())
}

define! {
    /// Puts everything in a set into a scene, as something new.
    Command "scene.applySet" => apply, Edit, Quick,
        ["세트 놓기", "Put a set into a scene"],
    ApplySet {
        /// The scene.
        scene: SceneId,
        /// The set, as `kino set` makes it.
        set: Json => [
            r#"{"format":"set/32","sky":{"kind":"day"},"entities":[],"placements":[]}"#,
            r#"{"format":"set/32","camera":"pl_00000000000000000000000001","entities":[{"id":"en_00000000000000000000000001","name":"C","order":"a0","category":"camera","forward":[0,0,-1],"parts":{"main":{"kind":"camera"}}}],"placements":[{"id":"pl_00000000000000000000000001","entity":"en_00000000000000000000000001","order":"a0","at":{"p":[1,2,3]}}],"motions":[{"placement":"pl_00000000000000000000000001","takes":[{"id":"tk_00000000000000000000000001","range":[0,9]}]}]}"#,
        ],
        /// All ids of what is new are made from this one.
        seed: SeedId = new,
        /// A camera of the scene. It goes to where the first one of the set stands, and that
        /// one does not come as one more.
        camera: Option<PlacementId>,
    }
}

/// What a camera gets from the one of the set. Its name and its place in the row stay.
const TAKEN_OVER: [&str; 9] = [
    "entity",
    "at",
    "parent",
    "release",
    "was",
    "states",
    "show",
    "clock",
    "overrides",
];

fn apply(work: &mut Work, args: ApplySet) -> Done {
    let ApplySet {
        scene,
        mut set,
        seed,
        camera,
    } = args;
    work.scene(scene)?;
    if let Some(camera) = camera {
        work.camera(scene, camera)?;
    }
    make_new(&mut set)?;
    let first = set
        .get("camera")
        .and_then(|id| id.is.text())
        .map(String::from);
    let camera = camera.filter(|_| first.is_some());
    if let Some(camera) = camera {
        let motion = work.project.motions.get(&(scene, camera));
        let moves = |motion| moves(motion) || rig_shown(motion, None).is_some();
        if work.placement(camera)?.1.pinned || motion.is_some_and(moves) {
            let why = format!(
                "{camera} is pinned or moves, or stands on something, so it stays where it is"
            );
            return Err(Refusal::bad(why).fix("without \"camera\", the one of the set comes too"));
        }
    }

    // The new id of everything that is born in the set.
    let mut ids: BTreeMap<String, String> = BTreeMap::new();
    if let (Some(first), Some(camera)) = (&first, camera) {
        ids.insert(first.clone(), camera.to_string());
    }
    let mut count = 0;
    for name in ["entities", "placements", "motions"] {
        find_ids(set.get(name), &mut |id| {
            if !ids.contains_key(id) {
                count += 1;
                ids.insert(id.into(), seed.nth(count, &id[..2]));
            }
        });
    }
    // These are no ids inside of a text, but the names of texts.
    let codes = set.get("codes").cloned();
    put_ids(&mut set, &ids);

    // What else a newer version wrote about the set as a whole has no place in a project.
    let mut set = Args::new(set)?;
    let _: Option<Calc> = set.maybe("calc")?;
    let mut entities: Vec<Entity> = set.take("entities")?;
    let mut placements: Vec<Placement> = set.take("placements")?;
    let motions: Vec<Motion> = set.maybe("motions")?.unwrap_or_default();
    if let Some(camera) = camera {
        let motion = work.project.motions.get(&(scene, camera));
        let changes = |layer: &Layer| {
            !(layer.channels.is_empty() && layer.focus.is_empty())
                || layer.weight.fixed().is_none()
                || layer.turning().is_some()
        };
        let changes =
            motion.is_some_and(|is| is.takes.iter().flat_map(|take| &take.layers).any(changes));
        let own = &work.placement(camera)?.1.clock;
        let theirs = placements.iter().find(|one| one.id == camera);
        if changes && theirs.is_some_and(|one| one.clock != *own) {
            let why =
                format!("{camera} changes with time, and the camera of the set has another clock");
            return Err(Refusal::bad(why).fix("without \"camera\", the one of the set comes too"));
        }
    }
    let old = |id: &str| {
        let was = ids.iter().find(|(_, new)| *new == id);
        was.map_or_else(|| id.to_string(), |(old, _)| old.clone())
    };
    let mut all = [own_ids(&entities), own_ids(&placements), own_ids(&motions)].concat();
    let mut seen = BTreeSet::new();
    all.retain(|id| !seen.insert(id.clone()));
    if let Some(id) = all.first() {
        return Err(Refusal::bad(format!("{} is in the set twice", old(id))));
    }
    let first = first.map(|first| ids.get(&first).cloned().unwrap_or(first));
    if let Some(first) = first
        && !placements
            .iter()
            .any(|placement| placement.id.to_string() == first)
    {
        return Err(Refusal::unknown(format!(
            "the camera {} is not in the set",
            old(&first)
        )));
    }

    let mut made = Vec::new();
    let all = work.project.entities.values().map(|entity| &entity.order);
    let mut order = at_the_end(all)?;
    kino_math::sort_by(&mut entities, |a, b| a.order.cmp(&b.order));
    for mut entity in entities {
        entity.order = next(&mut order)?;
        made.push(Place::Entity(entity.id));
        work.create(Place::Entity(entity.id), &entity)?;
        for code in &entity.code {
            let text = codes
                .as_ref()
                .and_then(|all| all.get(&old(&code.id.to_string())));
            if let Some(text) = text {
                let is = Is::Object(vec![("text".into(), text.clone())]).into();
                let at = Place::Code(entity.id, code.id);
                work.change(Change::Create { at, is })?;
            }
        }
    }
    let all = work.project.placements.values();
    let here = all.filter(|(stands_in, _)| *stands_in == scene);
    let mut order = at_the_end(here.map(|(_, placement)| &placement.order))?;
    kino_math::sort_by(&mut placements, |a, b| a.order.cmp(&b.order));
    for mut placement in placements {
        let at = Place::Placement(scene, placement.id);
        made.push(at);
        if Some(placement.id) == camera {
            let is = placement.write();
            for name in TAKEN_OVER {
                match is.get(name) {
                    Some(is) => work.set(at, &[Step::Field(name)], is)?,
                    None => work.clear(at, name)?,
                }
            }
        } else {
            placement.order = next(&mut order)?;
            work.create(at, &placement)?;
        }
    }
    for motion in motions {
        let at = Place::Motion(scene, motion.placement);
        if !made.contains(&Place::Placement(scene, motion.placement)) {
            let id = old(&motion.placement.to_string());
            return Err(Refusal::unknown(format!(
                "the set moves {id}, which is not in it"
            )));
        }
        match work.project.motions.get(&(scene, motion.placement)) {
            // Only the camera that is there has one already.
            Some(own) => {
                let both = led(own.clone(), motion);
                work.delete(at)?;
                work.create(at, &both)?;
                for spot in Spot::all(&both) {
                    widen(work, at, spot)?;
                }
            }
            None => work.create(at, &motion)?,
        }
    }
    if let Some((from, to)) = work.project.loose(&made).first() {
        let (from, to) = (old(&from.id()), to.id());
        return Err(Refusal::unknown(format!(
            "in the set, {from} needs {to}, which is not in it"
        )));
    }
    if let Some(camera) = camera {
        // The one in the set may have been something else.
        work.camera(scene, camera)?;
    }
    if let Some(sky) = set.raw("sky") {
        let sky: Sky = sky.to().map_err(|problem| problem.named("sky"))?;
        if sky.kind.is_some() {
            is_kind_of_sky(sky.kind.as_deref())?;
        }
        for light in [sky.sun, sky.moon].into_iter().flatten() {
            if !made.contains(&Place::Placement(scene, light)) {
                let id = old(&light.to_string());
                return Err(Refusal::unknown(format!(
                    "the sky of the set needs {id}, which is not in it"
                )));
            }
        }
        work.set(Place::Scene(scene), &[Step::Field("sky")], &sky)?;
    }
    Ok(())
}

/// Whether something goes anywhere, or turns over time.
fn moves(motion: &Motion) -> bool {
    goes_somewhere(motion)
        || motion
            .layers()
            .iter()
            .any(|layer| layer.turning().is_some())
}

/// The motion of a camera that went nowhere, now that it goes where the one of a set does. What
/// already changes with time stays as it is. The takes of the set that do not count there come
/// too, and do not count here either.
fn led(mut own: Motion, set: Motion) -> Motion {
    let (Some(take), layer) = own.hand_layer() else {
        return set;
    };
    let theirs = set.layers();
    let others = (0..set.takes.len()).filter(|at| Some(*at) != set.hand_layer().0);
    let others = others.map(|at| set.takes[at].clone());
    let layers = &mut own.takes[take].layers;
    // Two that each say all there is become one, and anything else lies on top as it is.
    let plain = |layer: &Layer| {
        layer.from == "hand"
            && layer.mode == "over"
            && layer.weight == Value::Fixed(1.0)
            && layer.fields.is_empty()
            && layer.on
            && !layer.locked
            && layer.rig.is_none()
            && layer.focus.is_empty()
    };
    let hands = layers.iter().filter(|layer| layer.from == "hand").count();
    match (layer.map(|layer| &mut layers[layer]), theirs) {
        (Some(there), [is]) if hands == 1 && plain(there) && plain(is) => {
            let is = is.clone();
            let axes = is.turning().cloned();
            there.position = is.position.or(there.position.take());
            there.facing = there.facing.take().or(is.facing);
            if let Some(facing) = there.facing.as_mut().filter(|own| own.axes.is_none()) {
                facing.axes = axes;
            }
            let new = |one: &Channel| there.channels.iter().all(|own| own.field != one.field);
            let new: Vec<_> = is.channels.into_iter().filter(new).collect();
            there.channels.extend(new);
        }
        _ => layers.extend(theirs.iter().cloned()),
    }
    own.takes.extend(others);
    own
}

/// The names of the formulas with which what moves in this set was made otherwise than what is in
/// this project. It moves as the others there do.
#[must_use]
pub fn calc_differs(project: &Project, set: &Json) -> Vec<&'static str> {
    let moves = |motions: &&Json| matches!(&motions.is, Is::List(all) if !all.is_empty());
    let format = set.get("format").and_then(|format| format.is.text());
    let number = format.and_then(|format| number_of("set", format));
    let calc = match set.get("calc") {
        Some(calc) => calc.clone(),
        // Before a set said it, there was only the first of each.
        None if number < Some(version_of("set")) => Is::Object(Vec::new()).into(),
        None => return Vec::new(),
    };
    let calc: Option<Calc> = calc
        .to()
        .ok()
        .filter(|_| set.get("motions").is_some_and(|all| moves(&all)));
    calc.map_or(Vec::new(), |calc| calc.differs(&project.settings.calc))
}

/// Makes a set of any version what it is now.
fn make_new(set: &mut Json) -> Done {
    let format = set.get("format").and_then(|format| format.is.text());
    match format.and_then(|format| number_of("set", format)) {
        Some(number) if number > version_of("set") => {
            Err(Refusal::bad("a newer version made this set"))
        }
        Some(number) => Ok(raise("set", number, false, set)?),
        None => Err(Refusal::bad("this is not a set").fix("a set comes from: kino set")),
    }
}

/// Gives this order and moves on to the one after it.
fn next(order: &mut Order) -> Done<Order> {
    let after = between(Some(order), None)?;
    Ok(std::mem::replace(order, after))
}

/// Every text that is an id and stands where a record says its own, in the order of the file.
pub(super) fn find_ids(json: Option<&Json>, found: &mut dyn FnMut(&str)) {
    match json.map(|json| &json.is) {
        Some(Is::List(all)) => all.iter().for_each(|one| find_ids(Some(one), found)),
        Some(Is::Object(all)) => {
            for (name, one) in all {
                match one.is.text().filter(|text| name == "id" && is_id(text)) {
                    Some(id) => found(id),
                    None => find_ids(Some(one), found),
                }
            }
        }
        _ => {}
    }
}

/// Makes a record another one: it gets the id `new`, and all that is born in it one that `nth`
/// makes. Says which one is which now.
pub(super) fn born_again(
    json: &mut Json,
    new: &str,
    nth: &dyn Fn(u64, &str) -> String,
) -> BTreeMap<String, String> {
    let own = json.get("id").and_then(|id| id.is.text()).map(String::from);
    let (mut ids, mut count) = (BTreeMap::new(), 0);
    find_ids(Some(json), &mut |id| {
        if Some(id) != own.as_deref() {
            count += 1;
            ids.insert(id.into(), nth(count, &id[..2]));
        }
    });
    ids.extend(own.map(|own| (own, new.into())));
    put_ids(json, &ids);
    ids
}

/// Puts the new ids where the old ones are, also in what this version does not know, and in what
/// says more behind one, as `pl_…/motion` does.
pub(crate) fn put_ids(json: &mut Json, ids: &BTreeMap<String, String>) {
    match &mut json.is {
        Is::Text(text) => {
            let of = text.find('/').unwrap_or(text.len());
            if let Some(new) = ids.get(&text[..of]) {
                text.replace_range(..of, new);
            }
        }
        Is::List(all) => all.iter_mut().for_each(|one| put_ids(one, ids)),
        Is::Object(all) => all.iter_mut().for_each(|(_, one)| put_ids(one, ids)),
        _ => {}
    }
}
