//! Where something comes to be that a hand lets go of in a picture.

use kino_evaluate::apply;
use kino_math::{Quat, add, cross, dot, subtract, unit};

use super::choose_tests::{Dice, drop, engine, open};
use super::*;

const ASPECT: f64 = 16.0 / 9.0;
const NEW: &str = "pl_0000000000000000000000000z";
const NAMES: [&str; 7] = ["box", "ball", "pillar", "roof", "post", "steps", "slope"];

const CALLED: [&str; 8] = [
    "Box", "Ball", "Cylinder", "Cone", "Capsule", "Stairs", "Ramp", "Floor",
];

fn run(engine: &mut Engine, name: &str, args: &str) {
    let command = format!(r#"{{"name":"{name}","args":{args},"by":"pe_me"}}"#);
    let said = engine.run(&command);
    assert!(said.starts_with(r#"{"changed""#), "{command} {said}");
}

fn ask(engine: &mut Engine, name: &str, args: &str) -> Json {
    let said = engine.ask(&format!(r#"{{"name":"{name}","args":{{{args}}}}}"#));
    let is = Json::read(&said, 1).unwrap();
    assert!(is.get("refused").is_none(), "{name} {args} {said}");
    is
}

fn point(is: &Json, name: &str) -> [f64; 3] {
    is.get(name).unwrap().clone().to().unwrap()
}

/// From a place to another one.
fn look(from: [f64; 3], to: [f64; 3]) -> String {
    let back = unit(subtract(from, to)).unwrap();
    let right = unit(cross([0.0, 1.0, 0.0], back)).unwrap();
    let q = Quat::from_axes([right, cross(back, right), back]).unwrap();
    format!(r#"{{"p":{from:?},"q":{:?}}}"#, q.0)
}

fn entity(engine: &Engine, name: &str) -> EntityId {
    let mut all = engine.project.entities.values();
    let is = |one: &&kino_document::Entity| one.name == name;
    all.find(is).unwrap().id
}

/// Every point of what was put there, in the scene.
fn points(engine: &mut Engine, scene: SceneId) -> Vec<[f64; 3]> {
    let is = engine.moment(scene, Through::Camera(None), Time::default());
    let new = PlacementId::parse(NEW).unwrap();
    let own = |thing: &&kino_frame::Thing| is.numbers[thing.number as usize] == new;
    let thing = is.moment.all().find(own).unwrap();
    let turn = thing.place.turn.columns();
    let solid = kino_mesh::Solid::new(is.shape(thing.mesh).unwrap().drawn());
    let at = |p: &[f32; 3]| add(thing.place.at, apply(&turn, p.map(f64::from)));
    solid.points().iter().map(at).collect()
}

/// While a hand holds it, it is where it will be, and is never in its own way. It lands wherever
/// the hand is, also at the edges and in the sky.
#[test]
fn what_a_hand_lets_go_of_is_where_it_was_seen() {
    let Some(mut engine) = engine() else { return };
    let mut dice = Dice(52);
    let mut lines = drop("floor", [0.0; 3], "") + &drop("box", [0.0, 7.0, 0.0], ",\"s\":[9,1,9]");
    for n in 0..40 {
        let p = [(-8.0, 8.0), (0.0, 5.0), (-8.0, 8.0)].map(|(a, b)| dice.roll(a, b));
        let q = [0; 4].map(|_| dice.roll(-1.0, 1.0));
        lines += &drop(NAMES[n % 7], p, &format!(",\"q\":{q:?}"));
    }
    let scene = open(&mut engine, &lines);
    let before = engine.project.clone();
    let mut sides = [0; 4];
    for round in 0..1000 {
        let from = [(-12.0, 12.0), (0.5, 9.0), (-12.0, 12.0)].map(|(a, b)| dice.roll(a, b));
        let view = if round % 5 == 0 {
            let q = Quat::about([1.0, 0.0, 0.0], -dice.roll(0.0, 90.0).to_radians());
            let across = dice.roll(1.0, 60.0);
            format!(
                r#"{{"p":{from:?},"q":{:?},"across":{across}}}"#,
                q.unwrap().0
            )
        } else {
            let to = [(); 3].map(|()| dice.roll(-4.0, 4.0));
            look(from, to)
        };
        let edge = |x: f64| if round % 7 == 0 { x.round() } else { x };
        let spot = [(); 2].map(|()| edge(dice.roll(0.0, 1.0)));
        let id = entity(&engine, CALLED[round % 8]);
        let air = round % 6 == 0;
        let args = format!(
            r#""scene":"{scene}","t":0,"view":{view},"point":{spot:?},"aspect":{ASPECT},"entity":"{id}","air":{air},"without":"{NEW}","turn":30,"size":0.2,"seed":{round}"#
        );
        let to = ask(&mut engine, "view.landing", &args);
        let side = to.get("side").unwrap().is.text().unwrap().to_owned();
        let known = ["floor", "wall", "ceiling", "air"];
        sides[known.iter().position(|is| *is == side).unwrap()] += 1;
        assert!(!air || side == "air");
        run(&mut engine, "drag.begin", r#"{"name":"placement.drop"}"#);
        let line = |name| crate::answer::line(to.get(name).unwrap());
        let put = format!(
            r#"{{"args":{{"id":"{NEW}","scene":"{scene}","entity":"{id}","p":{},"q":{},"s":{}}}}}"#,
            line("p"),
            line("q"),
            line("s")
        );
        run(&mut engine, "drag.update", &put);
        assert_eq!(ask(&mut engine, "view.landing", &args), to, "{round}");
        let is = format!(r#""placement":"{NEW}","t":0"#);
        let held = ask(&mut engine, "where", &is);
        if round % 3 == 0 {
            run(&mut engine, "drag.cancel", "{}");
        } else {
            run(&mut engine, "drag.commit", "{}");
            assert_eq!(ask(&mut engine, "where", &is), held);
            assert_eq!(point(&held, "p"), point(&to, "p"));
            run(&mut engine, "history.undo", "{}");
        }
        assert!(engine.project == before, "{round}");
    }
    assert!(sides.iter().all(|many| *many > 10), "{sides:?}");
}

/// Its back is on the wall, however that leans, and its front looks away from it.
#[test]
fn it_has_its_back_to_a_wall() {
    let Some(mut engine) = engine() else { return };
    let mut dice = Dice(53);
    for round in 0..50 {
        let around = Quat::about([0.0, 1.0, 0.0], dice.roll(-3.1, 3.1)).unwrap();
        let leans = Quat::about([1.0, 0.0, 0.0], dice.roll(-0.7, 0.7)).unwrap();
        let q = around * leans;
        let wall = drop(
            "box",
            [0.0; 3],
            &format!(",\"q\":{:?},\"s\":[30,30,1]", q.0),
        );
        let scene = open(&mut engine, &wall);
        let middle = q.turn([0.0, 18.0, 0.0]);
        let from = add(middle, q.turn([dice.roll(-3.0, 3.0), 0.0, 9.0]));
        let id = entity(&engine, CALLED[round % 7]);
        let spot = [(); 2].map(|()| dice.roll(0.2, 0.8));
        let picture = format!(
            r#""scene":"{scene}","t":0,"view":{},"point":{spot:?},"aspect":{ASPECT}"#,
            look(from, middle)
        );
        let more = format!(r#"{picture},"entity":"{id}","turn":{}"#, round % 2 * 20);
        let to = ask(&mut engine, "view.landing", &more);
        assert_eq!(to.get("side").unwrap().is.text(), Some("wall"));
        let picked = ask(&mut engine, "view.pick", &picture);
        let kino_document::Is::List(hits) = &picked.get("hits").unwrap().is else {
            panic!()
        };
        // Its edges are round, so it is a little different everywhere.
        let [at, normal] = ["at", "normal"].map(|name| point(&hits[0], name));
        let line = |name| crate::answer::line(to.get(name).unwrap());
        let put = format!(
            r#"{{"id":"{NEW}","scene":"{scene}","entity":"{id}","p":{},"q":{}}}"#,
            line("p"),
            line("q")
        );
        run(&mut engine, "placement.drop", &put);
        let far: Vec<_> = points(&mut engine, scene)
            .iter()
            .map(|p| dot(subtract(*p, at), normal))
            .collect();
        let least = far.iter().copied().fold(f64::INFINITY, f64::min);
        assert!(least.abs() < 1e-4, "{round}: {least}");
        let front = ask(
            &mut engine,
            "where",
            &format!(r#""placement":"{NEW}","t":0"#),
        );
        assert!(dot(point(&front, "facing"), normal) > 0.999_999);
    }
}

/// It stands as it does when it is put onto the ground, and never higher or lower.
#[test]
fn it_stands_on_the_floor_and_hangs_from_a_ceiling() {
    let Some(mut engine) = engine() else { return };
    let mut dice = Dice(54);
    let ceiling = drop("floor", [0.0, 6.5, 0.0], "");
    let scene = open(&mut engine, &(drop("floor", [0.0; 3], "") + &ceiling));
    let before = engine.project.clone();
    let mut done = [0; 2];
    for round in 0..200 {
        let id = entity(&engine, CALLED[round % 7]);
        let high = dice.roll(-1.0, 1.0);
        let args = format!(
            r#""scene":"{scene}","t":0,"view":{},"point":[{},0.5],"aspect":{ASPECT},"entity":"{id}","turn":180,"size":0.5,"seed":{round}"#,
            look([0.0, 3.0, 9.0], [0.0, 3.0 + high * 3.0, 0.0]),
            dice.roll(0.0, 1.0)
        );
        let to = ask(&mut engine, "view.landing", &args);
        let line = |name| crate::answer::line(to.get(name).unwrap());
        let put = format!(
            r#"{{"id":"{NEW}","scene":"{scene}","entity":"{id}","p":{},"q":{},"s":{}}}"#,
            line("p"),
            line("q"),
            line("s")
        );
        run(&mut engine, "placement.drop", &put);
        let heights = points(&mut engine, scene).into_iter().map(|p| p[1]);
        let [low, top] = heights.fold([f64::MAX, f64::MIN], |[a, b], y| [a.min(y), b.max(y)]);
        match to.get("side").unwrap().is.text() {
            Some("floor") => {
                assert!(low.abs() < 1e-5, "{round}: {low}");
                let there = engine.project.clone();
                let all = format!(r#"{{"placements":["{NEW}"]}}"#);
                engine.run(&format!(
                    r#"{{"name":"placement.toGround","args":{all},"by":"pe_me"}}"#
                ));
                assert!(engine.project == there, "{round}");
                done[0] += 1;
            }
            Some("ceiling") => {
                assert!((top - 6.5).abs() < 1e-5, "{round}: {top}");
                done[1] += 1;
            }
            _ => {}
        }
        engine.project = before.clone();
    }
    assert!(done.iter().all(|many| *many > 30), "{done:?}");
}
