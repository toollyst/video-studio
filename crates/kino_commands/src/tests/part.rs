//! An entity is empty, and whatever it is made of is put into it.

use kino_document::{Body, Entity, EntityId, Field, Turn};
use kino_math::{AxisOrder, Time};

use crate::tests::World;
use crate::tests::value::line;
use crate::*;

const NEW: &str = "en_00000000000000000000000077";

fn id() -> EntityId {
    EntityId::parse(NEW).unwrap()
}

fn of(world: &World) -> &Entity {
    &world.project.entities[&id()]
}

/// A world with one more entity, in which there is nothing.
fn empty(category: &str) -> World {
    let mut world = World::new();
    let args = format!(r#"{{"id":"{NEW}","name":"New","category":"{category}"}}"#);
    world.run("entity.create", &args).unwrap();
    world
}

fn attach(world: &mut World, args: &str) -> Result<(), Refusal> {
    let args = format!(r#"{{"entity":"{NEW}",{args}}}"#);
    world.run("entity.attach", &args).map(|_| ())
}

fn names(world: &World) -> Vec<&str> {
    of(world).parts.keys().map(String::as_str).collect()
}

#[test]
fn nothing_can_be_made_that_cannot_be_put_into_an_empty_one() {
    let all = bodies();
    assert_eq!(all.len(), Body::SHAPES.len() + Body::LIGHTS.len() + 2);
    for (kind, shape, body) in all {
        let shape = shape.map_or(String::new(), |shape| format!(r#""shape":"{shape}""#));
        let is = format!(r#""kind":"{kind}","body":{{{shape}}}"#);
        let mut whole = World::new();
        let args = format!(r#"{{"id":"{NEW}","name":"New",{is},"category":"prop"}}"#);
        whole.run("entity.create", &args).unwrap();
        let mut built = empty("prop");
        assert!(of(&built).parts.is_empty() && of(&built).kind() == Entity::EMPTY);
        attach(&mut built, &is).unwrap();
        assert!(built.project.to_files() == whole.project.to_files(), "{is}");
        assert_eq!(of(&built).main().unwrap().body, body, "{is}");
        // Of each one can say how it is, and which part of that keys can change.
        assert!(kind == "point" || body.values().iter().any(|(.., keys)| *keys));
    }
}

#[test]
fn what_is_put_in_has_a_name_a_place_and_a_way_that_it_looks() {
    let mut world = empty("prop");
    let before = world.project.clone();
    attach(&mut world, r#""kind":"shape","body":{"shape":"ball"}"#).unwrap();
    let front = r#"{"entity":"en_00000000000000000000000077","path":["forward"],"to":[1,0,0]}"#;
    let front = front.replace("\"entity\"", "\"of\"");
    world.run("value.set", &front).unwrap();
    for body in ["cylinder", "box", "box"] {
        let args = format!(r#""kind":"shape","body":{{"shape":"{body}"}}"#);
        attach(&mut world, &args).unwrap();
    }
    attach(
        &mut world,
        r#""kind":"light","body":{"shape":"spot"},"p":[0,2,0]"#,
    )
    .unwrap();
    attach(
        &mut world,
        r#""kind":"camera","part":"eye","name":"The eye","q":[0,3,0,4],"parent":"light""#,
    )
    .unwrap();
    let all = ["eye", "light", "main", "shape", "shape2", "shape3"];
    assert_eq!(names(&world), all);
    let parts = &of(&world).parts;
    let looks = |name: &str| parts[name].material.as_str();
    assert_eq!(
        [looks("main"), looks("shape"), looks("shape2")],
        ["main", "shape", "shape2"]
    );
    assert_eq!(parts["light"].at.p, [0.0, 2.0, 0.0]);
    let turned = kino_math::Quat(parts["light"].at.q.q()).turn([0.0, 0.0, -1.0]);
    assert!((turned[0] - 1.0).abs() < 1e-12, "{turned:?}");
    assert_eq!(parts["eye"].at.q.q(), [0.0, 0.6, 0.0, 0.8]);
    assert_eq!(
        (&*parts["eye"].name, parts["eye"].parent.as_deref()),
        ("The eye", Some("light"))
    );
    // The entity still looks where it did, and is called what it was first.
    assert_eq!(
        (of(&world).forward, of(&world).kind()),
        ([1.0, 0.0, 0.0], "shape")
    );
    for _ in 0..7 {
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == before.to_files());
}

#[test]
fn angles_are_kept_as_somebody_gave_them() {
    let mut world = empty("prop");
    attach(
        &mut world,
        r#""kind":"shape","body":{"shape":"box"},"e":[100,0,20]"#,
    )
    .unwrap();
    attach(
        &mut world,
        r#""kind":"point","part":"tip","parent":"main","p":[0,1,0]"#,
    )
    .unwrap();
    let mut set = |more: &str| {
        let args = format!(r#"{{"entity":"{NEW}","part":"main",{more}}}"#);
        world.run("entity.setPart", &args).map_err(|no| no.say)?;
        Ok::<_, String>(of(&world).parts["main"].at.q)
    };
    let usual = AxisOrder::default();
    assert_eq!(
        set(r#""name":"Lid""#),
        Ok(Turn::Angles([100.0, 0.0, 20.0], usual))
    );
    let other = AxisOrder::named("XYZ").unwrap();
    let is = set(r#""e":[400,0,0],"order":"XYZ""#);
    assert_eq!(is, Ok(Turn::Angles([400.0, 0.0, 0.0], other)));
    assert_eq!(
        set(r#""e":[90,0,0]"#),
        Ok(Turn::Angles([90.0, 0.0, 0.0], other))
    );
    // A direction is written the way it was before.
    let Ok(Turn::Angles(e, order)) = set(r#""q":[0,0.6,0,0.8]"#) else {
        panic!("it is no longer written in degrees")
    };
    assert!((e[1] - 73.739_795).abs() < 1e-5 && order == other, "{e:?}");
    for wrong in [
        r#""e":[0,0,0],"q":[0,0,0,1]"#,
        r#""order":"XYZ""#,
        r#""q":[0,0,0,1],"order":"XYZ""#,
    ] {
        assert!(set(wrong).unwrap_err().contains("either"), "{wrong}");
    }
    assert!(set(r#""e":[0,2e6,0]"#).unwrap_err().contains("million"));
    // What went along with it is still where it was.
    set(r#""e":[90,0,0]"#).unwrap();
    let args = format!(r#"{{"entity":"{NEW}","part":"main"}}"#);
    world.run("entity.detach", &args).unwrap();
    let p = of(&world).parts["tip"].at.p;
    assert!((p[2] - 1.0).abs() < 1e-12 && p[1].abs() < 1e-12, "{p:?}");
}

#[test]
fn what_cannot_be_is_refused_and_says_what_can() {
    let mut world = empty("prop");
    attach(&mut world, r#""kind":"shape","body":{"shape":"ball"}"#).unwrap();
    attach(&mut world, r#""kind":"light","parent":"main""#).unwrap();
    attach(
        &mut world,
        r#""kind":"point","part":"under","parent":"light""#,
    )
    .unwrap();
    let before = world.project.clone();
    for (name, args, say) in [
        ("attach", r#""kind":"shape""#, "body"),
        ("attach", r#""kind":"point","part":"main""#, "already"),
        (
            "attach",
            r#""kind":"point","part":"a.b""#,
            "cannot be called",
        ),
        ("attach", r#""kind":"point","part":"""#, "cannot be called"),
        (
            "attach",
            r#""kind":"point","parent":"none""#,
            "no part \"none\"",
        ),
        ("attach", r#""kind":"point","q":[0,0,0,0]"#, "direction"),
        ("attach", r#""kind":"point","s":[0,1,1]"#, "cannot be 0"),
        ("setPart", r#""part":"main","s":[1,0,1]"#, "cannot be 0"),
        (
            "attach",
            r#""kind":"light","body":{"shape":"box"}"#,
            "shape",
        ),
        ("detach", r#""part":"none""#, "no part \"none\""),
        ("setPart", r#""name":"x","part":"none""#, "no part \"none\""),
        (
            "setPart",
            r#""part":"main","parent":"under""#,
            "lies in itself",
        ),
        (
            "setPart",
            r#""part":"main","parent":"main""#,
            "lies in itself",
        ),
        ("setBody", r#""part":"none","body":{}"#, "no part \"none\""),
        ("setBody", r#""part":"light","body":{"lens":50}"#, "lens"),
        (
            "setMaterial",
            r#""slot":"light","values":{"base_weight":1}"#,
            "light",
        ),
    ] {
        let args = format!(r#"{{"entity":"{NEW}",{args}}}"#);
        let refusal = world
            .run(&format!("entity.{name}"), &args)
            .expect_err(&args);
        assert!(refusal.say.contains(say), "{args} {refusal:?}");
        assert!(world.project == before, "{args}");
    }
    // Nobody has to say which one when it is clear.
    let mut world = empty("light");
    let args = format!(r#"{{"entity":"{NEW}","body":{{}}}}"#);
    let refusal = world.run("entity.setBody", &args).unwrap_err();
    assert!(refusal.say.contains("is empty"), "{refusal:?}");
    attach(&mut world, r#""kind":"light","part":"glow""#).unwrap();
    let args = format!(r#"{{"entity":"{NEW}","body":{{"params":{{"power":5}}}}}}"#);
    world.run("entity.setBody", &args).unwrap();
    assert!(line(&of(&world).parts["glow"].body.write()).contains("5"));
    attach(&mut world, r#""kind":"point","part":"tip""#).unwrap();
    let refusal = world.run("entity.setBody", &args).unwrap_err();
    assert!(refusal.say.contains("more than one"), "{refusal:?}");
    assert_eq!(refusal.fix.unwrap(), "its parts are glow, tip");
}

#[test]
fn what_goes_along_with_something_stays_where_it_is_when_that_is_gone() {
    let mut world = empty("prop");
    for args in [
        r#""kind":"shape","body":{"shape":"box"}"#,
        r#""kind":"shape","part":"arm","body":{"shape":"box"},"p":[1,2,3],"q":[0,1,0,0],"s":[2,2,2],"parent":"main""#,
        r#""kind":"shape","part":"hand","body":{"shape":"ball"},"p":[0,0,1],"parent":"arm""#,
        r#""kind":"light","part":"lamp","body":{"shape":"point"},"p":[0,1,0],"parent":"hand""#,
    ] {
        attach(&mut world, args).unwrap();
    }
    let args = format!(
        r#"{{"id":"pl_00000000000000000000000077","entity":"{NEW}","scene":"sc_01kdvdna02e008000000000002","p":[5,0,0]}}"#
    );
    world.run("placement.drop", &args).unwrap();
    let scene = *world.project.scenes.keys().next().unwrap();
    let see = |world: &World| {
        let all = kino_evaluate::evaluate_scene(&world.project, scene, None, Time::default());
        let balls = all.moment.all().map(|thing| thing.place.at);
        (all.moment.lights.clone(), balls.collect::<Vec<_>>())
    };
    let before = see(&world);
    let files = world.project.to_files();
    let args = format!(r#"{{"entity":"{NEW}","part":"arm"}}"#);
    world.run("entity.detach", &args).unwrap();
    assert_eq!(names(&world), ["hand", "lamp", "main"]);
    let parts = &of(&world).parts;
    assert_eq!(parts["hand"].parent.as_deref(), Some("main"));
    assert_eq!(parts["hand"].at.s, [2.0; 3]);
    let now = see(&world);
    assert_eq!(now.0, before.0);
    assert_eq!(now.1.len() + 1, before.1.len());
    assert!(
        now.1.iter().all(|at| before.1.contains(at)),
        "{now:?} {before:?}"
    );
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == files);

    // What is off is not there, and neither is what goes along with it.
    let args = format!(r#"{{"entity":"{NEW}","part":"arm","on":false}}"#);
    world.run("entity.setPart", &args).unwrap();
    let now = see(&world);
    assert_eq!(
        (now.0.len() + 1, now.1.len() + 2),
        (before.0.len(), before.1.len())
    );
    // And a part can be taken from what it went along with.
    let args = format!(r#"{{"entity":"{NEW}","part":"hand","parent":null,"p":[0,9,0]}}"#);
    world.run("entity.setPart", &args).unwrap();
    assert_eq!(of(&world).parts["hand"].parent, None);
    assert_eq!(see(&world).0.len(), before.0.len());
}
