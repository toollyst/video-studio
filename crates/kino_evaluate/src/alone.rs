//! From where things are seen that nobody films: a scene from above, and an entity alone.

use kino_document::{EntityId, PlacementId, Project, SceneId};
use kino_frame::{Camera, PaintKey, Place, Thing};
use kino_math::{Mat3, Time, cross, sqrt, unit};

use crate::color::{chosen_finish, grey};
use crate::follow::all_of;
use crate::kept::Kept;
use crate::place::places_at;
use crate::scene::{SceneMoment, What, what};
use crate::shape::Form;
use crate::stack::that_count;
use crate::stand::Standing;
use crate::way::points_of;

/// A long lens from far up, so that high things hardly lean outwards.
const ABOVE_MM: f64 = 200.0;
const SENSOR_MM: [f64; 2] = [36.0, 20.25];

/// Straight down, with the far side of the scene (-z) at the upper edge.
const DOWN: Mat3 = Mat3([[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]]);

/// The camera that looks down on everything that has a fixed place in `scene`, and on the points
/// of its paths. What goes along with something is where that has it at the beginning. It does
/// not depend on the time, so it stands still while a film plays.
#[must_use]
pub fn above(kept: &mut Kept, project: &Project, scene: SceneId, aspect: f64) -> Camera {
    let mut places: Vec<[f64; 3]> = Vec::new();
    let all = project.placements.values();
    let along = all.filter(|(at, is)| *at == scene && is.parent.is_some());
    // All at once, because everything in a long chain needs all that is before it.
    let stills = (along.count() > 0).then(|| kept.stills(project, scene));
    let beginning = |stills| Standing::with(kept, project, scene, stills, Time::default());
    let standing = stills.as_deref().map(beginning);
    for (id, (at, placement)) in &project.placements {
        if *at != scene {
            continue;
        }
        let within = standing.as_ref().map(|all| all.along(placement));
        let Ok(within) = within.unwrap_or(Ok(None)) else {
            continue;
        };
        let seen = |p: [f64; 3]| within.map_or(p, |frame| frame.place(p));
        places.extend(placement.at.p.fixed().copied().map(seen));
        let motion = project.motions.get(&(scene, *id)).into_iter();
        // The points of one that adds are no places.
        let layers = motion.flat_map(that_count).filter(|is| is.mode == "over");
        for layer in layers {
            places.extend(points_of(layer).iter().map(|point| seen(point.p)));
            if let Some(axes) = layer.going() {
                let still = placement.at.p.fixed().copied().unwrap_or_default();
                let at = |t| seen(places_at(axes, still, t, false));
                places.extend(axes.moments().map(at));
            }
            // One that follows nothing stands at a place.
            for follow in layer.position.as_ref().map(all_of).unwrap_or_default() {
                let p = follow.offset.filter(|_| follow.target.placement.is_none());
                places.extend(p.map(seen));
            }
        }
    }
    let ends = |axis: usize| {
        let along = places.iter().map(|p| p[axis]);
        let ends = along.fold(None, |ends: Option<(f64, f64)>, x| {
            Some(ends.map_or((x, x), |(low, high)| (low.min(x), high.max(x))))
        });
        ends.unwrap_or_default()
    };
    let [x, (_, top), z] = [0, 1, 2].map(ends);
    let wide = (1.2 * (x.1 - x.0))
        .max(1.2 * (z.1 - z.0) * aspect)
        .max(10.0);
    let up = top + wide * ABOVE_MM / SENSOR_MM[0];
    Camera {
        place: Place {
            at: [(x.0 + x.1) / 2.0, up, (z.0 + z.1) / 2.0],
            turn: DOWN,
        },
        focal_mm: ABOVE_MM,
        sensor_mm: SENSOR_MM,
        ..Camera::default()
    }
}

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
    let what = what(entity, &entity.body, &entity.materials, Time::default())?;
    let What::Shape(shape, surface, pictured, say) = what else {
        return Err("it has no shape".into());
    };
    let nowhere = PlacementId::default();
    to.left_out.extend(say.map(|(why, _)| (nowhere, why)));
    let far = match shape.form {
        Form::Ball => shape.size[0],
        _ => sqrt(shape.size.iter().map(|x| x * x).sum()),
    };
    let camera = beside(far / 2.0 * entity.scale.abs(), aspect);
    let mut camera = camera.ok_or("it has no size")?;
    let up = shape.middle()[1] * entity.scale;
    camera.place.at[1] += up;
    let size = Some(entity.scale as f32).filter(|size| size.is_finite());
    let size = size.ok_or("it is too large to be drawn")?;
    to.moment.camera = camera;
    to.shapes.insert(shape.key(), shape);
    let maps = pictured.map(|pictured| to.need(pictured));
    to.moment.things.push(Thing {
        number: 0,
        mesh: shape.key(),
        place: Place {
            at: [0.0; 3],
            turn: Mat3(Mat3::IDENTITY.0.map(|axis| axis.map(|x| x * size))),
        },
        surface,
        maps,
        paint: PaintKey::default(),
        seen: true,
    });
    Ok(())
}

