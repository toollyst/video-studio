//! Where the middle of something goes that stands on its feet, or turns around a corner.

use std::rc::Rc;
use std::time::Instant;

use kino_document::{Body, Json, Layer, Parent, PlacementId, Speed, Value};
use kino_math::{length, subtract};

use crate::still_tests::json;
use crate::tests::{BALL, BOX, World, at};
use crate::way::Track;
use crate::{Kept, way_of};

/// A box that is 2 meters high and goes this way for 4 seconds, with this in its layer.
fn goes(points: &[([f64; 3], Option<f64>)], more: &str, body: &str) -> World {
    let mut world = World::new();
    world.moves(BOX, points, None);
    let entity = world.0.placements.values().nth(BOX).unwrap().1.entity;
    let entity = world.0.entities.get_mut(&entity).unwrap();
    entity.body = Body::of("shape", Json::read(body, 1).unwrap()).unwrap();
    let motion = world.0.motions.values_mut().last().unwrap();
    let layer = &mut motion.takes[0].layers[0];
    let other: Layer = json(&format!(
        r#"{{"id":"ly_00000000000000000000000001"{more}}}"#
    ));
    (layer.facing, layer.channels) = (other.facing, other.channels);
    world
}

const FLOOR: &str = r#"{"shape":"box","origin":"floor","params":{"size":[1,2,1]}}"#;
const LEANS: &str = r#","facing":{"axes":{"x":{"keys":[{"t":0,"v":0},{"t":2822400000,"v":80}]}}}"#;
const WAY: [([f64; 3], Option<f64>); 4] = [
    ([-6.0, 0.0, 0.0], Some(0.0)),
    ([-2.0, 0.0, 3.0], Some(2.0)),
    ([1.0, 1.0, 3.0], None),
    ([4.0, 0.0, 0.0], Some(4.0)),
];

/// How far the middle is from the line at the most, at a hundred moments of its way.
fn off(world: &World) -> f64 {
    let (project, id) = (&world.0, world.id(BOX));
    let trace = Kept::default().trace(project, id, None).unwrap();
    let (way, line) = (&trace.way, trace.line.clone());
    let bare = way.line();
    let track = Track::of(&way.points);
    let mut most: f64 = 0.0;
    for n in 0..=100 {
        let time = f64::from(n) / 25.0;
        let own = project.placements[&id].1.clock.own(at(time));
        let calc = &project.settings.calc;
        let there = track.reached(&way.points, calc, own).unwrap() * 16.0;
        let is = world.ask(BOX, time);
        let inside = is.within.map_or(is.middle, |within| {
            let to = crate::undone(&within.axes()).unwrap();
            crate::apply(&to, subtract(is.middle, within.p))
        });
        // What is drawn goes straight on between two places of the path, which bends there.
        let [a, b] = [there.floor(), there.ceil()].map(|x| x as usize);
        let part = there - a as f64;
        let on =
            |line: &[[f64; 3]]| [0, 1, 2].map(|i| line[a][i] * (1.0 - part) + line[b][i] * part);
        let own = is.within.map_or(is.p, |within| {
            let to = crate::undone(&within.axes()).unwrap();
            crate::apply(&to, subtract(is.p, within.p))
        });
        let bends = length(subtract(own, on(&bare)));
        most = most.max(length(subtract(inside, on(&line))) - bends);
    }
    most
}

