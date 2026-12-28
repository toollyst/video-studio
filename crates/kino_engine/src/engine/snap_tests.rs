//! What is moved meets others exactly.

use kino_math::{Quat, add, length, subtract};

use super::choose_tests::{Dice, drop, engine, open};
use super::*;

/// How large the box is. It stands on the middle of its lowest side.
const BOX: [f64; 3] = [1.6, 1.2, 1.2];

/// Where it is then, on what it met and whether that was the middle.
type Is = ([f64; 3], Vec<(PlacementId, bool)>);

fn snap(engine: &mut Engine, these: &[PlacementId], to: [f64; 3], more: &str) -> Is {
    let scene = *engine.project.scenes.keys().next().unwrap();
    let these: Vec<_> = these.iter().map(|id| format!("\"{id}\"")).collect();
    let these = these.join(",");
    let said = engine.ask(&format!(
        r#"{{"name":"view.snap","args":{{"placements":[{these}],"scene":"{scene}","t":0,"to":{to:?}{more}}}}}"#
    ));
    let is = Json::read(&said, 1).unwrap();
    assert!(is.get("refused").is_none(), "{said}");
    let p = is.get("p").unwrap().clone().to().unwrap();
    let Some(kino_document::Is::List(met)) = is.get("met").map(|met| met.is.clone()) else {
        panic!("{said}")
    };
    let met = met.iter().map(|met| {
        let on: String = met.get("placement").unwrap().clone().to().unwrap();
        let middle: bool = met.get("middle").unwrap().clone().to().unwrap();
        (PlacementId::parse(&on).unwrap(), middle)
    });
    (p, met.collect())
}

/// Those that were dropped, in this order.
fn all(engine: &Engine) -> Vec<PlacementId> {
    let mut all: Vec<_> = engine.project.placements.values().collect();
    all.sort_by(|a, b| a.1.order.cmp(&b.1.order));
    all.iter().map(|one| one.1.id).collect()
}

fn near(a: [f64; 3], b: [f64; 3]) {
    assert!(length(subtract(a, b)) < 1e-6, "{a:?} {b:?}");
}

const LEVEL: &str = r#","near":0.1,"things":true,"flat":[0,1,0]"#;

