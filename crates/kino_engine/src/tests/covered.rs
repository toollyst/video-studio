//! What is said of a layer whose values are covered, or that says nothing, or only adds.

use kino_document::{Is, Json};
use kino_math::{FLICKS_PER_SECOND, Time, add, length, subtract};

use crate::answer::line;
use crate::tests::here::{BOX, World};

const SECOND: i64 = FLICKS_PER_SECOND;
const CAMERA: usize = 3;
const LOW: &str = "ly_00000000000000000000000000";
const HIGH: &str = "ly_00000000000000000000000002";

/// A path in the lower layer, with what `with` says of the layer above it.
fn two(number: usize, with: &str) -> World {
    let mut world = World::new();
    world.path(
        number,
        &[(Some(0), [0.0; 3]), (Some(4 * SECOND), [4.0, 0.0, 0.0])],
    );
    let of = format!(r#""placement":"{}""#, world.id(number));
    done(
        &mut world,
        "layer.add",
        &format!(r#"{of},"layer":"{HIGH}",{with}"#),
    );
    world
}

fn done(world: &mut World, name: &str, args: &str) {
    let said = world.run(name, &format!("{{{args}}}"));
    assert!(
        said.get("changed").is_some(),
        "{name} {args}: {}",
        line(&said)
    );
}

fn text(of: &Json, name: &str) -> Option<String> {
    of.get(name).unwrap().is.text().map(Into::into)
}

fn list(of: &Json, name: &str) -> Vec<Json> {
    match of.get(name).map(|all| &all.is) {
        Some(Is::List(all)) => all.clone(),
        _ => panic!("{}", line(of)),
    }
}

#[test]
fn the_levels_are_those_of_the_layer_that_is_meant() {
    let mut world = two(CAMERA, r#""mode":"over""#);
    let camera = world.id(CAMERA);
    let arm = |world: &mut World, layer: &str, meters: i32| {
        let ids = r#""take":"tk_00000000000000000000000000""#;
        let args = format!(
            r#""placement":"{camera}","into":"{layer}","layer":"{layer}",{ids},"level":"arm","kind":"arm","values":{{"length":{meters}}}"#
        );
        done(world, "camera.setRig", &args);
    };
    let explain = |world: &mut World, into: &str| {
        let args = format!(r#"{{"placement":"{camera}","t":{SECOND}{into}}}"#);
        let said = world.ask("camera.explain", &args);
        let arm = list(&said, "levels").remove(1);
        let long = list(&arm, "spans").first().map(|span| {
            let values = span.get("values").unwrap();
            values.get("length").unwrap().clone().to::<f64>().unwrap()
        });
        let counts = arm.get("counts").unwrap().is == Is::Bool(true);
        (text(&said, "layer"), text(&said, "decides"), long, counts)
    };
    let into = |layer: &str| format!(r#","into":"{layer}""#);
    let [low, high] = [LOW, HIGH].map(|layer| Some(layer.to_string()));

    arm(&mut world, LOW, 1);
    // The one above says nothing about it, so it is not what is seen.
    let said = explain(&mut world, &into(HIGH));
    assert_eq!(said, (high.clone(), low.clone(), None, false));
    arm(&mut world, HIGH, 3);
    for meters in [1, 2] {
        arm(&mut world, LOW, meters);
        let said = explain(&mut world, &into(LOW));
        let is = Some(f64::from(meters));
        assert_eq!(said, (low.clone(), high.clone(), is, false));
        for meant in [String::new(), into(HIGH)] {
            let said = explain(&mut world, &meant);
            assert_eq!(said, (high.clone(), high.clone(), Some(3.0), true));
        }
    }
}

#[test]
fn who_decides_which_way_it_looks_is_said() {
    let mut world = two(BOX, r#""mode":"add""#);
    let id = world.id(BOX);
    let facing = |world: &mut World, into: &str| {
        let args = format!(r#"{{"placement":"{id}","t":{SECOND},"into":"{into}"}}"#);
        let said = world.ask("motion.facing", &args);
        let [kind, decides, covers] =
            ["kind", "decides", "coveredBy"].map(|name| text(&said, name));
        (kind.unwrap(), decides, covers)
    };
    let [low, high] = [LOW, HIGH].map(|layer| Some(layer.to_string()));
    assert_eq!(
        facing(&mut world, HIGH),
        ("stand".into(), low.clone(), None)
    );
    assert_eq!(facing(&mut world, LOW), ("along".into(), low, None));

    let args = format!(r#""placement":"{id}","layer":"{HIGH}","mode":"over""#);
    done(&mut world, "layer.convert", &args);
    let camera = world.id(CAMERA);
    let args = format!(
        r#""placement":"{id}","into":"{HIGH}","kind":"at","target":"{camera}","take":"tk_00000000000000000000000009","layer":"ly_00000000000000000000000009""#
    );
    done(&mut world, "motion.setFacing", &args);
    assert_eq!(
        facing(&mut world, LOW),
        ("along".into(), high.clone(), high.clone())
    );
    assert_eq!(facing(&mut world, HIGH), ("at".into(), high, None));
}

/// The points of a layer that adds are where the thing is then, and go as far as a hand does.
#[test]
fn the_points_of_a_layer_that_adds_are_where_it_is() {
    let mut world = two(BOX, r#""mode":"add""#);
    let id = world.id(BOX);
    for (n, p) in [(0, [0.0; 3]), (1, [1.0, 2.0, 0.0]), (2, [2.0, 0.0, 1.0])] {
        let args = format!(
            r#""placement":"{id}","into":"{HIGH}","t":{},"p":{p:?},"point":"pt_1000000000000000000000000{n}","start":"pt_2000000000000000000000000{n}""#,
            n * SECOND
        );
        done(&mut world, "motion.setPointAt", &args);
    }
    let args = format!(r#""placement":"{id}","layer":"{HIGH}","weight":0.5"#);
    done(&mut world, "layer.set", &args);
    let middles = |world: &mut World| {
        let args = format!(r#"{{"placements":["{id}"],"into":"{HIGH}"}}"#);
        let said = world.ask("motion.path", &args);
        let points = list(&list(&said, "paths")[0], "points");
        let read = |point: &Json| {
            let t: i64 = point.get("t").unwrap().clone().to().unwrap();
            let middle: [f64; 3] = point.get("middle").unwrap().clone().to().unwrap();
            (Time::from_flicks(t), middle)
        };
        points.iter().map(read).collect::<Vec<_>>()
    };
    let was = middles(&mut world);
    assert!(was.len() >= 3);
    // As far from where it stands as the middle of the box always is.
    let half = subtract(was[0].1, world.place(BOX, was[0].0));
    for (t, middle) in &was {
        let far = subtract(*middle, add(world.place(BOX, *t), half));
        assert!(length(far) < 1e-9, "{t:?}: {far:?}");
    }
    assert!(length(subtract(was[1].1, was[0].1)) > 0.5);
    let args = format!(r#"{{"placement":"{id}","into":"{HIGH}"}}"#);
    let legs = world.ask("motion.legs", &args);
    assert_eq!(list(&legs, "points").len(), was.len());

    let by = [0.5, -0.25, 3.0];
    let then = Time::from_flicks(SECOND);
    let before = world.place(BOX, then);
    let args = format!(
        r#""placement":"{id}","into":"{HIGH}","points":["pt_10000000000000000000000001"],"by":{by:?}"#
    );
    done(&mut world, "motion.movePoints", &args);
    let moved = subtract(world.place(BOX, then), before);
    assert!(length(subtract(moved, by)) < 1e-6, "{moved:?}");
}
