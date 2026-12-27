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
    let picture = pass.numbers(&engine.gpu, SIZE, &is.moment, &engine.meshes);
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

/// `cargo nextest run -p kino_engine --release --run-ignored only --no-capture a_plan_of_ten`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn a_plan_of_ten_thousand_is_ready_quickly() {
    let Some(mut engine) = engine() else { return };
    let scene = open(&mut engine, &drop("box", [0.0, 1.0, 0.0], ""));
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
    let is = engine.moment(scene, Through::Camera(None), Time::default());
    let mut took = [0.0; 20];
    for one in &mut took {
        let begun = std::time::Instant::now();
        let kept = &mut *engine.kept.borrow_mut();
        let view = above(kept, &engine.project, scene, DOWN, 1.5);
        let mut camera = camera_of(&view).unwrap();
        is.fit(&mut camera);
        assert_eq!(is.plain(&engine.project, camera).all().count(), 10_000);
        *one = begun.elapsed().as_secs_f64() * 1000.0;
    }
    took.sort_by(f64::total_cmp);
    println!("{:.1} ms, at the most {:.1} ms", took[10], took[19]);
    assert!(took[10] < 5.0);
}
