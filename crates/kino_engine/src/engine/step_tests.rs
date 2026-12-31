//! Where something goes that is told to go to a point of a picture.

use kino_math::{Quat, cross, subtract, unit};

use super::choose_tests::{Dice, drop, engine, open};
use super::*;

const ASPECT: f64 = 16.0 / 9.0;

fn ask(engine: &mut Engine, name: &str, args: &str) -> Json {
    let said = engine.ask(&format!(r#"{{"name":"{name}","args":{{{args}}}}}"#));
    let is = Json::read(&said, 1).unwrap();
    assert!(is.get("refused").is_none(), "{name} {args} {said}");
    is
}

fn three(is: &Json, name: &str) -> [f64; 3] {
    is.get(name).unwrap().clone().to().unwrap()
}

fn look(from: [f64; 3], to: [f64; 3]) -> String {
    let back = unit(subtract(from, to)).unwrap();
    let right = unit(cross([0.0, 1.0, 0.0], back)).unwrap();
    let q = Quat::from_axes([right, cross(back, right), back]).unwrap();
    format!(r#"{{"p":{from:?},"q":{:?}}}"#, q.0)
}

/// The one that was dropped as number `n`.
fn nth(engine: &Engine, n: usize) -> PlacementId {
    let mut all: Vec<_> = engine.project.placements.values().collect();
    all.sort_by(|a, b| a.1.order.cmp(&b.1.order));
    all[n].1.id
}

fn near(a: [f64; 3], b: [f64; 3]) {
    let off = subtract(a, b);
    assert!(off.iter().all(|x| x.abs() < 1e-4), "{a:?} {b:?}");
}

/// Where nothing is, it stays as high as before, wherever that is pressed.
#[test]
fn in_the_air_it_stays_as_high_and_is_never_refused() {
    let Some(mut engine) = engine() else { return };
    let lines = drop("box", [1.0, 2.5, 0.0], "");
    let scene = open(&mut engine, &lines);
    let (id, mut dice) = (nth(&engine, 0), Dice(57));
    let mut from = [1.0, 2.5, 0.0];
    for round in 0..1000 {
        let eye = [(-12.0, 12.0), (-3.0, 9.0), (-12.0, 12.0)].map(|(a, b)| dice.roll(a, b));
        let to = [(); 3].map(|()| dice.roll(-20.0, 20.0));
        let view = if round % 5 == 0 {
            let q = Quat::about([1.0, 0.0, 0.0], -dice.roll(10.0, 90.0).to_radians()).unwrap();
            format!(r#"{{"p":{eye:?},"q":{:?},"across":30}}"#, q.0)
        } else {
            look(eye, to)
        };
        let spot = [(); 2].map(|()| dice.roll(0.0, 1.0));
        let args = format!(
            r#""placement":"{id}","scene":"{scene}","t":0,"view":{view},"point":{spot:?},"aspect":{ASPECT},"from":{from:?}"#
        );
        let is = ask(&mut engine, "view.step", &args);
        let p = three(&is, "p");
        assert_eq!((p, p[1]), (three(&is, "at"), 2.5), "{round}");
        assert!(p.iter().all(|x| x.is_finite()));
        from = p;
    }
}

/// A box on a floor beside a table: onto the table, and at the second press onto the floor below.
#[test]
fn it_stands_on_what_is_pressed_and_then_on_what_is_behind_that() {
    let Some(mut engine) = engine() else { return };
    let lines = drop("floor", [0.0; 3], "")
        + &drop("box", [0.0, 2.0, 0.0], ",\"s\":[4,0.2,4]")
        + &drop("box", [6.0, 0.0, 0.0], "")
        + &drop("ball", [6.0, 1.5, 0.0], "");
    let scene = open(&mut engine, &lines);
    let id = nth(&engine, 2);
    let (table, floor) = (nth(&engine, 1), nth(&engine, 0));
    // The box is 1.2 meters high, and where it stands is its lowest.
    let to = [0.0, 2.24, 0.0];
    let view = look([0.0, 12.0, 4.0], to);
    let args = |nth: i64| {
        format!(
            r#""placement":"{id}","scene":"{scene}","t":0,"view":{view},"point":[0.5,0.5],"aspect":{ASPECT},"nth":{nth}"#
        )
    };
    let on = |is: &Json| is.get("on").unwrap().is.text().unwrap().to_owned();
    let is = ask(&mut engine, "view.step", &args(0));
    assert_eq!(on(&is), table.to_string());
    near(three(&is, "p"), to);
    let is = ask(&mut engine, "view.step", &args(1));
    assert_eq!(on(&is), floor.to_string());
    let p = three(&is, "p");
    assert!(p[1].abs() < 1e-4 && p[2] < 0.0, "{p:?}");
    assert_eq!(
        ask(&mut engine, "view.step", &args(2)),
        ask(&mut engine, "view.step", &args(0))
    );
    // It is never in its own way, and beside a wall it is not in that.
    let view = look([-10.0, 0.25, 0.0], [6.0, 0.25, 0.0]);
    let args = format!(
        r#""placement":"{table}","scene":"{scene}","t":0,"view":{view},"point":[0.5,0.5],"aspect":{ASPECT}"#
    );
    let is = ask(&mut engine, "view.step", &args);
    assert_eq!(on(&is), id.to_string());
    let p = three(&is, "p");
    // The box is 1.6 meters wide, and the table four times that.
    assert!((p[0] - (6.0 - 0.8 - 3.2)).abs() < 1e-4, "{p:?}");
}

/// Whoever is told to go to a house walks there, and does not go up its wall.
#[test]
fn what_stands_goes_to_the_foot_of_a_wall_and_what_flies_to_the_point() {
    let Some(mut engine) = engine() else { return };
    let lines = drop("floor", [0.0; 3], "")
        + &drop("box", [0.0, 0.0, -3.0], ",\"s\":[2,3,0.5]")
        + &drop("box", [2.0, 0.0, 3.0], "")
        + &drop("box", [-2.0, 1.0, 3.0], "")
        + &drop("box", [1.2, 0.0, -2.0], ",\"s\":[0.5,0.5,1]");
    let scene = open(&mut engine, &lines);
    let (wall, walks, flies) = (nth(&engine, 1), nth(&engine, 2), nth(&engine, 3));
    let mut step = |id: PlacementId, to: [f64; 3], more: &str| {
        let view = look([to[0], to[1], 9.0], to);
        let args = format!(
            r#""placement":"{id}","scene":"{scene}","t":0,"view":{view},"point":[0.5,0.5],"aspect":{ASPECT}{more}"#
        );
        let is = ask(&mut engine, "view.step", &args);
        assert_eq!(
            is.get("on").unwrap().is.text(),
            Some(&*wall.to_string()),
            "{is:?}"
        );
        three(&is, "at")
    };
    let to = [-1.0, 2.2, -2.7];
    let (ground, high) = (step(walks, to, ""), step(flies, to, ""));
    assert!(ground[1].abs() < 1e-4, "{ground:?}");
    assert!((high[1] - 2.2).abs() < 1e-4, "{high:?}");
    near([ground[0], 0.0, ground[2]], [high[0], 0.0, high[2]]);
    // It counts where it comes from, and not where it is now.
    let up = step(walks, to, r#","from":[0,1.5,3]"#);
    near(up, high);
    let down = step(flies, to, r#","from":[0,0,3]"#);
    near(down, ground);
    // There is something before the wall on which it stands then.
    let on = step(walks, [1.2, 2.2, -2.7], "");
    assert!((on[1] - 0.6).abs() < 1e-4, "{on:?}");
}
