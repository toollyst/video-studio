//! An entity alone.

use kino_document::{EntityId, PlacementId, Project, SceneId, Small};
use kino_frame::{Camera, PaintKey, Place, Thing};
use kino_math::{Mat3, Time, add, cos, cross, length, sin, sqrt, subtract, unit};

use crate::kept::Kept;
use crate::look::bodies::{Stood, all_of};
use crate::look::color::{chosen_finish, grey};
use crate::look::shape::Form;
use crate::scene::{SceneMoment, Through, What};
use crate::seen::plan::corners;
use crate::way::facing::apply;

/// One entity at the origin in front of grey, big enough to fill a picture of this shape. What
/// has no shape leaves only the grey, and `left_out` says why.
#[must_use]
pub fn evaluate_entity(project: &Project, id: EntityId, aspect: f64) -> SceneMoment {
    let mut all = SceneMoment {
        sky: Some(grey()),
        ..SceneMoment::default()
    };
    all.moment.finish = chosen_finish(project, None);
    if let Err(why) = put(project, id, aspect, &mut all) {
        all.left_out.push((PlacementId::default(), why));
    }
    all
}

fn put(project: &Project, id: EntityId, aspect: f64, to: &mut SceneMoment) -> Result<(), String> {
    let entity = project.entities.get(&id).ok_or("it is not there")?;
    let (all, say) = all_of(entity, None, Time::default())?;
    let nowhere = PlacementId::default();
    to.left_out
        .extend(say.into_iter().map(|why| (nowhere, why)));
    let on = Stood::at_the_origin(entity.scale);
    let mut boxes = Vec::new();
    for one in all {
        let (place, axes, _) = one.place(&on);
        let What::Shape(shape, surface, pictured, say) = one.what else {
            continue;
        };
        to.left_out.extend(say.map(|(why, _)| (nowhere, why)));
        if place.turn.0.as_flattened().iter().any(|x| !x.is_finite()) {
            return Err("it is too large to be drawn".into());
        }
        let far = match shape.form {
            Form::Ball => shape.size[0],
            _ => sqrt(shape.size.iter().map(|x| x * x).sum()),
        };
        let large = axes.map(length).into_iter().fold(0.0, f64::max);
        let middle = add(place.at, apply(&axes, shape.middle()));
        boxes.push((middle, far / 2.0 * large));
        to.shapes.insert(shape.key(), shape);
        let maps = pictured.map(|pictured| to.need(pictured));
        to.moment.things.push(Thing {
            number: 0,
            mesh: shape.key(),
            place,
            surface,
            maps,
            paint: PaintKey::default(),
            seen: true,
            shadow: true,
        });
    }
    for (_, scene) in entity.scenes() {
        others(project, scene, to, &mut boxes);
    }
    let Some((middle, radius)) = ball_around(&boxes) else {
        return Err("it has no shape".into());
    };
    let mut camera = beside(radius, aspect, &project.usual.work().small).ok_or("it has no size")?;
    camera.place.at = add(camera.place.at, middle);
    to.moment.camera = camera;
    Ok(())
}

/// The same with all that stands in the scene of a part.
fn others(
    project: &Project,
    scene: SceneId,
    to: &mut SceneMoment,
    boxes: &mut Vec<([f64; 3], f64)>,
) {
    let none = Through::Camera(None);
    let is =
        Kept::default().unlit(|kept| kept.evaluate_scene(project, scene, none, Time::default()));
    for thing in is.moment.all().filter(|thing| thing.seen) {
        let ends: Vec<_> = corners(&is, thing).collect();
        let [first, .., last] = ends[..] else {
            continue;
        };
        let middle = add(first, last).map(|x| x / 2.0);
        boxes.push((middle, length(subtract(last, first)) / 2.0));
        to.moment.things.push(Thing {
            number: 0,
            ..thing.clone()
        });
    }
    to.shapes.extend(is.still.shapes.clone());
    to.pictures.extend(is.still.pictures.clone());
    to.shapes.extend(is.shapes);
    to.pictures.extend(is.pictures);
}

/// A ball around all of these.
fn ball_around(all: &[([f64; 3], f64)]) -> Option<([f64; 3], f64)> {
    if let [one] = all {
        return Some(*one);
    }
    let mut ends = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for (at, radius) in all {
        for i in 0..3 {
            ends[0][i] = ends[0][i].min(at[i] - radius);
            ends[1][i] = ends[1][i].max(at[i] + radius);
        }
    }
    let middle = [0, 1, 2].map(|i| (ends[0][i] + ends[1][i]) / 2.0);
    let far = |(at, radius): &([f64; 3], f64)| length(subtract(*at, middle)) + radius;
    let radius = all.iter().map(far).reduce(f64::max)?;
    Some((middle, radius))
}

