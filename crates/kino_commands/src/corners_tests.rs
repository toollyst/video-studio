//! How dark corners are, and when.

use kino_document::SceneId;
use kino_evaluate::corners_at;
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::tests::World;

fn scene(world: &World) -> SceneId {
    *world.project.scenes.keys().next().unwrap()
}

fn run(world: &mut World, name: &str, args: &str) -> Result<(), String> {
    let args = format!(r#"{{"scene":"{}"{args}}}"#, scene(world));
    let done = world.run(name, &args);
    done.map(|_| ()).map_err(|refusal| refusal.say)
}

fn is(world: &World, seconds: i64) -> [f64; 2] {
    let time = Time::from_flicks(seconds * FLICKS_PER_SECOND);
    let is = corners_at(world.project.scenes.get(&scene(world)), time);
    [is.reach, is.amount]
}

#[test]
fn corners_are_as_dark_as_somebody_says_and_when() {
    let mut world = World::new();
    let before = world.project.to_files();
    assert_eq!(is(&world, 0), [0.5, 1.0]);
    run(&mut world, "scene.setCorners", r#","reach":2"#).unwrap();
    assert_eq!(is(&world, 0), [2.0, 1.0]);
    let set = "scene.setCorners";
    for (t, amount) in [(1, 0.0), (3, 2.0)] {
        let t = t * FLICKS_PER_SECOND;
        run(&mut world, set, &format!(r#","amount":{amount},"t":{t}"#)).unwrap();
    }
    assert_eq!(
        [1, 2, 5].map(|t| is(&world, t)),
        [[2.0, 0.0], [2.0, 1.0], [2.0, 2.0]]
    );
    // A moment needs a number, and only what was said for one can go.
    assert!(run(&mut world, set, r#","t":0"#).is_err());
    let reset = "scene.resetCorners";
    let never = format!(r#","t":{}"#, 2 * FLICKS_PER_SECOND);
    assert!(run(&mut world, reset, &never).is_err());
    let t = format!(r#","t":{}"#, 3 * FLICKS_PER_SECOND);
    run(&mut world, reset, &t).unwrap();
    assert_eq!(is(&world, 9), [2.0, 0.0]);
    run(&mut world, reset, "").unwrap();
    assert!(world.project.to_files() == before);
}
