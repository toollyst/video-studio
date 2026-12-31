//! What a scene shows and in which order and by which names, without moving anything.

use kino_document::PlacementId;

use crate::Code;
use crate::tests::World;
use crate::tests::random::Dice;

/// All of the only scene in the order of its list.
fn row(world: &World) -> Vec<PlacementId> {
    let mut all: Vec<_> = world.project.placements.iter().collect();
    all.sort_by(|a, b| (&a.1.1.order, a.0).cmp(&(&b.1.1.order, b.0)));
    all.into_iter().map(|(id, _)| *id).collect()
}

fn put(world: &mut World, id: PlacementId, after: Option<PlacementId>) {
    let after = after.map_or("null".into(), |id| format!("\"{id}\""));
    let args = format!(r#"{{"placement":"{id}","after":{after}}}"#);
    world.run("placement.reorder", &args).unwrap();
}

/// Five hundred times something goes somewhere, and the list is what a list would be. Whatever is
/// pinned goes too, and does not hold up others.
#[test]
fn everything_goes_where_it_is_put_in_the_list() {
    let mut world = World::new();
    let mut dice = Dice(60);
    let ids: Vec<String> = row(&world).iter().map(|id| format!("\"{id}\"")).collect();
    let pin = format!(r#"{{"placements":[{}]}}"#, ids[..2].join(","));
    world.run("placement.pin", &pin).unwrap();
    let mut wanted = row(&world);
    for _ in 0..500 {
        let id = wanted[dice.below(wanted.len())];
        wanted.retain(|one| *one != id);
        let at = dice.below(wanted.len() + 1);
        put(&mut world, id, at.checked_sub(1).map(|at| wanted[at]));
        wanted.insert(at, id);
        assert_eq!(row(&world), wanted);
    }
    // Where it is already is no step.
    let steps = world.steps();
    put(&mut world, wanted[1], Some(wanted[0]));
    assert_eq!(world.steps(), steps);
    let args = format!(r#"{{"placement":"{0}","after":"{0}"}}"#, wanted[1]);
    let refused = world.run("placement.reorder", &args).unwrap_err();
    assert_eq!(refused.code, Code::BadValue);
}

#[test]
fn a_name_of_its_own_comes_and_goes() {
    let mut world = World::new();
    let id = row(&world)[1];
    let label = |world: &World| world.project.placements[&id].1.label.clone();
    let call = |world: &mut World, name: &str| {
        let args = format!(r#"{{"placement":"{id}","label":"{name}"}}"#);
        world.run("placement.setLabel", &args).unwrap();
    };
    call(&mut world, "  The red one ");
    assert_eq!(label(&world).as_deref(), Some("The red one"));
    // With nothing in it, it is called like what it is made of.
    call(&mut world, " ");
    assert_eq!(label(&world), None);
    world.run("history.undo", "{}").unwrap();
    assert_eq!(label(&world).as_deref(), Some("The red one"));
}

#[test]
fn several_are_hidden_in_one_step_but_nothing_that_is_pinned() {
    let mut world = World::new();
    let [a, b] = [row(&world)[1], row(&world)[2]];
    let args = |to: bool| format!(r#"{{"placements":["{a}","{b}"],"picture":{to}}}"#);
    let seen = |world: &World| [a, b].map(|id| world.project.placements[&id].1.show.picture);
    let before = world.project.to_files();
    world.run("placement.setShow", &args(false)).unwrap();
    assert_eq!((seen(&world), world.steps()), ([false; 2], (1, 0)));
    world.run("placement.setShow", &args(true)).unwrap();
    // A file says nothing about what is as usual.
    assert_eq!(
        (seen(&world), world.project.to_files()),
        ([true; 2], before.clone())
    );
    // Whether they throw a shadow is asked for alone, and at least one of the two has to be.
    let on = format!(r#"{{"placements":["{b}"],"shadow":true}}"#);
    world.run("placement.setShow", &on).unwrap();
    let show = &world.project.placements[&b].1.show;
    assert!(show.picture && show.shadow);
    world
        .run("placement.setShow", &on.replace("true", "false"))
        .unwrap();
    assert_eq!(world.project.to_files(), before);
    let nothing = format!(r#"{{"placements":["{b}"]}}"#);
    let refused = world.run("placement.setShow", &nothing).unwrap_err();
    assert_eq!(refused.code, Code::BadValue);
    let pin = format!(r#"{{"placements":["{b}"]}}"#);
    world.run("placement.pin", &pin).unwrap();
    let refused = world.run("placement.setShow", &args(false)).unwrap_err();
    assert_eq!(refused.code, Code::Pinned);
    assert_eq!(seen(&world), [true; 2]);
}
