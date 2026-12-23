//! A set: what stands in a scene, as one file that can be put into any scene of any project.

use std::collections::{BTreeMap, BTreeSet};

use kino_document::{
    Entity, EntityId, Field, Is, Json, Motion, Order, Place, Placement, PlacementId, Project,
    SceneId, SeedId, Step, is_id,
};

use crate::about::define;
use crate::args::Args;
use crate::envelope::Refusal;
use crate::work::{Done, Work, at_the_end, between};

const VERSION: u32 = 1;

/// What [`set_of`] makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Set {
    /// The file.
    pub text: String,
    /// How many things stand in it.
    pub placed: usize,
    /// How many entities these are.
    pub entities: usize,
    /// How many lines of the scene are not in it, because this version does not know them.
    pub left_out: usize,
}

/// Makes a set from a scene. The records are as they stand in the files of the project, with
/// their ids. The same project always gives the same bytes.
///
/// ```json
/// {"format":"set/1", "name":"Blocks", "sky":{"kind":"day"}, "camera":"pl_…",
///  "entities":[], "placements":[], "motions":[]}
/// ```
///
/// # Errors
/// When there is no such scene, or something in it points at what is not there.
pub fn set_of(project: &Project, scene: SceneId) -> Result<Set, String> {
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

    let used: BTreeSet<EntityId> = kino_math::set(placed.iter().map(|placement| placement.entity));
    let mut entities: Vec<&Entity> = used.iter().map(|id| &project.entities[id]).collect();
    kino_math::sort_by(&mut entities, |a, b| {
        (&a.order, a.id).cmp(&(&b.order, b.id))
    });
    let motions = placed
        .iter()
        .filter_map(|p| project.motions.get(&(scene, p.id)));

    let mut set = vec![
        ("format".into(), format!("set/{VERSION}").write()),
        ("name".into(), is.name.write()),
    ];
    let has_sky = !matches!(&is.sky.is, Is::Object(all) if all.is_empty());
    set.extend(has_sky.then(|| ("sky".into(), is.sky.clone())));
    let camera = first_camera(project, &placed);
    set.extend(camera.map(|id| ("camera".into(), id.write())));
    set.push(("entities".into(), list(&entities)));
    set.push(("placements".into(), list(&placed)));
    let motions: Vec<&Motion> = motions.collect();
    if !motions.is_empty() {
        set.push(("motions".into(), list(&motions)));
    }
    let mut text = String::new();
    Json::from(Is::Object(set)).write_file(&mut text);
    Ok(Set {
        text,
        placed: placed.len(),
        entities: entities.len(),
        left_out: project.unknown_in(scene),
    })
}

fn list<T: Field>(all: &[&T]) -> Json {
    Is::List(all.iter().map(|one| one.write()).collect()).into()
}

