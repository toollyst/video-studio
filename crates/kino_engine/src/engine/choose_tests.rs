//! What a hand takes in a picture is what the picture shows there.

use std::collections::BTreeSet;

use super::*;
use crate::run_file;

const SHAPES: &str = include_str!("../../../../tests/commands/shapes.txt");
const SIZE: [u32; 2] = [480, 270];
const ASPECT: f64 = 480.0 / 270.0;

/// The same numbers every time.
pub(super) struct Dice(pub u64);

impl Dice {
    pub(super) fn roll(&mut self, from: f64, to: f64) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        from + (to - from) * (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }
}

pub(super) fn engine() -> Option<Engine> {
    match pollster::block_on(Engine::start()) {
        Ok(engine) => Some(engine),
        Err(GpuError::NoCard(_)) if std::env::var_os("KINO_GPU").is_none() => None,
        Err(e) => panic!("{e}"),
    }
}

/// A scene with these lines, and the names of the shapes that they can drop there.
pub(super) fn open(engine: &mut Engine, lines: &str) -> SceneId {
    let begin = SHAPES.split("placement.drop").next().unwrap();
    let files = run_file(&Files::new(), &format!("{begin}{lines}")).unwrap();
    engine.open(&files.files).unwrap();
    *engine.project.scenes.keys().next().unwrap()
}

pub(super) fn drop(name: &str, p: [f64; 3], rest: &str) -> String {
    format!("placement.drop {{\"scene\":\"$set\",\"entity\":\"${name}\",\"p\":{p:?}{rest}}}\n")
}

/// All that is named in an answer, in its order.
pub(super) fn placements(said: &str) -> Vec<PlacementId> {
    let ids = said.split("pl_").skip(1);
    ids.map(|rest| PlacementId::parse(&format!("pl_{}", &rest[..26])).unwrap())
        .collect()
}

fn pick(engine: &mut Engine, scene: SceneId, [x, y]: [f64; 2], rest: &str) -> Vec<PlacementId> {
    let said = engine.ask(&format!(
        r#"{{"name":"view.pick","args":{{"scene":"{scene}","t":0,"view":{VIEW},"point":[{x},{y}],"aspect":{ASPECT}{rest}}}}}"#
    ));
    assert!(said.contains("\"hits\""), "{said}");
    placements(&said)
}

fn in_box(engine: &mut Engine, scene: SceneId, part: [f64; 4], rest: &str) -> Vec<PlacementId> {
    let said = pollster::block_on(engine.in_box(&format!(
        r#"{{"name":"view.inBox","args":{{"scene":"{scene}","t":0,"view":{VIEW},"box":{part:?},"size":{SIZE:?}{rest}}}}}"#
    )));
    let said = said.unwrap();
    assert!(said.contains("\"placements\""), "{said}");
    placements(&said)
}

/// Nine meters before the middle, and straight ahead.
const VIEW: &str = r#"{"p":[0,1,9],"q":[0,0,0,1]}"#;

