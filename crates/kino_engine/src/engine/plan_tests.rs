//! What a plan shows, what a hand takes in it, and that nothing else notices.

use kino_document::View as Eye;
use kino_evaluate::camera_of;
use kino_math::Quat;

use super::choose_tests::{Dice, drop, engine, open, placements};
use super::*;
use crate::run_file;

const TWO_SHOTS: &str = include_str!("../../../../tests/commands/two-shots.txt");
const SIZE: [u32; 2] = [480, 270];
const ASPECT: f64 = 480.0 / 270.0;

/// So many degrees from straight down, and so many around.
fn eye(p: [f64; 3], across: f64, [tilt, turn]: [f64; 2], cut: Option<f64>) -> String {
    let about = |axis, angle: f64| Quat::about(axis, angle.to_radians()).unwrap();
    let q = about([0.0, 1.0, 0.0], turn) * about([1.0, 0.0, 0.0], tilt - 90.0);
    let cut = cut.map_or(String::new(), |cut| format!(",\"cut\":{cut}"));
    format!(r#"{{"p":{p:?},"q":{:?},"across":{across}{cut}}}"#, q.0)
}

fn read(eye: &str) -> Eye {
    Json::read(eye, 1).unwrap().to().unwrap()
}

/// Which one is seen at every point. `None` where nothing is.
fn numbers(engine: &mut Engine, scene: SceneId, view: &str) -> Vec<Option<PlacementId>> {
    let is = engine.moment(scene, Through::View(read(view)), Time::default());
    let mut pass = Drawing::new(&engine.gpu).scene;
    let picture = pass.numbers(
        &engine.gpu,
        SIZE,
        &is.moment,
        &engine.meshes,
        &engine.album.borrow().on_card,
    );
    let picture = pollster::block_on(picture).unwrap();
    let points = picture.rgba.as_chunks::<4>().0.iter();
    let points = points.map(|point| u32::from_le_bytes(*point) as usize);
    points
        .map(|number| (number > 0).then(|| is.numbers[number - 1]))
        .collect()
}

fn hits(engine: &mut Engine, scene: SceneId, view: &str, [x, y]: [f64; 2]) -> Vec<PlacementId> {
    let said = engine.ask(&format!(
        r#"{{"name":"view.pick","args":{{"scene":"{scene}","t":0,"view":{view},"point":[{x},{y}],"aspect":{ASPECT}}}}}"#
    ));
    assert!(said.contains("\"hits\""), "{said}");
    placements(&said)
}

/// From any side, near and far, and also when it is cut.
#[test]
fn a_hand_takes_what_the_plan_shows() {
    let Some(mut engine) = engine() else { return };
    let mut dice = Dice(51);
    let names = ["box", "ball", "pillar", "roof", "post", "steps", "slope"];
    let (mut same, mut cut_off) = (0, 0);
    for round in 0..24 {
        let mut lines = drop("floor", [0.0, -1.0, 0.0], "");
        for n in 0..30 {
            let p = [(-6.0, 6.0), (-1.0, 5.0), (-4.0, 4.0)].map(|(a, b)| dice.roll(a, b));
            let q = [0; 4].map(|_| dice.roll(-1.0, 1.0));
            lines += &drop(names[n % 7], p, &format!(",\"q\":{q:?}"));
        }
        let scene = open(&mut engine, &lines);
        let turned = [dice.roll(0.0, 89.0), dice.roll(-180.0, 180.0)];
        let cut = (round % 2 == 1).then(|| dice.roll(0.0, 3.0));
        let across = [14.0, 5.0, 40.0][round % 3];
        let view = eye([0.0; 3], across, turned, cut);
        let picture = numbers(&mut engine, scene, &view);
        for _ in 0..300 {
            let [x, y] = [dice.roll(1.0, 479.0), dice.roll(1.0, 269.0)].map(|x| x as usize);
            let shown = picture[y * 480 + x];
            if (0..9).any(|n| picture[(y + n / 3 - 1) * 480 + x + n % 3 - 1] != shown) {
                continue;
            }
            let point = [(x as f64 + 0.5) / 480.0, (y as f64 + 0.5) / 270.0];
            let all = hits(&mut engine, scene, &view, point);
            assert_eq!(all.first().copied(), shown, "{x} {y} {view}");
            same += 1;
            let whole = eye([0.0; 3], across, turned, None);
            cut_off += usize::from(hits(&mut engine, scene, &whole, point) != all);
        }
    }
    assert!(same > 5_000 && cut_off > 300, "{same} {cut_off}");
}

/// The same box is as large wherever it is, and the higher one covers the lower one. When the
/// roof is cut off, what is below it is seen.
#[test]
fn nothing_gets_smaller_and_a_roof_can_be_cut_off() {
    let Some(mut engine) = engine() else { return };
    let mut lines = drop("box", [-2.0, 0.0, 0.0], "") + &drop("box", [2.0, 300.0, 0.0], "");
    lines += &(drop("ball", [0.0, 1.0, 0.0], "") + &drop("floor", [0.0, 3.0, 0.0], ""));
    let scene = open(&mut engine, &lines);
    let all: Vec<_> = engine.project.placements.keys().copied().collect();
    let count = |picture: &[_], id| picture.iter().filter(|is| **is == Some(id)).count();
    let whole = eye([0.0; 3], 8.0, [0.0; 2], None);
    let seen = numbers(&mut engine, scene, &whole);
    assert_eq!([0, 2].map(|n| count(&seen, all[n])), [0, 0]);
    let cut = eye([0.0; 3], 8.0, [0.0; 2], Some(2.5));
    let below = numbers(&mut engine, scene, &cut);
    assert!(count(&below, all[2]) > 0 && count(&below, all[3]) == 0);
    let [low, high] = [count(&below, all[0]), count(&seen, all[1])];
    assert!(low > 1000 && low.abs_diff(high) < 20, "{low} {high}");
    // Seen from the side it is cut at the same height.
    let tilted = eye([0.0; 3], 8.0, [60.0, 20.0], Some(2.5));
    let below = numbers(&mut engine, scene, &tilted);
    assert_eq!([1, 3].map(|n| count(&below, all[n])), [0, 0]);
    assert!(count(&below, all[0]) > 1000);
}

/// What is filmed is the same picture as before, whatever somebody does with the plan.
#[test]
fn what_is_filmed_does_not_notice_the_plan() {
    let Some(mut engine) = engine() else { return };
    let files = run_file(&Files::new(), TWO_SHOTS).unwrap();
    engine.open(&files.files).unwrap();
    let film = *engine.project.films.keys().next().unwrap();
    let frames = FilmFrames::of(&engine.project, film).unwrap();
    let filmed = |engine: &mut Engine| {
        let is = engine.picture_of_film(&frames, 30, None, 160, 90);
        pollster::block_on(is).unwrap().unwrap().0.rgba
    };
    let before = filmed(&mut engine);
    let mut dice = Dice(7);
    let mut plans = std::collections::BTreeSet::new();
    for round in 0..40 {
        let p = [0; 3].map(|_| dice.roll(-20.0, 20.0));
        let turned = [dice.roll(0.0, 89.0), dice.roll(-180.0, 180.0)];
        let across = kino_math::pow(10.0, dice.roll(-1.0, 3.0));
        let view = eye(p, across, turned, (round % 2 == 0).then_some(1.0));
        let plan = engine.plan_of_film(&frames, 30, Some(read(&view)), (160, 90));
        let plan = pollster::block_on(plan).unwrap().unwrap().0.rgba;
        assert!(plan != before);
        plans.insert(plan);
        assert!(filmed(&mut engine) == before, "{view}");
    }
    assert!(plans.len() > 20, "{}", plans.len());
}

/// Ten thousand boxes in a scene, anywhere up to a hundred metres away.
fn crowd(engine: &mut Engine) -> SceneId {
    let scene = open(engine, &drop("box", [0.0, 1.0, 0.0], ""));
    let one = engine.project.placements.values().next().unwrap().clone();
    let mut dice = Dice(5);
    let project = Arc::make_mut(&mut engine.project);
    for n in 1..10_000 {
        let mut next = one.clone();
        next.1.id = PlacementId::new(n, [3; 10]);
        let p = [(); 3].map(|()| dice.roll(-100.0, 100.0));
        next.1.at.p = kino_document::Value::Fixed(p);
        project.placements.insert(next.1.id, next);
    }
    scene
}

/// However much there is, there are not too many names, and never without what is chosen.
#[test]
fn the_most_important_names_are_in_a_plan() {
    let Some(mut engine) = engine() else { return };
    let scene = crowd(&mut engine);
    let is = engine.moment(scene, Through::Camera(None), Time::default());
    let mut dice = Dice(8);
    for round in 0..60 {
        let turned = [dice.roll(0.0, 89.0), dice.roll(-180.0, 180.0)];
        let across = kino_math::pow(10.0, dice.roll(0.0, 3.0));
        let cut = (round % 2 == 0).then(|| dice.roll(-50.0, 50.0));
        let mut camera = camera_of(
            &Project::default(),
            &read(&eye([0.0; 3], across, turned, cut)),
        )
        .unwrap();
        is.fit(&mut camera);
        // One whose middle is in the picture is chosen.
        let edge = 0.01 + 2.0 / across;
        let is_seen = |thing: &&kino_frame::Thing| {
            let at = camera.point(thing.place.at, ASPECT).unwrap();
            at.iter().all(|x| (edge..1.0 - edge).contains(x))
                && cut.is_none_or(|cut| thing.place.at[1] < cut - 1.0)
        };
        let seen: Vec<_> = is
            .moment
            .all()
            .filter(is_seen)
            .map(|is| is.number)
            .collect();
        let chosen = seen.get(seen.len() / 2).map(|number| vec![*number]);
        let chosen = chosen.unwrap_or_default();
        let marks = is.marks(&engine.project, Vec::new(), &chosen, (&camera, ASPECT));
        let first = marks.names.first().map(|is| is.placement);
        if let [number] = chosen[..] {
            assert_eq!(first, Some(is.numbers[number as usize]));
        }
        assert!(marks.names.len() <= 200 && marks.names.len() >= seen.len().min(9) / 3);
        for one in &marks.names {
            let at = camera.point(one.p, ASPECT).unwrap();
            assert!(at.iter().all(|x| (0.0..1.0).contains(x)), "{at:?}");
            assert!(cut.is_none_or(|cut| one.p[1] < cut + 2.0));
            // From one corner to the other they are more than two metres and less than three.
            if !(200.0..300.0).contains(&across) {
                assert_eq!(one.dot, across > 250.0, "{across}");
            }
        }
        // And as many cameras, of which nobody could tell one from the other.
        let all = is.moment.all().map(|thing| kino_evaluate::Unseen {
            placement: is.numbers[thing.number as usize],
            p: thing.place.at,
            camera: None,
        });
        let marks = is.marks(&engine.project, all.collect(), &[], (&camera, ASPECT));
        assert!(marks.unseen.len() <= 200);
        for one in &marks.unseen {
            let is_named = marks.names.iter().any(|is| is.placement == one.placement);
            assert!(is_named || marks.unseen.len() < 200);
        }
    }
}

/// A camera is nowhere in a picture, and in a plan a hand can take it all the same.
#[test]
fn a_camera_is_taken_in_a_plan() {
    let Some(mut engine) = engine() else { return };
    let files = run_file(&Files::new(), TWO_SHOTS).unwrap();
    engine.open(&files.files).unwrap();
    let scene = *engine.project.scenes.keys().next().unwrap();
    let cameras: Vec<_> = {
        let kept = &mut *engine.kept.borrow_mut();
        let all = kino_evaluate::unseen(kept, &engine.project, (scene, Time::default()));
        all.into_iter().filter(|is| is.camera.is_some()).collect()
    };
    assert_eq!(cameras.len(), 2);
    for one in cameras {
        for (turned, cut, is_there) in [
            ([0.0; 2], None, true),
            ([50.0, 30.0], Some(100.0), true),
            ([0.0; 2], Some(one.p[1] - 0.1), false),
        ] {
            let [x, y, z] = one.p;
            let view = eye([x + 1.0, y, z], 20.0, turned, cut);
            let spot = camera_of(&Project::default(), &read(&view))
                .unwrap()
                .point(one.p, ASPECT);
            let [x, y] = spot.unwrap();
            // Next to the middle of its dot.
            let first = hits(&mut engine, scene, &view, [x + 0.005, y]);
            assert_eq!(first.first() == Some(&one.placement), is_there, "{first:?}");
        }
        // In what is filmed it is as it was.
        let [x, y, z] = one.p;
        let view = format!(r#"{{"p":[{x},{y},{}],"q":[0,0,0,1]}}"#, z + 2.0);
        let all = hits(&mut engine, scene, &view, [0.5, 0.5]);
        assert!(!all.contains(&one.placement));
    }
}

/// `cargo nextest run -p kino_engine --release --run-ignored only --no-capture a_plan_of_ten`
#[test]
fn who_looks_around_sees_it_as_bright_as_before() {
    let Some(mut engine) = engine() else { return };
    let files = run_file(&Files::new(), TWO_SHOTS).unwrap().files;
    engine.open(&files).unwrap();
    let scene = *engine.project.scenes.keys().next().unwrap();
    let ev = |engine: &mut Engine, brighter: f64| {
        let view = read(&format!(
            r#"{{"p":[0,2,9],"q":[0,0,0,1],"lens":35,"brighter":{brighter}}}"#
        ));
        let is = engine.moment(scene, Through::View(view), Time::default());
        is.moment.ev - is.moment.camera.ev
    };
    for brighter in [0.0, 2.0, -3.5] {
        assert!((ev(&mut engine, brighter) - brighter).abs() < 1e-9);
    }
}

#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn a_plan_of_ten_thousand_is_ready_quickly() {
    let Some(mut engine) = engine() else { return };
    let scene = crowd(&mut engine);
    let is = engine.moment(scene, Through::Camera(None), Time::default());
    let mut took = [[0.0; 20]; 2];
    for n in 0..20 {
        let begun = std::time::Instant::now();
        let kept = &mut *engine.kept.borrow_mut();
        let view = above(kept, &engine.project, scene, DOWN, 1.5);
        let mut camera = camera_of(&Project::default(), &view).unwrap();
        is.fit(&mut camera);
        assert_eq!(is.plain(&engine.project, camera).all().count(), 10_000);
        took[0][n] = begun.elapsed().as_secs_f64() * 1000.0;
        let begun = std::time::Instant::now();
        let unseen = kino_evaluate::unseen(kept, &engine.project, (scene, Time::default()));
        let marks = is.marks(&engine.project, unseen, &[], (&camera, 1.5));
        assert_eq!(marks.names.len(), 200);
        took[1][n] = begun.elapsed().as_secs_f64() * 1000.0;
    }
    for (what, took) in ["the plan", "what is over it"].into_iter().zip(&mut took) {
        took.sort_by(f64::total_cmp);
        println!("{what}: {:.1} ms, at the most {:.1} ms", took[10], took[19]);
    }
    assert!(took[0][10] < 5.0 && took[1][10] < 3.0);
}

/// Something made of several parts is one thing, and nobody reads its name twice.
#[test]
fn nothing_has_its_name_twice_in_a_plan() {
    let Some(mut engine) = engine() else { return };
    let files = run_file(
        &Files::new(),
        include_str!("../../../../tests/commands/example.txt"),
    );
    engine.open(&files.unwrap().files).unwrap();
    let scene = *engine.project.scenes.keys().next().unwrap();
    let parts = |is: &kino_evaluate::SceneMoment| is.moment.all().filter(|one| one.seen).count();
    for (across, turned) in [
        (8.0, [0.0; 2]),
        (30.0, [40.0, 20.0]),
        (120.0, [0.0; 2]),
        (600.0, [60.0, -70.0]),
    ] {
        for second in [0, 5, 12] {
            let t = Time::from_flicks(second * 705_600_000);
            let is = engine.moment(scene, Through::Camera(None), t);
            assert!(parts(&is) > is.numbers.len());
            let view = read(&eye([0.0; 3], across, turned, None));
            let mut camera = camera_of(&Project::default(), &view).unwrap();
            is.fit(&mut camera);
            let marks = is.marks(&engine.project, Vec::new(), &[], (&camera, ASPECT));
            let mut named: Vec<_> = marks.names.iter().map(|one| one.placement).collect();
            let all = named.len();
            named.sort();
            named.dedup();
            assert!(all > 0 && named.len() == all, "{across} {second}: {all}");
        }
    }
}