/// The camera of the first shot that shows the scene, and otherwise the first one that stands
/// in it.
fn first_camera(project: &Project, placed: &[&Placement]) -> Option<PlacementId> {
    let is_camera = |p: &&&Placement| project.entities[&p.entity].kind == "camera";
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
            r#"{"format":"set/1","sky":{"kind":"day"},"entities":[],"placements":[]}"#,
            r#"{"format":"set/1","camera":"pl_00000000000000000000000001","entities":[{"id":"en_00000000000000000000000001","name":"C","order":"a0","kind":"camera","category":"camera","body":{}}],"placements":[{"id":"pl_00000000000000000000000001","entity":"en_00000000000000000000000001","order":"a0","at":{"p":[1,2,3]}}],"motions":[{"placement":"pl_00000000000000000000000001","takes":[{"id":"tk_00000000000000000000000001","range":[0,9]}]}]}"#,
        ],
        /// All ids of what is new are made from this one.
        seed: SeedId = new,
        /// A camera of the scene. It goes to where the first one of the set stands, and that
        /// one does not come as one more.
        camera: Option<PlacementId>,
    }
}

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
    check_format(&set)?;
    let first = set
        .get("camera")
        .and_then(|id| id.is.text())
        .map(String::from);
    let camera = camera.filter(|_| first.is_some());
    if let Some(camera) = camera {
        let moves = work.project.motions.contains_key(&(scene, camera));
        if work.placement(camera)?.1.pinned || moves {
            let why = format!("{camera} is pinned or moves, so it cannot go to another place");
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
    put_ids(&mut set, &ids);

    // What else a newer version wrote about the set as a whole has no place in a project.
    let mut set = Args::new(set)?;
    let mut entities: Vec<Entity> = set.take("entities")?;
    let mut placements: Vec<Placement> = set.take("placements")?;
    let motions: Vec<Motion> = set.maybe("motions")?.unwrap_or_default();
    let old = |id: &str| {
        let was = ids.iter().find(|(_, new)| *new == id);
        was.map_or_else(|| id.to_string(), |(old, _)| old.clone())
    };
    if let Some(id) = twice(&entities, &placements, &motions) {
        return Err(Refusal::bad(format!("{} is in the set twice", old(&id))));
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
    }
    let all = work.project.placements.values();
    let here = all.filter(|(stands_in, _)| *stands_in == scene);
    let mut order = at_the_end(here.map(|(_, placement)| &placement.order))?;
    kino_math::sort_by(&mut placements, |a, b| a.order.cmp(&b.order));
    for mut placement in placements {
        let at = Place::Placement(scene, placement.id);
        made.push(at);
        if Some(placement.id) == camera {
            work.set(at, &[Step::Field("entity")], &placement.entity)?;
            work.set(at, &[Step::Field("at")], &placement.at)?;
            match &placement.parent {
                Some(parent) => work.set(at, &[Step::Field("parent")], parent)?,
                None => work.clear(at, "parent")?,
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
        work.create(at, &motion)?;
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
        if !matches!(sky.is, Is::Object(_)) {
            return Err(Refusal::bad("\"sky\" should be a group in { }"));
        }
        work.set(Place::Scene(scene), &[Step::Field("sky")], &sky)?;
    }
    Ok(())
}

fn check_format(set: &Json) -> Done {
    let format = set.get("format").and_then(|format| format.is.text());
    let version = format.and_then(|format| format.strip_prefix("set/"));
    match version.and_then(|version| version.parse::<u32>().ok()) {
        Some(1..=VERSION) => Ok(()),
        Some(1..) => Err(Refusal::bad("a newer version made this set")),
        _ => Err(Refusal::bad("this is not a set").fix("a set comes from: kino set")),
    }
}

/// Gives this order and moves on to the one after it.
fn next(order: &mut Order) -> Done<Order> {
    let after = between(Some(order), None)?;
    Ok(std::mem::replace(order, after))
}

/// Every text that is an id and stands where a record says its own, in the order of the file.
fn find_ids(json: Option<&Json>, found: &mut dyn FnMut(&str)) {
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

/// Puts the new ids where the old ones are, also in what this version does not know.
fn put_ids(json: &mut Json, ids: &BTreeMap<String, String>) {
    match &mut json.is {
        Is::Text(text) => {
            if let Some(new) = ids.get(text) {
                text.clone_from(new);
            }
        }
        Is::List(all) => all.iter_mut().for_each(|one| put_ids(one, ids)),
        Is::Object(all) => all.iter_mut().for_each(|(_, one)| put_ids(one, ids)),
        _ => {}
    }
}

/// The first id that two records have.
fn twice(entities: &[Entity], placements: &[Placement], motions: &[Motion]) -> Option<String> {
    let mut all: Vec<String> = entities.iter().map(|one| one.id.to_string()).collect();
    all.extend(placements.iter().map(|one| one.id.to_string()));
    for take in motions.iter().flat_map(|motion| &motion.takes) {
        all.push(take.id.to_string());
        for layer in &take.layers {
            all.push(layer.id.to_string());
            let path = layer.position.as_ref().and_then(|p| p.path.as_ref());
            let points = path.into_iter().flat_map(|path| &path.points);
            all.extend(points.map(|point| point.id.to_string()));
        }
    }
    let mut seen = BTreeSet::new();
    all.into_iter().find(|id| !seen.insert(id.clone()))
}