/// Two boxes that are turned in the same way, one beside the other, at one of its corners.
#[test]
fn corners_meet_exactly_however_both_are_turned() {
    let Some(mut engine) = engine() else { return };
    let mut dice = Dice(59);
    for _ in 0..200 {
        let turn = Quat::about([0.0, 1.0, 0.0], dice.roll(-3.0, 3.0)).unwrap();
        let q = format!(r#","q":{:?}"#, turn.0);
        let at = [
            dice.roll(-9.0, 9.0),
            dice.roll(0.0, 2.0),
            dice.roll(-9.0, 9.0),
        ];
        // As it is kept.
        let at = at.map(|x| (x * 1e6).round() / 1e6);
        let lines = drop("box", at, &q) + &drop("box", [0.0, 0.0, 20.0], &q);
        open(&mut engine, &lines);
        let [other, it] = all(&engine)[..] else {
            panic!()
        };
        let [x, z] = [0, 2].map(|i| BOX[i] * dice.roll(0.0, 1.0).signum());
        // Its corner is where one of the other is, on this side or on that.
        let side = if dice.roll(0.0, 1.0) < 0.5 { 0.0 } else { z };
        let is = add(at, turn.turn([x, 0.0, side]));
        let off = [dice.roll(-0.06, 0.06), 0.0, dice.roll(-0.06, 0.06)];
        let (p, met) = snap(&mut engine, &[it], add(is, off), LEVEL);
        near(p, is);
        assert_eq!(met, [(other, false), (other, false)]);
    }
}

/// Between things and steps the thing comes first, in every direction by itself.
#[test]
fn it_goes_in_steps_where_it_meets_nothing() {
    let Some(mut engine) = engine() else { return };
    let lines = drop("box", [0.13, 0.0, 0.0], "") + &drop("box", [9.0, 0.0, 9.0], "");
    open(&mut engine, &lines);
    let [other, it] = all(&engine)[..] else {
        panic!()
    };
    let grid = format!(r#"{LEVEL},"grid":0.5"#);
    // Its side meets the side of the other one, and along z it goes to a step.
    let (p, met) = snap(&mut engine, &[it], [1.70, 0.2, 0.41], &grid);
    near(p, [1.73, 0.2, 0.5]);
    assert_eq!(met, [(other, false)]);
    // Far from everything both are steps, and its height is not touched.
    let (p, met) = snap(&mut engine, &[it], [-7.2, 0.3, 6.9], &grid);
    near(p, [-7.0, 0.3, 7.0]);
    assert_eq!(met, []);
    // Without steps it stays there.
    let (p, _) = snap(&mut engine, &[it], [-7.2, 0.3, 6.9], LEVEL);
    near(p, [-7.2, 0.3, 6.9]);
    // Only up: on top of the other one.
    let up = r#","near":0.1,"things":true,"along":[0,1,0]"#;
    let (p, met) = snap(&mut engine, &[it], [0.4, 1.24, 0.3], up);
    near(p, [0.4, 1.2, 0.3]);
    assert_eq!(met, [(other, false)]);
    // The middles count too.
    let (p, met) = snap(&mut engine, &[it], [3.0, 1.4, 0.03], LEVEL);
    near(p, [3.0, 1.4, 0.0]);
    assert_eq!(met.len(), 1);
}

/// What goes along with it goes with it and is nothing that it meets, and several are one.
#[test]
fn several_are_one_and_do_not_meet_themselves() {
    let Some(mut engine) = engine() else { return };
    let lines = drop("box", [0.0, 0.0, 0.0], "")
        + &drop("box", [9.0, 0.0, 9.0], "")
        + &drop("box", [11.0, 0.0, 9.0], "");
    open(&mut engine, &lines);
    let [other, a, b] = all(&engine)[..] else {
        panic!()
    };
    // The second one is two meters farther along x, so its side is what meets.
    let (p, met) = snap(&mut engine, &[a, b], [-3.63, 0.0, 6.0], LEVEL);
    near(p, [-3.6, 0.0, 6.0]);
    assert_eq!(met, [(other, false)]);
}

/// However it is turned and wherever it goes, no number is broken, and it goes no farther than
/// the way that counts as near, or half of a step.
#[test]
fn it_never_goes_far() {
    let Some(mut engine) = engine() else { return };
    let mut dice = Dice(5);
    let names = [
        "box", "ball", "pillar", "roof", "sheet", "post", "steps", "slope", "goal",
    ];
    let mut lines = drop("floor", [0.0; 3], "");
    for name in names.iter().cycle().take(40) {
        let q = Quat::about([(); 3].map(|()| dice.roll(-1.0, 1.0)), dice.roll(-3.0, 3.0));
        let p = [
            dice.roll(-4.0, 4.0),
            dice.roll(0.0, 3.0),
            dice.roll(-4.0, 4.0),
        ];
        lines += &drop(name, p, &format!(r#","q":{:?}"#, q.unwrap().0));
    }
    open(&mut engine, &lines);
    let these = all(&engine);
    let mut meets = 0;
    for round in 0..500 {
        let it = these[1 + round % 40];
        let to = [
            dice.roll(-5.0, 5.0),
            dice.roll(0.0, 3.0),
            dice.roll(-5.0, 5.0),
        ];
        let (p, met) = snap(&mut engine, &[it], to, r#","near":0.05,"things":true"#);
        meets += met.len();
        let far = length(subtract(p, to));
        assert!(far <= 0.05 * 3_f64.sqrt() + 1e-5, "{far} {p:?} {to:?}");
        let (p, _) = snap(&mut engine, &[it], to, r#","near":0.05,"grid":0.1"#);
        for x in p {
            assert!((x * 10.0 - (x * 10.0).round()).abs() < 1e-5, "{p:?}");
        }
    }
    assert!(meets > 200, "{meets}");
}

/// How long it takes in a scene of many things: `cargo test --release -- --ignored among_many`.
#[test]
#[ignore = "it measures"]
#[allow(clippy::disallowed_methods)]
fn among_many() {
    let Some(mut engine) = engine() else { return };
    let mut dice = Dice(59);
    let names = ["box", "ball", "steps", "post"];
    let mut lines = String::new();
    for name in names.iter().cycle().take(10_000) {
        let q = Quat::about([(); 3].map(|()| dice.roll(-1.0, 1.0)), dice.roll(-3.0, 3.0));
        let p = [(); 3].map(|()| dice.roll(-30.0, 30.0));
        lines += &drop(name, p, &format!(r#","q":{:?}"#, q.unwrap().0));
    }
    open(&mut engine, &lines);
    let it = all(&engine)[5];
    for _ in 0..5 {
        let to = [(); 3].map(|()| dice.roll(-20.0, 20.0));
        let begin = std::time::Instant::now();
        let (_, met) = snap(&mut engine, &[it], to, r#","near":0.05,"things":true"#);
        println!("{:?} {}", begin.elapsed(), met.len());
    }
}