#[test]
fn the_line_goes_through_the_middle_of_what_stands_on_its_feet() {
    let grows = r#"{"shape":"box","origin":"floor","params":{"size":{"keys":[{"t":0,"v":[1,0,1],"shape":"straight"},{"t":2822400000,"v":[1,3,1]}]}}}"#;
    let mut all = vec![
        ("straight", goes(&WAY, "", FLOOR)),
        ("it leans", goes(&WAY, LEANS, FLOOR)),
        ("it grows", goes(&WAY, LEANS, grows)),
    ];
    let mut around = goes(&WAY, LEANS, r#"{"shape":"box","params":{"size":[1,2,1]}}"#);
    let entity = around.placement(BOX).entity;
    around.0.entities.get_mut(&entity).unwrap().pivot = [0.5, -1.0, 0.5];
    all.push(("around a corner", around));
    let mut inside = goes(&WAY, LEANS, FLOOR);
    let path = [([0.0, 1.0, 0.0], Some(0.0)), ([5.0, 3.0, 2.0], Some(4.0))];
    inside.moves(BALL, &path, None);
    let ball = inside.id(BALL);
    inside.placement(BALL).at.s = Value::Fixed([2.0, 1.5, 0.5]);
    inside.placement(BOX).parent = Some(Parent {
        placement: ball,
        ..Parent::default()
    });
    all.push(("in something", inside));
    let mut later = goes(&WAY, LEANS, FLOOR);
    let clock = &mut later.placement(BOX).clock;
    (clock.shift, clock.rate) = (at(0.5), Speed(4, 5));
    all.push(("in its own time", later));
    for (what, world) in all {
        let off = off(&world);
        assert!(off < 1e-3, "{what}: {off}");
    }
}

#[test]
fn what_has_its_middle_on_the_path_has_the_line_it_had() {
    let world = goes(&WAY, LEANS, r#"{"shape":"box","params":{"size":[1,2,1]}}"#);
    let trace = Kept::default()
        .trace(&world.0, world.id(BOX), None)
        .unwrap();
    let way = way_of(&world.0, world.id(BOX), None).unwrap();
    assert_eq!(trace.line.clone(), way.line());
    let points: Vec<_> = (0..4).map(|n| trace.point(n)).collect();
    assert_eq!(points, way.points.iter().map(|is| is.p).collect::<Vec<_>>());
}

#[test]
fn a_path_without_a_moment_goes_through_the_middle_too() {
    let way = WAY.map(|(p, _)| (p, None));
    let world = goes(&way, "", FLOOR);
    let mut kept = Kept::default();
    let trace = kept.trace(&world.0, world.id(BOX), None).unwrap();
    for (point, n) in way.iter().zip(0..) {
        let above = subtract(trace.point(n), point.0);
        assert!(length(subtract(above, [0.0, 1.0, 0.0])) < 1e-9, "{above:?}");
    }
    // Nobody calculates it again before something changes.
    let same = kept.trace(&world.0, world.id(BOX), None).unwrap();
    assert!(Rc::ptr_eq(&trace, &same));
}

/// `cargo nextest run -p kino_evaluate --release --run-ignored only --no-capture long_path`
#[test]
#[ignore = "measures time"]
#[allow(clippy::disallowed_methods)]
fn a_long_path_is_there_at_once_and_so_are_many() {
    let point = |n: i32| {
        let n = f64::from(n);
        ([n, (n * 0.7).sin(), (n * 1.3).cos() * 3.0], Some(n / 2.0))
    };
    let points: Vec<_> = (0..100).map(point).collect();
    let world = goes(&points, LEANS, FLOOR);
    let mut kept = Kept::default();
    for what in ["first", "again"] {
        let begin = Instant::now();
        kept.trace(&world.0, world.id(BOX), None).unwrap();
        println!("{what}: {:?}", begin.elapsed());
    }
    let mut world = goes(&WAY, LEANS, FLOOR);
    let (id, mut ids) = (world.id(BOX), Vec::new());
    let (scene, one) = world.0.placements[&id].clone();
    let motion = world.0.motions[&(scene, id)].clone();
    for n in 0..2000 {
        let id = PlacementId::new(n, [7; 10]);
        ids.push(id);
        let (mut one, mut motion) = (one.clone(), motion.clone());
        (one.id, motion.placement) = (id, id);
        world.0.placements.insert(id, (scene, one));
        world.0.motions.insert((scene, id), motion);
    }
    let mut kept = Kept::default();
    kept.whereabouts(&world.0, id, at(1.0)).unwrap();
    for what in ["first", "again"] {
        let begin = Instant::now();
        for id in &ids {
            kept.trace(&world.0, *id, None).unwrap();
        }
        println!("{what}, 2000 of them: {:?}", begin.elapsed());
    }
}