/// How a hand and a picture tell what is at a point: the same, but for the edges.
#[test]
fn a_hand_takes_what_the_picture_shows() {
    let Some(mut engine) = engine() else { return };
    let mut dice = Dice(50);
    let names = [
        "box", "ball", "pillar", "roof", "sheet", "post", "steps", "slope",
    ];
    let mut same = 0;
    for _ in 0..20 {
        let mut lines = drop("floor", [0.0, -1.0, 0.0], "");
        for n in 0..30 {
            let p = [
                dice.roll(-5.0, 5.0),
                dice.roll(-1.0, 3.0),
                dice.roll(-6.0, 4.0),
            ];
            let q = [0; 4].map(|_| dice.roll(-1.0, 1.0));
            let s = [0; 3].map(|_| dice.roll(0.3, 1.2));
            lines += &drop(names[n % 8], p, &format!(",\"q\":{q:?},\"s\":{s:?}"));
        }
        let scene = open(&mut engine, &lines);
        let through = Through::View(Json::read(VIEW, 1).unwrap().to().unwrap());
        let is = engine.moment(scene, through, Time::default());
        let mut pass = Drawing::new(&engine.gpu).scene;
        let picture = pass.numbers(
            &engine.gpu,
            SIZE,
            &is.moment,
            &engine.meshes,
            &engine.album.borrow().on_card,
        );
        let picture = pollster::block_on(picture).unwrap();
        let points = picture.rgba.as_chunks::<4>().0;
        let number = |x: usize, y: usize| u32::from_le_bytes(points[y * 480 + x]) as usize;
        for _ in 0..500 {
            let [x, y] = [dice.roll(1.0, 479.0), dice.roll(1.0, 269.0)].map(|x| x as usize);
            let shown = number(x, y);
            if (0..9).any(|n| number(x + n % 3 - 1, y + n / 3 - 1) != shown) {
                continue;
            }
            let point = [(x as f64 + 0.5) / 480.0, (y as f64 + 0.5) / 270.0];
            let first = pick(&mut engine, scene, point, "").first().copied();
            assert_eq!(first, (shown > 0).then(|| is.numbers[shown - 1]), "{x} {y}");
            same += 1;
        }
    }
    assert!(same > 8_000, "{same}");
}

