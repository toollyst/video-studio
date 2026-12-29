use kino_document::{Files, Placement, PlacementId, Project, Value, View};
use kino_math::{Quat, Time};

use crate::tests::TWO_SHOTS;
use crate::{DOWN, Kept, Through, above, above_these, camera_of, evaluate_scene};

fn two_shots() -> Project {
    let files = kino_commands::run_file(&Files::new(), TWO_SHOTS).unwrap();
    Project::open(&files.files).unwrap().0
}

fn seen(view: &View, p: [f64; 3], aspect: f64) -> Option<[f64; 2]> {
    camera_of(&Project::default(), view)?.point(p, aspect)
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
    let nowhere = above(&mut Kept::default(), &project, scene, DOWN, 1.0);
    let along: &mut Placement = &mut project.placements.get_mut(&gone).unwrap().1;
    along.parent.as_mut().unwrap().placement = first;
    along.at.p = Value::Fixed([40.0, 0.0, 0.0]);
    assert_ne!(
        nowhere,
        above(&mut Kept::default(), &project, scene, DOWN, 1.0)
    );
    let camera = above(&mut Kept::default(), &project, scene, DOWN, 1.0);
    let [x, y] = seen(&camera, [32.0, 0.0, 3.0], 1.0).unwrap();
    assert!(x > 0.9 && x < 1.0 && y > 0.5 && y < 1.0, "{x} {y}");
    project.placements.remove(&gone);
    for aspect in [16.0 / 9.0, 0.5] {
        let camera = above(&mut Kept::default(), &project, scene, DOWN, aspect);
        let [left, right] = ends.map(|at| seen(&camera, at, aspect).unwrap());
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
    let empty = above(&mut Kept::default(), &project, scene, DOWN, 1.0);
    let [x, y] = seen(&empty, [4.9, 0.0, 4.9], 1.0).unwrap();
    assert!(x > 0.98 && x < 1.0 && y > 0.98 && y < 1.0, "{x} {y}");
}

/// All eight corners of a box are in the picture, however it is seen, and nothing smaller would do.
#[test]
fn some_things_fill_a_plan() {
    let project = two_shots();
    let scene = *project.scenes.keys().next().unwrap();
    let t = Time::from_flicks(1_411_200_000);
    let is = evaluate_scene(&project, scene, Through::Camera(None), t);
    let kept = &mut Kept::default();
    let about = |axis, degrees: f64| Quat::about(axis, degrees.to_radians()).unwrap();
    let tilted = about([0.0, 1.0, 0.0], 30.0) * about([1.0, 0.0, 0.0], -35.0);
    for thing in is.moment.all() {
        let id = is.numbers[thing.number as usize];
        let shape = is.shape(thing.mesh).unwrap();
        for (q, aspect) in [(DOWN, 1.5), (DOWN, 0.5), (tilted.0, 1.5)] {
            let view = above_these(kept, &project, (scene, t, &is), &[id], q, aspect);
            let mut most: f64 = 0.0;
            for corner in 0..8_usize {
                let own = [0, 1, 2].map(|i| shape.size[i] * ((corner >> i & 1) as f64 - 0.5));
                let own = kino_math::add(own, shape.middle());
                let turned = crate::apply(&thing.place.turn.columns(), own);
                let p = kino_math::add(thing.place.at, turned);
                for x in seen(&view, p, aspect).unwrap() {
                    assert!((0.05..0.95).contains(&x), "{x}");
                    most = most.max((x - 0.5).abs());
                }
            }
            assert!(most > 0.25, "{most}");
        }
    }
    // A camera has no shape, but it is somewhere.
    let camera = project.placements.keys().find(|id| {
        let shown = |thing: &kino_frame::Thing| is.numbers[thing.number as usize] == **id;
        !is.moment.all().any(shown)
    });
    let camera: PlacementId = *camera.unwrap();
    let view = above_these(kept, &project, (scene, t, &is), &[camera], DOWN, 1.5);
    let at = kept.whereabouts(&project, camera, t).unwrap().p;
    assert_eq!((view.p, view.across), (at, Some(4.0)));
}
