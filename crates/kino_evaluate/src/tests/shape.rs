//! Shapes that are only numbers, and points that only whoever makes the film sees.

use kino_document::{
    Body, Entity, EntityId, Json, Material, Names, Parent, Part, PlacementId, Value,
};
use kino_frame::Camera;
use kino_math::{Quat, add, dot, length, subtract};

use crate::tests::stack::layer;
use crate::tests::still::{json, looks_at};
use crate::tests::{BALL, BOX, CAMERA, World, at};
use crate::{Form, Kept, SceneMoment, Shape, evaluate_entity};

fn body(kind: &str, text: &str) -> Body {
    Body::of(kind, Json::read(text, 1).unwrap()).unwrap()
}

fn made(kind: &str, text: &str) -> Names<Part> {
    Entity::made_of(kind, body(kind, text)).parts
}

/// What stands at `number` is this from now on.
fn becomes(world: &mut World, number: usize, kind: &str, text: &str) -> EntityId {
    let id = world.placement(number).entity;
    let entity = world.0.entities.get_mut(&id).unwrap();
    entity.parts = made(kind, text);
    id
}

#[test]
fn a_shape_says_how_large_it_is_and_where_its_middle_is() {
    let shape = |text: &str| Shape::written(&body("shape", text)).unwrap();
    for (text, form, size) in [
        (
            r#""box","params":{"size":[1,2,3]}"#,
            Form::Box,
            [1.0, 2.0, 3.0],
        ),
        (r#""ball","params":{"radius":2}"#, Form::Ball, [4.0; 3]),
        (r#""cylinder""#, Form::Cylinder, [1.0; 3]),
        (
            r#""cone","params":{"height":3}"#,
            Form::Cone,
            [1.0, 3.0, 1.0],
        ),
        (
            r#""plane","params":{"size":[1,3]}"#,
            Form::Plane,
            [1.0, 0.0, 3.0],
        ),
        (r#""capsule""#, Form::Capsule, [0.5, 1.0, 0.5]),
        (r#""stairs""#, Form::Stairs, [1.0, 0.9, 1.4]),
        (r#""ramp""#, Form::Ramp, [1.0, 0.5, 2.0]),
    ] {
        let middle = shape(&format!(r#"{{"shape":{text}}}"#));
        assert_eq!((middle.form, middle.size), (form, size), "{text}");
        assert_eq!(middle.middle(), [0.0; 3]);
        let floor = shape(&format!(r#"{{"origin":"floor","shape":{text}}}"#));
        assert_eq!(floor.size, size, "{text}");
        assert_eq!(floor.middle(), [0.0, size[1] / 2.0, 0.0], "{text}");
        assert_eq!(floor.key() == middle.key(), form == Form::Plane, "{text}");
    }
    // A number beyond what there can be is the nearest one that there is.
    let far = shape(r#"{"shape":"stairs","params":{"steps":99999999999}}"#);
    assert_eq!(far.pieces, [1024, 0]);
    // Nobody sees of how many pieces edges are that are not round.
    let edges = |params: &str| shape(&format!(r#"{{"shape":"box","params":{{{params}}}}}"#));
    let key = |params: &str| edges(params).key();
    assert_eq!(key(r#""roundSteps":9"#), key(""));
    assert_ne!(key(r#""round":0.1,"roundSteps":9"#), key(r#""round":0.1"#));
    let keys = r#"{"shape":"cone","params":{"height":{"keys":[{"t":0,"v":1}]}}}"#;
    assert_eq!(Shape::written(&body("shape", keys)), None);
    assert_eq!(Shape::written(&body("camera", "{}")), None);
}

#[test]
fn those_that_are_the_same_are_made_once() {
    let mut world = World::new();
    let shapes = |world: &World| world.at(None, at(1.0)).all_shapes().count();
    let stairs = |steps: u32| format!(r#"{{"shape":"stairs","params":{{"steps":{steps}}}}}"#);
    let floor = world.placement(0).entity;
    world.placement(BALL).entity = world.placement(BOX).entity;
    becomes(&mut world, BOX, "shape", &stairs(5));
    let (scene, one) = (world.scene(), world.placement(BOX).clone());
    for n in 0..500 {
        let mut other = one.clone();
        other.id = PlacementId::new(2_000_000_000_000 + n, [7; 10]);
        world.0.placements.insert(other.id, (scene, other));
    }
    assert_eq!(shapes(&world), 2);
    // Another entity with the same measures, and then with one step more.
    world.0.entities.get_mut(&floor).unwrap().parts = made("shape", &stairs(5));
    assert_eq!(shapes(&world), 1);
    world.0.entities.get_mut(&floor).unwrap().parts = made("shape", &stairs(6));
    assert_eq!(shapes(&world), 2);
}

#[test]
fn a_cylinder_that_grows_stays_on_the_floor() {
    let mut world = World::new();
    let height = r#"{"keys":[{"t":0,"v":1,"shape":"straight"},{"t":1411200000,"v":3}]}"#;
    let params = format!(r#"{{"radius":0.5,"height":{height}}}"#);
    let text = format!(r#"{{"shape":"cylinder","origin":"floor","params":{params}}}"#);
    becomes(&mut world, BOX, "shape", &text);
    for (seconds, high) in [(0.0, 1.0), (1.0, 2.0), (2.0, 3.0)] {
        let all = world.at(None, at(seconds));
        let thing = all.moment.all().find(|thing| thing.number == BOX as u32);
        let shape = all.shape(thing.unwrap().mesh).unwrap();
        assert!((shape.size[1] - high).abs() < 1e-9, "{shape:?}");
        assert_eq!(shape.middle()[1], shape.size[1] / 2.0);
        assert_eq!(all.left_out, []);
    }
}

#[test]
fn every_shape_alone_fills_the_picture() {
    let mut project = World::new().0;
    let id = *project.entities.keys().next().unwrap();
    for (n, shape) in Body::SHAPES.iter().enumerate() {
        for origin in Body::ORIGINS {
            let entity = project.entities.get_mut(&id).unwrap();
            let text = format!(r#"{{"shape":"{shape}","origin":"{origin}"}}"#);
            (entity.parts, entity.scale) = (made("shape", &text), [1.0, 3.0, -0.2][n % 3]);
            let scale = entity.scale;
            for aspect in [16.0 / 9.0, 1.0, 0.5] {
                let all = evaluate_entity(&project, id, aspect);
                let is = all.shape(all.moment.things[0].mesh).unwrap();
                let seen = |p: [f64; 3]| {
                    let p = add(p, is.middle()).map(|x| x * scale);
                    all.moment.camera.point(p, aspect).unwrap()
                };
                let middle = seen([0.0; 3]);
                assert!(middle.iter().all(|x| (x - 0.5).abs() < 1e-6), "{middle:?}");
                for corner in 0..8 {
                    let sign = |axis: usize| [-0.5, 0.5][corner >> axis & 1];
                    let point = seen([0, 1, 2].map(|axis| is.size[axis] * sign(axis)));
                    let inside = point.iter().all(|x| (0.0..=1.0).contains(x));
                    // Where a ball has a corner, there is nothing.
                    let is_ball = is.form == Form::Ball;
                    assert!(inside || is_ball, "{shape} {origin} {aspect} {point:?}");
                }
            }
        }
    }
}

#[test]
fn a_point_is_a_place_and_no_part_of_the_picture() {
    let mut world = World::new();
    let scene = world.scene();
    let without = world.at(Some(CAMERA), at(0.0));
    let count = without.moment.all().count();
    let point = r#"{"form":"arrow","color":{"space":"srgb","v":[0,1,0]}}"#;
    let entity = becomes(&mut world, BOX, "point", point);
    world.0.motions.clear();
    let spot = world.placement(BOX);
    spot.at.p = Value::Fixed([3.0, 1.0, -2.0]);
    spot.at.s = Value::Fixed([5.0, 0.5, 1.0]);
    let id = world.id(BOX);
    let seen = |all: &SceneMoment| all.overlays.clone();
    let all = world.at(Some(CAMERA), at(0.0));
    let [(own, overlay)] = seen(&all)[..] else {
        panic!("{:?}", all.overlays)
    };
    assert_eq!((own, overlay.form), (id, "arrow"));
    assert_eq!(overlay.place.at, [3.0, 1.0, -2.0]);
    assert_eq!(overlay.facing, [0.0, 0.0, 1.0]);
    let color = overlay.color.map(|x| (x * 1e6) as u32);
    assert_eq!(color, [0, 1_000_000, 0]);
    // Its size is nothing to how it looks, only to what goes along with it.
    let axes = overlay.place.turn.columns();
    assert!(axes.iter().all(|axis| (length(*axis) - 1.0).abs() < 1e-6));
    assert_eq!(all.moment.all().count(), count - 1);
    assert_eq!((all.left_out.len(), all.boxes.len()), (0, 0));

    // The camera looks at it, and the ball goes along with it.
    world.moves(CAMERA, &[], None);
    let key = (scene, world.id(CAMERA));
    let looks = layer("over", "1", None, &looks_at(id));
    world.0.motions.get_mut(&key).unwrap().takes[0].layers = vec![looks];
    world.placement(BALL).parent = Some(Parent {
        placement: id,
        ..Parent::default()
    });
    world.placement(BALL).at.p = Value::Fixed([0.0, 1.0, 0.0]);
    world.placement(BALL).at.q = json("[0,0,0,1]");
    let mut last = [0.0; 3];
    for p in [[3.0, 1.0, -2.0], [-1.0, 2.5, 4.0]] {
        world.placement(BOX).at.p = Value::Fixed(p);
        let all = world.at(Some(CAMERA), at(0.0));
        assert_eq!(all.overlays[0].1.place.at, p);
        let camera: &Camera = &all.moment.camera;
        let point = camera.point(p, 1.5).unwrap();
        assert!(point.iter().all(|x| (x - 0.5).abs() < 1e-6), "{point:?}");
        let ball = world.ask(BALL, 0.0).p;
        assert!(dot(subtract(ball, last), subtract(ball, last)) > 1.0);
        last = ball;
    }

    // Nobody sees one that is switched off, and a form that only a newer version knows is one.
    world.placement(BOX).show.picture = false;
    assert_eq!(world.at(None, at(0.0)).overlays, []);
    world.placement(BOX).show.picture = true;
    world.0.entities.get_mut(&entity).unwrap().parts = made("point", r#"{"form":"star"}"#);
    let all = world.at(None, at(0.0));
    assert_eq!(all.overlays[0].1.form, "cross");
    let orange = all.overlays[0]
        .1
        .color
        .map(f64::from)
        .map(kino_math::color::on_screen);
    assert!(
        (0..3).all(|i| (orange[i] - [1.0, 0.6, 0.0][i]).abs() < 1e-6),
        "{orange:?}"
    );
    assert_eq!(
        all.left_out[0].1,
        r#""star" is not known here, so it is a cross"#
    );
}

#[test]
fn an_empty_entity_is_a_cross_over_the_picture_until_something_is_in_it() {
    let mut world = World::new();
    let whole = world.at(None, at(0.0));
    let one = whole.moment.all().count() - 1;
    // The box, and not the floor.
    let full = std::mem::take(&mut world.entity(1).parts);
    let all = world.at(None, at(0.0));
    let [(_, cross)] = &all.overlays[..] else {
        panic!("{:?}", all.overlays)
    };
    let expected = world.0.usual.marks().empty.color;
    let color = cross.color.map(|x| kino_math::color::on_screen(x.into()));
    assert!(
        color
            .iter()
            .zip(expected)
            .all(|(a, b)| (a - b).abs() < 1e-6)
    );
    assert_eq!((cross.form, all.moment.all().count()), ("cross", one));
    assert!(all.left_out.is_empty(), "{:?}", all.left_out);
    world.entity(1).parts = full;
    assert!(world.at(None, at(0.0)) == whole);
}

#[test]
fn points_come_by_their_ids_whether_they_move_or_not() {
    let mut world = World::new();
    becomes(&mut world, BOX, "point", r#"{"form":"ball"}"#);
    becomes(&mut world, BALL, "point", "{}");
    let mut kept = Kept::default();
    let scene = world.scene();
    world.placement(BALL).at.q = json("[0,0.6,0,0.8]");
    let mut look = |world: &World, seconds: f64| {
        let all = kept.evaluate_scene(&world.0, scene, None, at(seconds));
        assert_eq!(all.overlays, world.at(None, at(seconds)).overlays);
        all.overlays
    };
    // The box has a motion here, and the ball has none.
    let first = look(&world, 0.0);
    let second = look(&world, 1.0);
    assert_eq!(first.len(), 2);
    assert!(first[0].0 < first[1].0);
    assert_ne!(first[0].1, second[0].1);
    assert_eq!(first[1], second[1]);
    let facing = Quat([0.0, 0.6, 0.0, 0.8]).turn([0.0, 0.0, 1.0]);
    assert!(length(subtract(first[1].1.facing, facing)) < 1e-6);
    // One that stands before them gets another number, and one of them is gone.
    let one = world.placement(0).clone();
    let id = PlacementId::new(1, [1; 10]);
    world
        .0
        .placements
        .insert(id, (scene, kino_document::Placement { id, ..one }));
    assert_eq!(look(&world, 1.0), second);
    let gone = first[0].0;
    world.0.placements.remove(&gone);
    world.0.motions.clear();
    assert_eq!(look(&world, 1.0).len(), 1);
}

#[test]
fn every_shape_has_a_surface() {
    let mut world = World::new();
    let red = r#"{"main":{"base":{"base_color":{"space":"srgb","v":[1,0,0]}}}}"#;
    for shape in Body::SHAPES {
        let id = becomes(
            &mut world,
            BOX,
            "shape",
            &format!(r#"{{"shape":"{shape}"}}"#),
        );
        let entity: &mut Entity = world.0.entities.get_mut(&id).unwrap();
        entity.materials = json::<Names<Material>>(red);
        let all = world.at(None, at(0.0));
        let thing = all.moment.all().find(|thing| thing.number == BOX as u32);
        assert!(thing.unwrap().surface != kino_frame::Surface::default());
        assert_eq!(all.left_out, [], "{shape}");
    }
}