/// 37 are seen, and five are behind a wall. What only an editor shows is there too.
#[test]
fn a_box_has_all_that_is_in_it() {
    let Some(mut engine) = engine() else { return };
    let mut lines = String::new();
    for n in 0..36 {
        let at = [f64::from(n % 9) * 0.7 - 4.2, f64::from(n / 9) - 1.0, 0.0];
        lines += &drop("ball", at, ",\"s\":[0.3,0.3,0.3]");
    }
    // A wall, and what is behind it.
    lines += &drop("box", [3.4, 0.0, 1.0], ",\"s\":[1.2,2,0.1]");
    for n in 0..5 {
        let at = [3.0 + 0.2 * f64::from(n), 0.9, 0.0];
        lines += &drop("ball", at, ",\"s\":[0.2,0.2,0.2]");
    }
    let scene = open(&mut engine, &lines);
    let all: Vec<_> = engine.project.placements.keys().copied().collect();
    assert_eq!(all.len(), 42);
    let whole = [0.0, 0.0, 1.0, 1.0];
    let there = in_box(&mut engine, scene, whole, "");
    assert_eq!(there.len(), 37);
    assert!(there == all[..37]);
    let there = in_box(&mut engine, scene, whole, r#","covered":true"#);
    assert!(there == all);
    // The corners in any order, and only a part.
    let half = in_box(&mut engine, scene, [0.7, 1.0, 1.0, 0.0], "");
    assert!(half == [all[36]], "{half:?}");
    let half = in_box(
        &mut engine,
        scene,
        [0.7, 1.0, 1.0, 0.0],
        r#","covered":true"#,
    );
    assert!(half == all[36..]);
    let none = in_box(&mut engine, scene, [0.0, 0.0, 0.01, 0.01], "");
    assert!(none.is_empty());

    let point = drop("goal", [3.4, 1.0, -2.0], "");
    let scene = open(&mut engine, &format!("{lines}{point}"));
    let all: Vec<_> = engine.project.placements.keys().copied().collect();
    let half = in_box(&mut engine, scene, [0.7, 0.0, 1.0, 1.0], "");
    assert!(half == [all[36], all[42]], "{half:?}");
}

/// What a box finds is what is seen there at one point or another.
#[test]
fn a_box_has_what_its_points_show() {
    let Some(mut engine) = engine() else { return };
    let mut dice = Dice(51);
    let mut lines = String::new();
    for n in 0..60 {
        let p = [
            dice.roll(-5.0, 5.0),
            dice.roll(-1.5, 3.0),
            dice.roll(-9.0, 5.0),
        ];
        let name = ["box", "ball", "roof", "steps"][n % 4];
        lines += &drop(name, p, ",\"s\":[0.6,0.6,0.6]");
    }
    let scene = open(&mut engine, &lines);
    for _ in 0..40 {
        let [x, y] = [dice.roll(0.0, 0.8), dice.roll(0.0, 0.8)];
        let part = [x, y, x + dice.roll(0.02, 0.2), y + dice.roll(0.02, 0.2)];
        let there: BTreeSet<_> = in_box(&mut engine, scene, part, "").into_iter().collect();
        let behind = in_box(&mut engine, scene, part, r#","covered":true"#);
        let behind: BTreeSet<_> = behind.into_iter().collect();
        assert!(there.is_subset(&behind), "{there:?} {behind:?}");
        for _ in 0..60 {
            let point = [dice.roll(part[0], part[2]), dice.roll(part[1], part[3])];
            let hits = pick(&mut engine, scene, point, "");
            assert!(hits.iter().all(|id| behind.contains(id)));
            // Next to an edge of something, the middle of a point can show something else.
            let shown = [
                [0.0, 0.0],
                [0.003, 0.0],
                [-0.003, 0.0],
                [0.0, 0.005],
                [0.0, -0.005],
            ];
            let same = shown.iter().all(|by| {
                let near = [point[0] + by[0], point[1] + by[1]];
                pick(&mut engine, scene, near, "").first() == hits.first()
            });
            if let Some(first) = hits.first().filter(|_| same) {
                assert!(there.contains(first), "{first}");
            }
        }
    }
}

/// A floor is in every part of the picture that is below the horizon, however small that is.
#[test]
fn a_floor_is_behind_what_stands_on_it() {
    let Some(mut engine) = engine() else { return };
    let lines = drop("floor", [0.0, 0.0, 0.0], "") + &drop("box", [0.0, 0.0, 0.0], "");
    let scene = open(&mut engine, &lines);
    let all: Vec<_> = engine.project.placements.keys().copied().collect();
    let part = [0.48, 0.6, 0.52, 0.65];
    assert_eq!(in_box(&mut engine, scene, part, ""), [all[1]]);
    assert_eq!(in_box(&mut engine, scene, part, r#","covered":true"#), all);
}

/// Something in front that is pinned is in nobody's way, but can be asked for.
#[test]
fn what_is_pinned_can_be_passed_through() {
    let Some(mut engine) = engine() else { return };
    let lines = drop("box", [0.0, -2.0, 4.0], ",\"s\":[9,9,0.1]")
        + &drop("ball", [0.0, 0.0, 0.0], ",\"s\":[3,3,3]")
        + &drop("goal", [0.0, 1.0, 1.0], "");
    let scene = open(&mut engine, &lines);
    let all: Vec<_> = engine.project.placements.keys().copied().collect();
    let project = Arc::make_mut(&mut engine.project);
    for id in [&all[0], &all[2]] {
        project.placements.get_mut(id).unwrap().1.pinned = true;
    }
    let mut dice = Dice(52);
    for _ in 0..200 {
        let point = [dice.roll(0.42, 0.58), dice.roll(0.42, 0.58)];
        let far = kino_math::length([(point[0] - 0.5) * ASPECT, point[1] - 0.5, 0.0]);
        let with = pick(&mut engine, scene, point, "");
        assert_eq!(with[0], all[if far <= 1.0 / 60.0 { 2 } else { 0 }]);
        let without = pick(&mut engine, scene, point, r#","pinned":false"#);
        assert_eq!(without, [all[1]]);
    }
    let whole = [0.0, 0.0, 1.0, 1.0];
    assert!(in_box(&mut engine, scene, whole, "") == [all[0], all[2]]);
    let rest = r#","covered":true,"pinned":false"#;
    assert!(in_box(&mut engine, scene, whole, rest) == [all[1]]);
}

/// What is marked is seen on screen alone, and choosing leaves no trace.
#[test]
fn a_mark_is_in_no_file_and_in_no_picture_that_is_kept() {
    let Some(mut engine) = engine() else { return };
    let lines = drop("box", [0.0, 0.0, 0.0], "") + &drop("ball", [2.0, 0.0, 0.0], "");
    let scene = open(&mut engine, &lines);
    let all: Vec<_> = engine.project.placements.keys().copied().collect();
    let through = || Through::View(Json::read(VIEW, 1).unwrap().to().unwrap());
    let shown = |engine: &mut Engine| {
        let drawn = engine.picture_on_screen(scene, through(), Time::default(), 480, 270);
        pollster::block_on(drawn).unwrap().0
    };
    let kept = |engine: &mut Engine| {
        let moment = engine.moment(scene, through(), Time::default()).moment;
        pollster::block_on(engine.picture_of(&moment, 480, 270))
            .unwrap()
            .0
    };
    // The box goes behind the ball.
    let ids = r#""point":"pt_00000000000000000000000001","start":"pt_00000000000000000000000002","layer":"ly_00000000000000000000000003","take":"tk_00000000000000000000000004""#;
    let args = format!(
        r#""placement":"{}","t":1411200000,"p":[3,0,-4],{ids}"#,
        all[0]
    );
    let said = engine.run(&format!(
        r#"{{"name":"motion.setPointAt","by":"pe_me","args":{{{args}}}}}"#
    ));
    assert!(said.starts_with(r#"{"changed""#), "{said}");
    let (bare, files) = (shown(&mut engine), engine.project.to_files());
    assert!(kept(&mut engine) == bare);
    let steps = engine.ask(r#"{"name":"history.size"}"#);
    engine.mark(vec![all[1]], None);
    let marked = shown(&mut engine);
    assert!(marked != bare);
    assert!(kept(&mut engine) == bare);
    engine.mark(vec![all[1], all[0]], None);
    let with_way = shown(&mut engine);
    assert!(with_way != marked && kept(&mut engine) == bare);
    // A layer that is not one of its own changes nothing.
    engine.mark(
        vec![all[1], all[0]],
        LayerId::parse("ly_00000000000000000000000009"),
    );
    assert!(shown(&mut engine) == with_way);
    for n in 0..10_000 {
        engine.mark(vec![all[n % 2]], None);
    }
    assert!(engine.project.to_files() == files);
    assert_eq!(engine.ask(r#"{"name":"history.size"}"#), steps);
    engine.mark(Vec::new(), None);
    assert!(shown(&mut engine) == bare);
    // The way of what is not chosen is seen when somebody wants it.
    engine.show_paths(true);
    assert!(shown(&mut engine) != bare && kept(&mut engine) == bare);
    engine.show_paths(false);
    assert!(shown(&mut engine) == bare);
    engine.show_onion(Some(Onion { count: 3, every: 6 }));
    assert!(shown(&mut engine) != bare && kept(&mut engine) == bare);
    // The ball stands still.
    engine.mark(vec![all[1]], None);
    let marked_ball = shown(&mut engine);
    engine.show_onion(None);
    assert!(shown(&mut engine) == marked_ball);
}

/// Each ghost is what a new engine would show at that moment, and nothing is there twice.
#[test]
fn a_ghost_is_as_it_is_at_its_moment() {
    let Some(mut engine) = engine() else { return };
    let path = r#","p":[4,1,-2],"point":"pt_00000000000000000000000001","start":"pt_00000000000000000000000002","layer":"ly_00000000000000000000000003","take":"tk_00000000000000000000000004""#;
    let lines = drop("box", [0.0; 3], "") + &drop("ball", [2.0, 0.0, 0.0], "");
    let scene = open(&mut engine, &lines);
    let all: Vec<_> = engine.project.placements.keys().copied().collect();
    let run = |engine: &mut Engine, name: &str, args: &str| {
        let text = format!(r#"{{"name":"{name}","by":"pe_me","args":{{{args}}}}}"#);
        let said = engine.run(&text);
        assert!(said.starts_with(r#"{"changed""#), "{said}");
    };
    let moves = format!(r#""placement":"{}","t":705600000{path}"#, all[0]);
    run(&mut engine, "motion.setPointAt", &moves);
    let (view, second) = (
        || Through::View(Json::read(VIEW, 1).unwrap().to().unwrap()),
        Time::from_flicks(705_600_000),
    );
    engine.show_onion(Some(Onion {
        count: 3,
        every: 10,
    }));
    let half = Time::from_flicks(second.flicks() / 2);
    let now = engine.moment(scene, view(), half);
    let ghosts = engine.ghosts(&now, (scene, half), None);
    assert_eq!(ghosts.len(), 6);
    let colors: BTreeSet<_> = ghosts.iter().map(|ghost| ghost.color).collect();
    assert_eq!(colors.len(), 6);
    for (n, ghost) in ghosts.iter().enumerate() {
        let far = (n as i64 / 2 + 1) * 10 * 29_400_000 * if n % 2 == 0 { -1 } else { 1 };
        let then = Time::from_flicks(half.flicks() + far);
        let is = kino_evaluate::evaluate_scene(&engine.project, scene, None, then);
        // Before it goes and after it has come it stands, and that is seen once.
        let is_new = n < 4;
        assert_eq!(ghost.things.len(), usize::from(is_new), "{n}");
        assert!(
            ghost
                .things
                .iter()
                .all(|thing| is.moment.things.contains(thing))
        );
    }
    // What is inside of something that is chosen goes along with it.
    let inside = format!(r#""placement":"{}","parent":"{}""#, all[1], all[0]);
    run(&mut engine, "placement.setParent", &inside);
    engine.mark(vec![all[0]], None);
    let now = engine.moment(scene, view(), half);
    let count = |engine: &mut Engine| {
        let ghosts = engine.ghosts(&now, (scene, half), None);
        ghosts.iter().map(|ghost| ghost.things.len()).sum::<usize>()
    };
    assert_eq!(count(&mut engine), 8);
    engine.mark(vec![all[1]], None);
    assert_eq!(count(&mut engine), 4);
}

/// `cargo nextest run -p kino_engine --release --run-ignored only --no-capture a_press_finds`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn a_press_finds_its_thing_among_a_hundred_thousand() {
    let Some(mut engine) = engine() else { return };
    let scene = open(&mut engine, &drop("box", [0.0, 1.0, 0.0], ""));
    let one = engine.project.placements.values().next().unwrap().clone();
    let mut dice = Dice(5);
    let project = std::sync::Arc::make_mut(&mut engine.project);
    for n in 1..=100_000 {
        let mut next = one.clone();
        next.1.id = PlacementId::new(n, [3; 10]);
        let p = [(); 3].map(|()| dice.roll(-100.0, 100.0));
        next.1.at.p = kino_document::Value::Fixed(p);
        project.placements.insert(next.1.id, next);
    }
    // The first is what a page has always behind it: it has asked what is below the mouse.
    pick(&mut engine, scene, [0.5, 0.5], "");
    let (mut took, mut met, mut within) = ([0.0; 100], 0, 0);
    for one in &mut took {
        let at = [dice.roll(0.0, 1.0), dice.roll(0.0, 1.0)];
        let begun = std::time::Instant::now();
        met += pick(&mut engine, scene, at, "").len();
        *one = begun.elapsed().as_secs_f64() * 1000.0;
    }
    took.sort_by(f64::total_cmp);
    let mut boxes = [0.0; 5];
    for one in &mut boxes {
        let begun = std::time::Instant::now();
        let part = [0.4, 0.4, 0.6, 0.6];
        within = in_box(&mut engine, scene, part, r#","covered":true"#).len();
        *one = begun.elapsed().as_secs_f64() * 1000.0;
    }
    println!(
        "{:.1} ms, at the most {:.1} ms, {met} met",
        took[50], took[99]
    );
    println!("{within} in a box, {boxes:.1?} ms");
    assert!(took[50] < 50.0);
}
