//! Turning and sizing by so much, as a hand does it with rings and squares.

use kino_document::{Json, PlacementId, Project};
use kino_evaluate::{Kept, angles_of, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Quat, Time, length, subtract};

use crate::args::Args;
use crate::others::TurningOf;
use crate::tests::World;
use crate::tests::random::Dice;

const BOX: &str = "pl_01kdvdna0ae00800000000000a";
const BALL: &str = "pl_01kdvdna0be00800000000000b";
const FLOOR: &str = "pl_01kdvdna09e008000000000009";
const NEW: &str = r#","take":"tk_01kdvdna0fe00800000000000z","layer":"ly_01kdvdna0fe00800000000000z","point":"pt_01kdvdna0fe00800000000000z","start":"pt_01kdvdna0fe00800000000000y""#;

fn id(of: &str) -> PlacementId {
    PlacementId::parse(of).unwrap()
}

fn seconds(t: f64) -> i64 {
    (t * FLICKS_PER_SECOND as f64) as i64
}

fn turn(world: &mut World, of: &str, rest: &str) {
    let args = format!(r#"{{"placement":"{of}",{rest}{NEW}}}"#);
    world.run("placement.turnBy", &args).unwrap();
}

fn grow(world: &mut World, of: &str, rest: &str) {
    let args = format!(r#"{{"placement":"{of}",{rest}{NEW}}}"#);
    world.run("placement.growBy", &args).unwrap();
}

fn angles(project: &Project, of: &str) -> [f64; 3] {
    angles_of(project, id(of), None).unwrap().0
}

fn sizes(project: &Project, of: &str) -> [f64; 3] {
    *project.placements[&id(of)].1.at.s.fixed().unwrap()
}

/// What `placement.turning` says: its angles, its axes in the world, and why it does not show.
fn turning(project: &Project, of: &str, t: i64) -> ([f64; 3], [[f64; 3]; 3], Option<String>) {
    let args = format!(r#"{{"placement":"{of}","t":{t}}}"#);
    let args = Args::new(Json::read(&args, 9).unwrap()).unwrap();
    let is = crate::turning(project, TurningOf::read(args).unwrap()).unwrap();
    let get = |name: &str| is.get(name).unwrap().clone();
    (
        get("e").to().unwrap(),
        get("axes").to().unwrap(),
        get("why").to().unwrap(),
    )
}

/// How it is turned in the world at a moment, as three points around its middle.
fn seen(project: &Project, of: &str, t: i64) -> [f64; 4] {
    let is = Kept::default().rests_at(project, id(of), Time::from_flicks(t));
    let q = is.unwrap().q.map(|q| q.0);
    q.unwrap_or_else(|| project.placements[&id(of)].1.at.q.fixed().unwrap().q())
}

/// By how many degrees two directions differ.
fn apart(a: [f64; 4], b: [f64; 4]) -> f64 {
    let Quat([x, y, z, w]) = Quat(a).back() * Quat(b);
    2.0 * kino_math::atan2(length([x, y, z]), w.abs()).to_degrees()
}

#[test]
fn around_one_axis_only_that_angle_changes_and_goes_around_often() {
    let mut world = World::new();
    let start = world.project.to_files();
    turn(&mut world, BALL, r#""by":7.25,"axis":"y""#);
    turn(&mut world, BALL, r#""by":-30,"axis":"x""#);
    turn(&mut world, BALL, r#""by":892.75,"axis":"y""#);
    assert_eq!(angles(&world.project, BALL), [-30.0, 900.0, 0.0]);
    for _ in 0..3 {
        world.run("history.undo", "{}").unwrap();
    }
    assert_eq!(world.project.to_files(), start);
}

/// Whatever axis is asked for, that is the one around which it turns in the world.
#[test]
fn the_axes_it_names_are_those_around_which_it_turns() {
    let mut dice = Dice(7);
    for n in 0..300 {
        let mut world = World::new();
        let mut any = || dice.below(360_000) as f64 / 1000.0 - 180.0;
        let order = kino_math::AxisOrder::ALL[n % 6].0;
        let set = format!(
            r#"{{"placement":"{BALL}","e":[{},{},{}],"order":"{order}"}}"#,
            any(),
            any(),
            any()
        );
        world.run("placement.rotate", &set).unwrap();
        // Also in something that is turned and mirrored.
        if n % 2 == 1 {
            let on = format!(
                r#"{{"placement":"{FLOOR}","e":[{},{},{}],"order":"XYZ"}}"#,
                any(),
                any(),
                any()
            );
            world.run("placement.rotate", &on).unwrap();
            let s = format!(r#"{{"placement":"{FLOOR}","s":[-2,2,2]}}"#);
            world.run("placement.scale", &s).unwrap();
            let to = format!(r#"{{"placement":"{BALL}","parent":"{FLOOR}"}}"#);
            world.run("placement.setParent", &to).unwrap();
        }
        let by = any();
        let before = world.project.clone();
        let (_, axes, why) = turning(&before, BALL, 0);
        assert_eq!(why, None);
        for (axis, name) in ["x", "y", "z"].iter().enumerate() {
            let mut own = World {
                project: before.clone(),
                history: Default::default(),
            };
            turn(&mut own, BALL, &format!(r#""by":{by},"axis":"{name}""#));
            let mut there = World {
                project: before.clone(),
                history: Default::default(),
            };
            let way = axes[axis];
            turn(
                &mut there,
                BALL,
                &format!(r#""by":{by},"around":[{},{},{}]"#, way[0], way[1], way[2]),
            );
            let far = apart(seen(&own.project, BALL, 0), seen(&there.project, BALL, 0));
            assert!(far < 1e-5, "{order} {name} {by}: {far}");
        }
    }
}

/// What moves is turned at this moment. When the shot begins it is as before.
#[test]
fn what_moves_is_turned_only_now() {
    let mut world = World::new();
    let (at, end) = (seconds(1.0), seconds(1.5));
    let line = |project: &Project, t| {
        whereabouts(project, id(BOX), Time::from_flicks(t))
            .unwrap()
            .p
    };
    let was: Vec<_> = (0..40)
        .map(|i| line(&world.project, end * i / 20))
        .collect();
    let (start, _, why) = turning(&world.project, BOX, at);
    let by_hand = if why.is_some() {
        r#","byHand":true"#
    } else {
        ""
    };
    let before = seen(&world.project, BOX, at);
    if why.is_some() {
        let args = format!(r#"{{"placement":"{BOX}","by":90,"axis":"y","t":{at}{NEW}}}"#);
        let files = world.project.to_files();
        world.run("placement.turnBy", &args).unwrap();
        let left = world.history.take_left();
        assert_eq!((left.len(), left[0].what), (1, "turn"));
        assert_eq!(files, world.project.to_files());
    }
    turn(
        &mut world,
        BOX,
        &format!(r#""by":90,"axis":"y","t":{at}{by_hand}"#),
    );
    let after = seen(&world.project, BOX, at);
    assert!((apart(before, after) - 90.0).abs() < 1e-6, "{start:?}");
    let begins = seen(&world.project, BOX, 0);
    assert!(apart(before, begins) < 1e-6);
    let is: Vec<_> = (0..40)
        .map(|i| line(&world.project, end * i / 20))
        .collect();
    assert_eq!(was, is, "its path is as before");
    // Now it has keys, and nothing more is asked.
    turn(&mut world, BOX, &format!(r#""by":-90,"axis":"y","t":{at}"#));
    assert!(apart(before, seen(&world.project, BOX, at)) < 1e-6);
}

/// With all of its path it stays where it is at that moment, and the path turns around it.
#[test]
fn a_whole_path_turns_around_where_it_is_now() {
    for (at, on) in [(0.0, false), (1.0, false), (3.5, false), (1.0, true)] {
        let mut world = World::new();
        if on {
            let args = format!(r#"{{"placement":"{FLOOR}","e":[20,40,60],"order":"XYZ"}}"#);
            world.run("placement.rotate", &args).unwrap();
            let args = format!(r#"{{"placement":"{BOX}","parent":"{FLOOR}"}}"#);
            world.run("placement.setParent", &args).unwrap();
        }
        let start = world.project.to_files();
        let line = |project: &Project| -> Vec<[f64; 3]> {
            let at = |i: i64| Time::from_flicks(seconds(4.0) * i / 16);
            let there = |i| whereabouts(project, id(BOX), at(i)).unwrap().p;
            (0..=16).map(there).collect()
        };
        let (at, was) = (seconds(at), line(&world.project));
        let place = |project: &Project| {
            let is = whereabouts(project, id(BOX), Time::from_flicks(at));
            is.unwrap().p
        };
        let middle = place(&world.project);
        turn(
            &mut world,
            BOX,
            &format!(r#""by":90,"around":[0,1,0],"whole":true,"t":{at}"#),
        );
        assert!(length(subtract(place(&world.project), middle)) < 3e-6);
        let turn = Quat::about([0.0, 1.0, 0.0], 90_f64.to_radians()).unwrap();
        for (was, is) in was.iter().zip(line(&world.project)) {
            let wanted = turn.turn(subtract(*was, middle));
            let far = length(subtract(subtract(is, middle), wanted));
            // A path in something that is tilted turns around the upright axis of that.
            assert!(on || far < 1e-5, "{at}: {far}");
        }
        world.run("history.undo", "{}").unwrap();
        assert_eq!(world.project.to_files(), start);
    }
}

/// Twenty go around their middle together, and back again byte for byte.
#[test]
fn many_turn_around_one_place() {
    let mut world = World::new();
    let mut dice = Dice(3);
    let entity = world.project.placements[&id(BALL)].1.entity;
    let scene = world.project.placements[&id(BALL)].0;
    let mut all = Vec::new();
    for i in 0..20 {
        let new = format!("pl_01kdvdna0be00800000000{i:04}");
        let p = [(); 3].map(|()| dice.below(9000) as f64 / 1000.0);
        let args = format!(
            r#"{{"id":"{new}","scene":"{scene}","entity":"{entity}","p":[{},{},{}]}}"#,
            p[0], p[1], p[2]
        );
        world.run("placement.drop", &args).unwrap();
        all.push(new);
    }
    let start = world.project.to_files();
    let places = |project: &Project| -> Vec<[f64; 3]> {
        let there = |of: &String| whereabouts(project, id(of), Time::default()).unwrap().p;
        all.iter().map(there).collect()
    };
    let was = places(&world.project);
    let one = |of: &String| {
        format!(
            r#"{{"name":"placement.turnBy","args":{{"placement":"{of}","by":75,"around":[0,1,0],"about":[1,0,2]}}}}"#
        )
    };
    let commands: Vec<_> = all.iter().map(one).collect();
    let args = format!(r#"{{"name":"Turn","commands":[{}]}}"#, commands.join(","));
    world.run("batch", &args).unwrap();
    let is = places(&world.project);
    let turn = Quat::about([0.0, 1.0, 0.0], 75_f64.to_radians()).unwrap();
    for (was, is) in was.iter().zip(&is) {
        let wanted = turn.turn(subtract(*was, [1.0, 0.0, 2.0]));
        let far = length(subtract(subtract(*is, [1.0, 0.0, 2.0]), wanted));
        assert!(far < 2e-6, "{far}");
    }
    assert!(
        all.iter()
            .all(|of| angles(&world.project, of) == [0.0, 75.0, 0.0])
    );
    world.run("history.undo", "{}").unwrap();
    assert_eq!(world.project.to_files(), start);
}

/// Ten thousand times something gets another size: never 0 or none, and it keeps its shape.
#[test]
fn a_size_never_is_nothing_and_keeps_its_shape() {
    let mut world = World::new();
    let args = format!(r#"{{"placement":"{BALL}","s":[1.5,-0.7,3]}}"#);
    world.run("placement.scale", &args).unwrap();
    let first = sizes(&world.project, BALL);
    let mut dice = Dice(11);
    for _ in 0..10_000 {
        let by = [0.0, -1.0, 1e-9, 1e300][dice.below(40).min(3)];
        let by = if dice.below(8) > 0 {
            0.5 + dice.below(1100) as f64 / 1000.0
        } else {
            by
        };
        let args = format!(r#"{{"placement":"{BALL}","by":{by}}}"#);
        world.run("placement.growBy", &args).ok();
        let s = sizes(&world.project, BALL);
        assert!(s.iter().all(|x| x.is_finite() && *x != 0.0), "{s:?}");
        for i in 0..3 {
            let off = (s[i] / s[0]) / (first[i] / first[0]) - 1.0;
            assert!(off.abs() < 1e-9, "{off}");
        }
    }
}

/// In one direction of the world the own axis that lies nearest to it is meant.
#[test]
fn one_direction_is_the_own_axis_nearest_to_it() {
    let mut world = World::new();
    let args = format!(r#"{{"placement":"{BALL}","e":[80,0,0]}}"#);
    world.run("placement.rotate", &args).unwrap();
    let was = whereabouts(&world.project, id(BALL), Time::default())
        .unwrap()
        .p;
    grow(
        &mut world,
        BALL,
        r#""by":2,"along":[0,1,0],"about":[0,0,0]"#,
    );
    // Its own z points up by now.
    assert_eq!(sizes(&world.project, BALL), [1.0, 1.0, 2.0]);
    let is = whereabouts(&world.project, id(BALL), Time::default())
        .unwrap()
        .p;
    assert!(length(subtract(is, [was[0], was[1] * 2.0, was[2]])) < 1e-5);
}
