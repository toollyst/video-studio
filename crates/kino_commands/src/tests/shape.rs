//! Shapes that are only numbers, and points.

use kino_document::{Body, EntityId, Field, Is, Json, Place};

use crate::tests::World;
use crate::tests::value::line;

const NEW: &str = "en_00000000000000000000000077";

/// A world with one more entity.
fn with(kind: &str, body: &str) -> World {
    let mut world = World::new();
    let args = format!(r#"{{"id":"{NEW}","name":"New","kind":"{kind}"{body}}}"#);
    world.run("entity.create", &args).unwrap();
    world
}

fn body_of(world: &World) -> &Body {
    let entity = &world.project.entities[&EntityId::parse(NEW).unwrap()];
    &entity.main().unwrap().body
}

fn change(world: &mut World, body: &str) -> Result<Vec<Place>, crate::Refusal> {
    let args = format!(r#"{{"entity":"{NEW}","body":{body}}}"#);
    world.run("entity.setBody", &args)
}

#[test]
fn those_that_stand_begin_on_their_floor_and_stay_as_they_were() {
    for shape in Body::SHAPES {
        let old = ["box", "ball", "plane"].contains(&shape);
        let mut world = with("shape", &format!(r#","body":{{"shape":"{shape}"}}"#));
        let origin = if old { "middle" } else { "floor" };
        assert_eq!(body_of(&world).origin(), Some(origin), "{shape}");
        // Another shape has its own measures, and its origin is where it was.
        for other in Body::SHAPES {
            change(&mut world, &format!(r#"{{"shape":"{other}"}}"#)).unwrap();
            assert_eq!(body_of(&world).origin(), Some(origin), "{shape} {other}");
            let is = body_of(&world).write();
            assert_eq!(is.get("shape").unwrap().is.text(), Some(other));
        }
        for origin in Body::ORIGINS {
            let body = format!(r#","body":{{"shape":"{shape}","origin":"{origin}"}}"#);
            assert_eq!(body_of(&with("shape", &body)).origin(), Some(origin));
        }
    }
    let mut world = with(
        "shape",
        r#","body":{"shape":"stairs","params":{"steps":9}}"#,
    );
    let before = world.project.clone();
    change(&mut world, r#"{"shape":"ramp"}"#).unwrap();
    assert!(!line(&body_of(&world).write()).contains("steps"));
    world.run("history.undo", "{}").unwrap();
    assert!(world.project == before);
}

#[test]
fn a_point_is_made_without_saying_anything_about_it() {
    let mut world = with("point", "");
    let is = &world.project.entities[&EntityId::parse(NEW).unwrap()];
    assert_eq!((is.kind(), &*is.category), ("point", "point"));
    assert_eq!(
        (body_of(&world).origin(), line(&body_of(&world).write())),
        (None, "{}".into())
    );
    let color = r#""color":{"space":"srgb","v":[0,0.5,1]}"#;
    change(&mut world, &format!(r#"{{"form":"ball",{color}}}"#)).unwrap();
    let written = line(&body_of(&world).write());
    assert_eq!(written, format!(r#"{{"form":"ball",{color}}}"#));
    for (body, say) in [
        (r#"{"form":"star"}"#, "\"form\" cannot be \"star\""),
        (r#"{"shape":"box"}"#, "\"shape\" is not known in this body"),
        (r#"{"color":{"space":"srgb","v":[2,0,0]}}"#, "\"color\" "),
    ] {
        let before = world.project.clone();
        let refusal = change(&mut world, body).unwrap_err();
        assert!(refusal.say.contains(say), "{refusal:?}");
        assert!(world.project == before);
    }
    let material = format!(r#"{{"entity":"{NEW}","values":{{"base_weight":1}}}}"#);
    assert!(world.run("entity.setMaterial", &material).is_err());
}

#[test]
fn a_measure_that_cannot_be_is_refused_with_what_can() {
    for shape in Body::SHAPES {
        let mut world = with("shape", &format!(r#","body":{{"shape":"{shape}"}}"#));
        let before = world.project.clone();
        let body = body_of(&world).clone();
        let mut refused = |path: &str, value: &str| {
            let name = path.rsplit('.').next().unwrap();
            let params = format!(r#"{{"params":{{"{name}":{value}}}}}"#);
            Json::read(&params, 1).unwrap();
            let refusal = change(&mut world, &params).expect_err(&params);
            assert!(world.project == before, "{params}");
            assert!(refusal.say.contains(name), "{params} {refusal:?}");
            refusal
                .fix
                .unwrap_or_else(|| panic!("{params} has no advice"))
        };
        for (path, length) in body.lengths().into_iter().flatten() {
            let many = length.fixed().unwrap().len();
            let all = |x: &str| match many {
                1 => x.to_string(),
                _ => format!("[{}]", vec![x; many].join(",")),
            };
            refused(path, &all("-1"));
            if !["params.round", "params.length"].contains(&path) {
                refused(path, &all("0"));
            }
        }
        for (path, _, [least, most]) in body.counts().into_iter().flatten() {
            let (below, above) = ((least - 1).to_string(), (most + 1).to_string());
            for value in ["0", "-1", &below, &above, "1000000", "1.5"] {
                let fix = refused(path, value);
                let range = format!("from {least} to {most}");
                assert!(fix.ends_with(&range), "{path} {value}: {fix}");
            }
        }
    }
    // Rounder than it can be is as round as it can be.
    let mut world = with("shape", r#","body":{"shape":"box"}"#);
    change(&mut world, r#"{"params":{"round":5}}"#).unwrap();
    assert!(matches!(body_of(&world).write().is, Is::Object(_)));
}