/// A camera that sees all of a ball of this radius around the origin, 20 degrees from above and
/// 35 from the side. `None` when there is nothing to see of it.
fn beside(radius: f64, aspect: f64) -> Option<Camera> {
    let camera = Camera {
        focal_mm: 50.0,
        sensor_mm: SENSOR_MM,
        ..Camera::default()
    };
    // How far it sees to the side of the shorter side, one metre ahead.
    let [sx, sy] = camera.scale(aspect);
    let side = 1.0 / sx.max(sy);
    let far = 1.1 * radius * sqrt(1.0 + side * side) / side;
    let back = unit([
        0.573_576_436 * 0.939_692_621,
        0.342_020_143,
        0.819_152_044 * 0.939_692_621,
    ])?;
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
    use kino_document::{Body, Files, Placement, Value};
    use kino_math::Time;

    use super::*;
    use crate::evaluate_scene;
    use crate::tests::TWO_SHOTS;

    fn two_shots() -> Project {
        let files = kino_commands::run_file(&Files::new(), TWO_SHOTS).unwrap();
        Project::open(&files.files).unwrap().0
    }

    #[test]
    fn everything_in_a_scene_is_seen_from_above() {
        let mut project = two_shots();
        let scene = *project.scenes.keys().next().unwrap();
        let [first, second, gone] = [0, 1, 2].map(|n| *project.placements.keys().nth(n).unwrap());
        project.motions.clear();
        project.placements.retain(|id, _| *id <= gone);
        let place = |project: &mut Project, id, p| {
            project.placements.get_mut(&id).unwrap().1.at.p = Value::Fixed(p);
        };
        let ends = [[-8.0, 0.0, 3.0], [12.0, 2.0, -5.0]];
        place(&mut project, first, ends[0]);
        place(&mut project, second, ends[1]);
        // What goes along with nothing that is there has no place, and what goes along with
        // another one is where that has it.
        let along: &mut Placement = &mut project.placements.get_mut(&gone).unwrap().1;
        (along.at.p, along.parent) = (Value::Fixed([900.0; 3]), Some(Default::default()));
        let nowhere = above(&mut Kept::default(), &project, scene, 1.0);
        let along: &mut Placement = &mut project.placements.get_mut(&gone).unwrap().1;
        along.parent.as_mut().unwrap().placement = first;
        along.at.p = Value::Fixed([40.0, 0.0, 0.0]);
        assert_ne!(nowhere, above(&mut Kept::default(), &project, scene, 1.0));
        let camera = above(&mut Kept::default(), &project, scene, 1.0);
        let [x, y] = camera.point([32.0, 0.0, 3.0], 1.0).unwrap();
        assert!(x > 0.9 && x < 1.0 && y > 0.5 && y < 1.0, "{x} {y}");
        project.placements.remove(&gone);
        for aspect in [16.0 / 9.0, 0.5] {
            let camera = above(&mut Kept::default(), &project, scene, aspect);
            let [left, right] = ends.map(|at| camera.point(at, aspect).unwrap());
            for part in [left, right].as_flattened() {
                assert!((0.0..=1.0).contains(part), "{left:?} {right:?}");
            }
            assert!(
                right[0] > left[0] && right[1] < left[1],
                "{left:?} {right:?}"
            );
        }
        // Nothing at all is ten metres around the origin.
        project.placements.clear();
        let empty = above(&mut Kept::default(), &project, scene, 1.0);
        let [x, y] = empty.point([4.9, 0.0, 4.9], 1.0).unwrap();
        assert!(x > 0.98 && x < 1.0 && y > 0.98 && y < 1.0, "{x} {y}");
    }

    #[test]
    fn an_entity_alone_fills_the_picture() {
        let mut project = two_shots();
        let shape = |entity: &&kino_document::Entity| matches!(entity.body, Body::Box(_));
        let id = project.entities.values().find(shape).unwrap().id;
        for size in [[1.0, 1.0, 1.0], [0.1, 3.0, 0.1]] {
            let entity = project.entities.get_mut(&id).unwrap();
            let Body::Box(body) = &mut entity.body else {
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
        let camera = |entity: &&kino_document::Entity| matches!(entity.body, Body::Camera(_));
        let camera = project.entities.values().find(camera).unwrap().id;
        let all = evaluate_entity(&project, camera, 1.0);
        assert!(all.moment.things.is_empty());
        assert_eq!(all.left_out[0].1, "it has no shape");
    }

    #[test]
    fn another_camera_sees_what_the_whole_scene_says_it_does() {
        let project = two_shots();
        let scene = *project.scenes.keys().next().unwrap();
        let time = Time::from_flicks(1_411_200_000);
        let cameras = project.placements.keys().filter_map(|id| {
            let whole = evaluate_scene(&project, scene, Some(*id), time);
            let camera = whole.camera.map(|_| whole.moment.camera);
            assert_eq!(crate::camera_at(&project, scene, *id, time).ok(), camera);
            camera
        });
        assert_eq!(cameras.count(), 2);
    }
}