/// A camera that sees all of a ball of this radius around the origin, from where `small` says.
/// `None` when there is nothing to see of it.
fn beside(radius: f64, aspect: f64, small: &Small) -> Option<Camera> {
    let camera = Camera {
        focal_mm: small.lens,
        sensor_mm: small.sensor,
        ..Camera::default()
    };
    // How far it sees to the side of the shorter side, one metre ahead.
    let [sx, sy] = camera.scale(aspect);
    let side = 1.0 / sx.max(sy);
    let far = small.around * radius * sqrt(1.0 + side * side) / side;
    let [above, aside] = [small.above, small.aside].map(f64::to_radians);
    let back = unit([sin(aside) * cos(above), sin(above), cos(aside) * cos(above)])?;
    let right = unit(cross([0.0, 1.0, 0.0], back))?;
    let axes = [right, cross(back, right), back];
    let camera = Camera {
        place: Place {
            at: back.map(|x| x * far),
            turn: Mat3(axes.map(|axis| axis.map(|x| x as f32))),
        },
        // Whatever its size, it begins behind this.
        near: (far - radius) / 2.0,
        ..camera
    };
    camera.axes().map(|_| camera)
}

#[cfg(test)]
mod tests {
    use kino_document::{Body, Files, Value};
    use kino_math::Time;

    use super::*;
    use crate::evaluate_scene;
    use crate::tests::TWO_SHOTS;

    fn two_shots() -> Project {
        let files = kino_commands::run_file(&Files::new(), TWO_SHOTS).unwrap();
        Project::open(&files.files).unwrap().0
    }

    #[test]
    fn an_entity_alone_fills_the_picture() {
        let mut project = two_shots();
        let shape =
            |entity: &&kino_document::Entity| matches!(entity.main().unwrap().body, Body::Box(_));
        let id = project.entities.values().find(shape).unwrap().id;
        for size in [[1.0, 1.0, 1.0], [0.1, 3.0, 0.1]] {
            let entity = project.entities.get_mut(&id).unwrap();
            let Body::Box(body) = &mut entity.parts.get_mut("main").unwrap().body else {
                panic!()
            };
            body.params.size = Value::Fixed(size);
            for aspect in [16.0 / 9.0, 1.0, 0.5] {
                let all = evaluate_entity(&project, id, aspect);
                assert_eq!((all.moment.things.len(), all.left_out.len()), (1, 0));
                for corner in 0..8 {
                    let sign = |axis: usize| [-0.5, 0.5][corner >> axis & 1];
                    let at = [0, 1, 2].map(|axis| size[axis] * sign(axis));
                    let point = all.moment.camera.point(at, aspect).unwrap();
                    let inside = point.iter().all(|part| (0.0..=1.0).contains(part));
                    assert!(inside, "{size:?} {aspect} {point:?}");
                }
            }
        }
        project.entities.get_mut(&id).unwrap().scale = -1e300;
        let all = evaluate_entity(&project, id, 1.0);
        assert_eq!(all.left_out[0].1, "it is too large to be drawn");
        let camera = |entity: &&kino_document::Entity| {
            matches!(entity.main().unwrap().body, Body::Camera(_))
        };
        let camera = project.entities.values().find(camera).unwrap().id;
        let all = evaluate_entity(&project, camera, 1.0);
        assert!(all.moment.things.is_empty());
        assert_eq!(all.left_out[0].1, "it has no shape");
    }

    #[test]
    fn it_is_seen_from_where_is_said() {
        let mut project = two_shots();
        let shape =
            |entity: &&kino_document::Entity| matches!(entity.main().unwrap().body, Body::Box(_));
        let id = project.entities.values().find(shape).unwrap().id;
        let usual = evaluate_entity(&project, id, 1.0).moment.camera;
        let mut work = include_str!("../../../defaults/work.json").to_owned();
        for (from, to) in [
            (r#""lens": 50"#, r#""lens": 100"#),
            (r#""above": 20"#, r#""above": -89"#),
            (r#""aside": 35"#, r#""aside": 0"#),
            (r#""around": 1.1"#, r#""around": 2.2"#),
        ] {
            assert!(work.contains(from), "{from}");
            work = work.replace(from, to);
        }
        project.usual = project.usual.with_work(&work).unwrap();
        let is = evaluate_entity(&project, id, 1.0).moment.camera;
        let [one, two] = [usual, is].map(|camera| camera.scale(1.0)[0]);
        assert!((two / one - 2.0).abs() < 1e-9);
        assert!(length(is.place.at) > 3.0 * length(usual.place.at));
        assert!(usual.place.at[1] > 0.0 && is.place.at[1] < -0.99 * length(is.place.at));
    }

    #[test]
    fn another_camera_sees_what_the_whole_scene_says_it_does() {
        let project = two_shots();
        let scene = *project.scenes.keys().next().unwrap();
        let time = Time::from_flicks(1_411_200_000);
        let cameras = project.placements.keys().filter_map(|id| {
            let whole = evaluate_scene(&project, scene, Some(*id), time);
            let camera = whole.camera.map(|_| whole.moment.camera);
            let alone = crate::exposed_at(&project, (scene, None), *id, time);
            assert_eq!(alone.ok(), camera);
            camera
        });
        assert_eq!(cameras.count(), 2);
    }
}
