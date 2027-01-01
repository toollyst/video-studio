use kino_document::{Files, Placement, PlacementId, Project, Value, View};
use kino_math::{Quat, Time};

use crate::tests::TWO_SHOTS;
use crate::{DOWN, Kept, Through, above, above_seen, above_these, camera_of, evaluate_scene};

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
    // The first one is the floor, which counts for nothing beside the others.
    let [first, second, gone] = [1, 2, 3].map(|n| *project.placements.keys().nth(n).unwrap());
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
    assert!(x > 0.88 && x < 1.0 && y > 0.5 && y < 1.0, "{x} {y}");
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
    // What is only behind everything does not make dots of the rest, unless it is all there is.
    let wide = |project: &Project| above(&mut Kept::default(), project, scene, DOWN, 1.0);
    let both = wide(&project);
    let back = project.placements[&second].1.entity;
    project.entities.get_mut(&back).unwrap().category = "background".into();
    let front = wide(&project);
    assert!(front.across < both.across, "{front:?} {both:?}");
    project.placements.retain(|id, _| *id == second);
    assert!((wide(&project).p[0] - ends[1][0]).abs() < 1.0);
    // Nothing at all is ten metres around the origin.
    project.placements.clear();
    let empty = above(&mut Kept::default(), &project, scene, DOWN, 1.0);
    let [x, y] = seen(&empty, [4.9, 0.0, 4.9], 1.0).unwrap();
    assert!(x > 0.98 && x < 1.0 && y > 0.98 && y < 1.0, "{x} {y}");
}

/// Something that is carried is where that takes it, and something that grows as large as it gets.
#[test]
fn it_shows_where_everything_goes_and_how_large_it_gets() {
    const BOX: &str = "pl_01kdvdna0ae00800000000000a";
    const BALL: &str = "pl_01kdvdna0be00800000000000b";
    let files = kino_commands::run_file(&Files::new(), TWO_SHOTS).unwrap();
    let plan = |lines: &str| {
        let project = kino_commands::run_file(&files.files, lines).unwrap().files;
        let project = Project::open(&project).unwrap().0;
        let scene = *project.scenes.keys().next().unwrap();
        above(&mut Kept::default(), &project, scene, DOWN, 1.0)
    };
    let inside = |view: &View, p| {
        let at = seen(view, p, 1.0).unwrap();
        at.iter().all(|x| (0.0..=1.0).contains(x))
    };
    let set = |of: &str, field: &str, t: i64, v: &str| {
        format!(
            "motion.setValueKey {{\"of\":\"{of}\",\"field\":\"{field}\",\"t\":{t},\"v\":{v}}}\n"
        )
    };
    let goes = format!(
        "motion.setPointAt {{\"placement\":\"{BOX}\",\"p\":[10,0.5,0],\"t\":2822400000}}\n"
    );
    let at = format!("placement.move {{\"placement\":\"{BALL}\",\"p\":[30,0.5,0]}}\n");
    let along = format!("placement.setParent {{\"placement\":\"{BALL}\",\"parent\":\"{BOX}\"}}\n");
    let view = plan(&(at + &along + &goes));
    assert!(inside(&view, [40.0, 0.5, 0.0]), "{view:?}");
    let size = |t, by: f64| set(BOX, "at.s", t, &format!("[{by},{by},{by}]"));
    let view = plan(&(size(0, 1.0) + &size(2_822_400_000, 60.0)));
    assert!(inside(&view, [-29.0, 0.5, 0.0]), "{view:?}");
    assert!(!inside(&plan(""), [-29.0, 0.5, 0.0]));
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

/// A camera far away is a part of a plan. Of what can be in a picture it is none.
#[test]
fn cameras_count_only_where_they_are_seen() {
    let mut project = two_shots();
    let scene = *project.scenes.keys().next().unwrap();
    let is_camera = |project: &Project, entity| &*project.entities[entity].category == "camera";
    let camera = project.placements.iter();
    let camera = camera.filter(|(_, (_, is))| is_camera(&project, &is.entity));
    let camera = *camera.map(|(id, _)| id).next().unwrap();
    project.motions.retain(|(_, id), _| *id != camera);
    let wide = |project: &Project, seen: bool| {
        let kept = &mut Kept::default();
        match seen {
            true => above_seen(kept, project, scene, DOWN, 1.0).across,
            false => above(kept, project, scene, DOWN, 1.0).across,
        }
    };
    let was = [false, true].map(|seen| wide(&project, seen));
    assert!(was[1] <= was[0]);
    project.placements.get_mut(&camera).unwrap().1.at.p = Value::Fixed([500.0, 2.0, 0.0]);
    assert!(wide(&project, false) > Some(400.0));
    assert_eq!(wide(&project, true), was[1]);
    // When there is nothing else, it is all there is.
    project.placements.retain(|id, _| *id == camera);
    assert_eq!(wide(&project, true), wide(&project, false));
}
