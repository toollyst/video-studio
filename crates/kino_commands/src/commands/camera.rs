use std::collections::BTreeMap;

use kino_document::{
    At, Body, CameraBody, EntityId, Exposure, Field, Motion, Override, Place, Placement,
    PlacementId, SceneId, SeedId, ShotId, Step, Turn, Value, View, range,
};

use super::facing::looking_at;
use super::set::{find_ids, put_ids};
use super::{entity, placement};
use crate::about::define;
use crate::args::within;
use crate::envelope::Refusal;
use crate::names::Called;
use crate::work::{Done, Work, between, tidy};

define! {
    /// Makes a camera that sees what is seen now, and puts it there.
    Command "camera.createFromView" => create_from_view, Edit, Quick,
        ["보는 곳에 카메라 놓기", "Place a camera where you look from"] when ["stage"],
    CreateFromView {
        /// The camera in the scene.
        id: PlacementId = new,
        /// The camera itself.
        new_entity as "newEntity": EntityId = new,
        /// The scene it is put into.
        scene: SceneId,
        /// What it is called.
        name: Called,
        /// From where one looks.
        view: View,
    }

    /// Gives a shot a camera of its own, which is where the old one is and moves as it does. The
    /// other shots keep the old one, and so does what goes along with it. Nothing happens when no
    /// other shot is taken with it.
    Command "camera.forkForShot" => fork_for_shot, Edit, Quick,
        ["이 샷만의 카메라로", "Give this shot a camera of its own"] when ["shot"],
    ForkForShot {
        /// The shot.
        shot: ShotId,
        /// All ids of what is new come from this.
        seed: SeedId = new,
    }
}

fn fork_for_shot(work: &mut Work, ForkForShot { shot, seed }: ForkForShot) -> Done {
    let camera = work.shot(shot)?.1.camera;
    let mut others = work.project.shots.iter();
    if camera.is_some() && !others.any(|(id, (_, one))| *id != shot && one.camera == camera) {
        return Ok(());
    }
    fork(work, shot, seed).map(|_| ())
}

/// Says also which id of the old camera is which of the new one.
pub fn fork(work: &mut Work, id: ShotId, seed: SeedId) -> Done<BTreeMap<String, String>> {
    let (film, shot) = work.shot(id)?.clone();
    let camera = shot.camera;
    let old = camera.ok_or_else(|| Refusal::bad("this shot has no camera"))?;
    let (scene, placed) = work.placement(old)?.clone();
    let id = |n: u64, kind: &str| seed.nth(n, kind);
    let made = || Refusal::bad("no id can be made from this \"seed\"");
    let new = PlacementId::parse(&id(1, "pl")).ok_or_else(made)?;
    let copy = entity::Duplicate {
        id: EntityId::parse(&id(2, "en")).ok_or_else(made)?,
        entity: placed.entity,
        name: None,
    };
    let mut ids = entity::copied(work, copy)?;
    ids.insert(old.to_string(), new.to_string());

    let project = &*work.project;
    let motion = project.motions.get(&(scene, old)).map(Field::write);
    let its = |one: &Override| one.on.as_ref().is_some_and(|on| on.placement == Some(old));
    let mut is = placed.write();
    let (mut count, mut changes) = (2, Vec::new());
    for one in &shot.changes {
        changes.push((its(one), one.write()));
    }
    let own = changes.iter().filter(|(its, _)| *its).map(|(_, one)| one);
    for json in motion.iter().chain([&is]).chain(own) {
        find_ids(Some(json), &mut |old| {
            if !ids.contains_key(old) {
                count += 1;
                ids.insert(old.into(), id(count, &old[..2]));
            }
        });
    }
    put_ids(&mut is, &ids);
    let orders = project.placements.values().filter(|(at, _)| *at == scene);
    let orders = orders.map(|(_, one)| &one.order);
    let after = orders.filter(|order| **order > placed.order).min();
    let one = Placement {
        order: between(Some(&placed.order), after)?,
        // It has a name of its own.
        label: None,
        ..is.to()?
    };
    let along = project.placements.iter().filter(|(_, (_, one))| {
        let parent = one.parent.as_ref();
        parent.is_some_and(|parent| parent.placement == old)
    });
    let along: Vec<PlacementId> = along.map(|(id, _)| *id).collect();
    let looking = looking_at(project, &[old]);

    work.create(Place::Placement(scene, new), &one)?;
    if let Some(mut motion) = motion {
        put_ids(&mut motion, &ids);
        work.create(Place::Motion(scene, new), &motion.to::<Motion>()?)?;
    }
    let at = Place::Shot(film, shot.id);
    if changes.iter().any(|(its, _)| *its) {
        let changes = changes.into_iter().map(|(its, mut one)| {
            if its {
                put_ids(&mut one, &ids);
            }
            one.to::<Override>()
        });
        let changes: Vec<Override> = changes.collect::<Result<_, _>>()?;
        work.set(at, &[Step::Field("changes")], &changes)?;
    }
    work.set(at, &[Step::Field("camera")], &new)?;
    for (what, all) in [("parent", along), ("target", looking)] {
        for id in all {
            work.left(id, what, "it stays with the camera of the other shots");
        }
    }
    Ok(ids)
}

fn create_from_view(work: &mut Work, args: CreateFromView) -> Done {
    let CreateFromView {
        id,
        new_entity: new,
        scene,
        name,
        view,
    } = args;
    if let Some((name, _)) = view.unknown.first_key_value() {
        return Err(Refusal::bad(format!("\"{name}\" is not known in \"view\"")));
    }
    if view.across.is_some() || view.cut.is_some() {
        let why = "a view with \"across\" is a plan, and no camera sees like that yet";
        return Err(Refusal::bad(why));
    }
    work.scene(scene)?;
    let body = Body::Camera(CameraBody {
        sensor: view.sensor,
        lens: Value::Fixed(view.lens),
        exposure: Exposure {
            brighter: Value::Fixed(view.brighter),
            ..Exposure::default()
        },
        ..CameraBody::default()
    });
    within(range::body(&body))?;
    let at = At {
        p: Value::Fixed(tidy(view.p)),
        q: Value::Fixed(Turn::Quat(placement::direction(view.q)?.0)),
        ..At::default()
    };
    entity::add(
        work,
        new,
        name.some()?,
        "camera".into(),
        "camera".into(),
        body,
    )?;
    placement::put(work, id, scene, new, at)
}
