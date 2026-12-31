//! What is pinned stays as it is, whatever anybody does.

use kino_document::{
    Body, Entity, EntityId, Is, Json, Place, Placement, PlacementId, Project, SceneId,
};
use kino_evaluate::{Kept, Through};
use kino_math::Time;

use crate::tests::World;
use crate::tests::random::{Dice, envelope, some_command};
use crate::tests::value::{every_field, world};
use crate::{Code, Envelope};

/// All of a record but whether it is pinned, what it is called and where it is in the list.
fn rest(project: &Project, at: Place) -> Option<Json> {
    let mut is = project.record(&at)?;
    if let Is::Object(fields) = &mut is.is {
        fields.retain(|(name, _)| !["pinned", "label", "order"].contains(&&**name));
    }
    Some(is)
}

fn list(ids: &[PlacementId]) -> String {
    let all: Vec<_> = ids.iter().map(|id| format!("\"{id}\"")).collect();
    format!("[{}]", all.join(","))
}

fn pin(world: &mut World, name: &str, ids: &[PlacementId]) -> Result<Vec<Place>, crate::Refusal> {
    let arg = if name == "placement.pinOthers" {
        "keep"
    } else {
        "placements"
    };
    world.run(name, &format!(r#"{{"{arg}":{}}}"#, list(ids)))
}

fn all(world: &World) -> Vec<PlacementId> {
    world.project.placements.keys().copied().collect()
}

fn pinned(world: &World) -> Vec<PlacementId> {
    let mut all = all(world);
    all.retain(|id| world.project.placements[id].1.pinned);
    all
}

#[test]
fn several_are_one_step_and_only_a_person_hears_how_to_let_them_go() {
    let mut world = World::new();
    let before = world.project.to_files();
    let these = all(&world);
    pin(&mut world, "placement.pin", &these).unwrap();
    assert_eq!((pinned(&world), world.steps()), (these.clone(), (1, 0)));
    // Once more changes nothing.
    assert_eq!(pin(&mut world, "placement.pin", &these).unwrap(), []);

    let id = these[1];
    let args = format!(r#"{{"placement":"{id}","p":[1,2,3]}}"#);
    for (by, fix) in [
        ("pe_me", "placement.unpin lets it go"),
        ("agent", "it stays like that until somebody lets it go"),
    ] {
        let text = format!(r#"{{"name":"placement.move","by":"{by}","args":{args}}}"#);
        let mut envelope = Envelope::read(&text).unwrap();
        let why = World::with(&world.project, &envelope);
        assert_eq!((why.code, why.at), (Code::Pinned, Some(id)));
        assert_eq!(why.fix.as_deref(), Some(fix));
        envelope.by = by.into();
        let same = world.history.run(&mut world.project, envelope).unwrap_err();
        assert_eq!((same.code, same.fix.as_deref()), (Code::Pinned, Some(fix)));
    }
    pin(&mut world, "placement.unpin", &these[..1]).unwrap();
    assert_eq!(pinned(&world), these[1..]);
    for _ in 0..world.steps().0 {
        world.run("history.undo", "{}").unwrap();
    }
    assert_eq!(world.project.to_files(), before);
}

impl World {
    /// Why this cannot be done, when nobody does it yet.
    fn with(project: &Project, envelope: &Envelope) -> crate::Refusal {
        let mut project = project.clone();
        let seen = crate::History::with(&mut project, envelope, |_, _| ());
        seen.unwrap_err()
    }
}

/// Ten thousand things, some of them pinned before, with cameras, lights and sounds in between.
#[test]
fn all_others_are_pinned_at_once() {
    let mut world = World::new();
    let scene = *world.project.scenes.keys().next().unwrap();
    let mut dice = Dice(58);
    let kinds = [
        ("shape", "prop", true),
        ("shape", "person", true),
        ("shape", "sound", false),
        ("camera", "camera", false),
        ("light", "light", false),
    ];
    let kinds = kinds.map(|(kind, category, goes)| {
        let id = EntityId::parse(dice.id("en").trim_matches('"')).unwrap();
        let body = Json::read("{}", 1).unwrap();
        let entity = Entity {
            id,
            category: category.into(),
            ..Entity::made_of(kind, Body::of(kind, body).unwrap())
        };
        world.project.entities.insert(id, entity);
        (id, goes)
    });
    let (mut goes, mut stays, mut were) = (Vec::new(), Vec::new(), Vec::new());
    for n in 0..10_000 {
        let id = PlacementId::parse(dice.id("pl").trim_matches('"')).unwrap();
        let (entity, is_thing) = kinds[n % kinds.len()];
        let is = dice.below(10) == 0;
        let one = Placement {
            id,
            entity,
            pinned: is,
            ..Placement::default()
        };
        world.project.placements.insert(id, (scene, one));
        match (is, is_thing) {
            (true, _) => were.push(id),
            (_, true) => goes.push(id),
            _ => stays.push(id),
        }
    }
    let keep = goes.pop().unwrap();
    stays.push(keep);
    let before = world.project.to_files();
    let changed = pin(&mut world, "placement.pinOthers", &[keep]).unwrap();
    assert_eq!(world.steps(), (1, 0));
    let is = |id: &PlacementId| world.project.placements[id].1.pinned;
    assert!(goes.iter().chain(&were).all(is) && !stays.iter().any(is));
    // What letting go of the new ones needs.
    let place = |id: &PlacementId| changed.contains(&Place::Placement(scene, *id));
    assert!(goes.iter().step_by(97).all(place) && !were.iter().step_by(97).any(place));
    world.run("history.undo", "{}").unwrap();
    assert_eq!(world.project.to_files(), before);
}

#[test]
fn what_stays_free_is_said_and_stands_in_one_scene() {
    let mut world = world(&every_field());
    assert_eq!(
        pin(&mut world, "placement.pinOthers", &[])
            .unwrap_err()
            .code,
        Code::BadValue
    );
    let scene = |id: &PlacementId| world.project.placements[id].0;
    let ids = all(&world);
    let other = ids.iter().find(|id| scene(id) != scene(&ids[0]));
    if let Some(other) = other {
        let two = [ids[0], *other];
        let why = pin(&mut world, "placement.pinOthers", &two).unwrap_err();
        assert_eq!(why.code, Code::BadValue);
    }
}

/// What a shot alone changes counts too, and only when it is about this one.
#[test]
fn it_is_not_changed_in_one_shot_either() {
    let mut world = World::new();
    let ids = all(&world);
    let shot = *world.project.shots.keys().next().unwrap();
    pin(&mut world, "placement.pin", &ids[..1]).unwrap();
    let change = |id: PlacementId, n: u32| {
        format!(
            r#"{{"of":"{shot}","path":["changes"],"to":[{{"id":"ch_01kdvdna0te00800000000000{n}","on":{{"placement":"{id}"}},"field":"at.p","value":[0,{n},0]}}]}}"#
        )
    };
    let why = world.run("value.set", &change(ids[0], 1)).unwrap_err();
    assert_eq!((why.code, why.at), (Code::Pinned, Some(ids[0])));
    world.run("value.set", &change(ids[1], 1)).unwrap();
    pin(&mut world, "placement.pin", &ids[1..2]).unwrap();
    let why = world.run("value.set", &change(ids[1], 2)).unwrap_err();
    assert_eq!((why.code, why.at), (Code::Pinned, Some(ids[1])));
    // The shot itself can still go, or be another one more.
    world
        .run("shot.delete", &format!(r#"{{"shot":"{shot}"}}"#))
        .unwrap();
}

/// Whoever deletes what it is wants it gone everywhere.
#[test]
fn it_goes_away_with_what_it_is() {
    let mut world = World::new();
    let ids = all(&world);
    pin(&mut world, "placement.pin", &ids).unwrap();
    let (_, one) = &world.project.placements[&ids[1]];
    let entity = one.entity;
    let why = world.run(
        "placement.delete",
        &format!(r#"{{"placement":"{}"}}"#, ids[1]),
    );
    let why = why.unwrap_err();
    let name = world.project.entities[&entity].name.clone();
    let says = format!("\"{name}\" ({}) is pinned", ids[1]);
    assert_eq!((why.code, why.say), (Code::Pinned, says));
    world
        .run("entity.delete", &format!(r#"{{"entity":"{entity}"}}"#))
        .unwrap();
    assert!(!world.project.placements.contains_key(&ids[1]));
}

/// Everything is pinned, and then anything is done, with some_command for all commands there are.
#[test]
fn no_command_changes_what_is_pinned() {
    let parts = (0..4).map(|part: u64| {
        std::thread::spawn(move || {
            let (mut dice, mut refused) = (Dice(580 + part), 0);
            for round in 0..5 {
                let mut world = if round % 2 == 0 {
                    world(&every_field())
                } else {
                    World::new()
                };
                let these = all(&world);
                pin(&mut world, "placement.pin", &these).unwrap();
                let at = |id: &PlacementId, scene: SceneId| {
                    [Place::Placement(scene, *id), Place::Motion(scene, *id)]
                };
                let is = these.iter().map(|id| {
                    let (scene, one) = &world.project.placements[id];
                    let at = at(id, *scene);
                    (at, one.entity, at.map(|at| rest(&world.project, at)))
                });
                let is: Vec<_> = is.collect();
                for _ in 0..2_000 {
                    let Some((name, args)) = some_command(&world.project, &mut dice) else {
                        continue;
                    };
                    // Then it is free, and it can be anywhere after that.
                    if args.contains("unpin")
                        || name == "placement.unpin"
                        || args.contains("pinned")
                    {
                        continue;
                    }
                    let text = envelope(&world.project, name, &args);
                    let envelope = Envelope::read(&text).unwrap();
                    let said = world.history.run(&mut world.project, envelope);
                    refused += usize::from(said.is_err_and(|why| why.code == Code::Pinned));
                    for (at, entity, was) in &is {
                        if world.project.entities.contains_key(entity) {
                            let now = at.map(|at| rest(&world.project, at));
                            assert!(now == *was, "{text}");
                        }
                    }
                }
            }
            refused
        })
    });
    let parts: Vec<_> = parts.collect();
    let refused: usize = parts.into_iter().map(|part| part.join().unwrap()).sum();
    assert!(refused > 1_000, "{refused}");
}

#[test]
fn what_moves_goes_on_doing_so() {
    let mut world = World::new();
    let ids = all(&world);
    let scenes: Vec<SceneId> = world.project.scenes.keys().copied().collect();
    let seen = |project: &Project| {
        let mut kept = Kept::default();
        let frames = (0..240).flat_map(|n| scenes.iter().map(move |scene| (*scene, n)));
        let frames = frames.map(|(scene, n)| {
            let t = Time::from_flicks(n * 29_400_000);
            format!(
                "{:?}",
                kept.evaluate_in_shot(project, None, (scene, t), Through::Camera(None))
            )
        });
        frames.collect::<Vec<_>>()
    };
    let before = seen(&world.project);
    pin(&mut world, "placement.pin", &ids).unwrap();
    assert!(seen(&world.project) == before);
}
