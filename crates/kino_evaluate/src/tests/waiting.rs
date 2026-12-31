//! Which way something looks before its path begins.

use kino_document::{Calc, Json, Layer, LayerId};
use kino_math::{length, subtract};

use crate::tests::stack::{layer, layers};
use crate::tests::{BALL, BOX, CAMERA, World, at};
use crate::{Frame, Kept, whereabouts};

type Points<'a> = &'a [([f64; 3], Option<f64>)];

const ALONG: &str = r#"{"along":{}}"#;
const PLACED: &str = "{}";
const ANGLES: &str = r#"{"axes":{"y":{"keys":[{"t":0,"v":10},{"t":705600000,"v":50}]}}}"#;
const EAST: Points = &[([0.0; 3], Some(0.0)), ([4.0, 0.0, 0.0], Some(2.0))];
const X: [f64; 3] = [1.0, 0.0, 0.0];
const Z: [f64; 3] = [0.0, 0.0, 1.0];
/// It comes a second later.
const LATER: &str = r#"{"shift":705600000}"#;
/// Two seconds later, and backwards from there.
const BACK: &str = r#"{"rate":[-1,1],"shift":1411200000}"#;

/// From the origin so far in two seconds.
fn way(to: [f64; 3], from: f64) -> [([f64; 3], Option<f64>); 2] {
    let end = to.map(|x| 4.0 * x);
    [([0.0; 3], Some(from)), (end, Some(from + 2.0))]
}

fn goes(facing: &str, points: Points) -> Layer {
    let points = points.iter().enumerate().map(|(n, (p, t))| {
        let t = t.map_or(String::new(), |t| format!(r#","t":{}"#, at(t).flicks()));
        format!(r#"{{"id":"pt_{n:026}","p":{p:?}{t}}}"#)
    });
    let points = points.collect::<Vec<_>>().join(",");
    let rest = format!(r#","facing":{facing},"position":{{"path":{{"points":[{points}]}}}}"#);
    layer("over", "1", None, &rest)
}

/// A box and a camera that both have these layers, from below, and this clock.
fn world(calc: i64, clock: &str, all: &[&Layer]) -> World {
    let mut world = World::new();
    world.0.settings.calc = Calc::default().with("facing", calc);
    for number in [BOX, CAMERA] {
        let all = all.iter().enumerate().map(|(at, layer)| Layer {
            id: LayerId::new(at as u64 + 1, [2; 10]),
            ..Layer::clone(layer)
        });
        world.moves(number, &[], None);
        layers(&mut world, number, all.collect());
        world.placement(number).clock = Json::read(clock, 1).unwrap().to().unwrap();
    }
    world
}

impl World {
    /// Where the box and the camera are and how they are turned, with every digit.
    fn both(&self, n: i64) -> [Frame; 2] {
        let turned =
            |number| Kept::default().frame_at(&self.0, self.id(number), at(n as f64 / 24.0));
        [BOX, CAMERA].map(|number| turned(number).unwrap())
    }

    /// Whether both look there.
    fn faces(&self, n: i64, way: [f64; 3]) {
        for number in [BOX, CAMERA] {
            let is = whereabouts(&self.0, self.id(number), at(n as f64 / 24.0)).unwrap();
            let off = length(subtract(is.facing, way));
            assert!(off < 1e-9, "{number} at {n}: {is:?}");
        }
    }
}

/// To the last bit, and a zero has its sign.
fn same(a: &World, b: &World, n: i64) -> bool {
    format!("{:?}", a.both(n)) == format!("{:?}", b.both(n))
}

#[test]
fn it_waits_as_it_will_begin() {
    let (o, x, end) = ([0.0; 3], [2.0, 0.0, 0.0], [2.0, 0.0, 4.0]);
    let bends = [(o, None), (x, Some(0.0)), (end, Some(2.0))];
    let stays = [bends[0], bends[1], (x, Some(1.0)), (end, Some(3.0))];
    // What the clock says, the points, how long it waits, when it begins and where.
    let cases: [(&str, Points, _, i64, [f64; 3]); 5] = [
        (LATER, EAST, -24..=25, 24, o),
        (r#"{"shift":1411200000}"#, EAST, 0..=49, 48, o),
        // It has gone back to where it began.
        (BACK, EAST, 47..=60, 48, o),
        (LATER, &bends, 0..=24, 24, x),
        (LATER, &stays, 0..=24, 24, x),
    ];
    for (clock, points, waits, begins, p) in cases {
        let goes = goes(ALONG, points);
        let [is, old] = [5, 4].map(|calc| world(calc, clock, &[&goes]));
        for n in waits {
            if points.len() == 2 {
                is.faces(n, X);
            }
            // It goes in one of these.
            if ![25, 47, 49].contains(&n) {
                assert!(is.both(n) == is.both(begins), "{clock} {points:?} {n}");
                let there = is.both(n).map(|is| length(subtract(is.p, p)));
                assert!(there.iter().all(|off| *off < 1e-9), "{there:?}");
            }
        }
        // Where it is does not depend on any of that.
        let places = |world: &World, n| world.both(n).map(|is| is.p.map(f64::to_bits));
        assert!((-24..=100).all(|n| places(&is, n) == places(&old, n)));
    }
}

/// What an old project shows stays, and so does everything that does not wait for its own time.
#[test]
fn all_else_is_as_it_was() {
    let all = |calc, clock, layer: &Layer| world(calc, clock, &[layer]);
    let placed = all(4, LATER, &goes(PLACED, EAST));
    for calc in 1..=4 {
        let old = all(calc, LATER, &goes(ALONG, EAST));
        assert!((0..24).all(|n| same(&old, &placed, n)), "{calc}");
        assert!(!same(&old, &placed, 24));
    }
    let o = [0.0; 3];
    let (one, two) = ([(o, Some(0.0))], [(o, Some(0.0)), (o, Some(1.0))]);
    let cases: [(_, _, Points); 9] = [
        (LATER, PLACED, EAST),
        (LATER, &at_the_ball(), EAST),
        (LATER, ANGLES, EAST),
        (LATER, ALONG, &one),
        (LATER, ALONG, &two),
        // It begins some time after its own time, or before: up to then it is as it was put.
        ("{}", ALONG, &way(X, 1.0)),
        (LATER, ALONG, &way(X, 1.0)),
        (r#"{"shift":3528000000}"#, ALONG, &way(X, -2.5)),
        (BACK, ALONG, &way(X, -1.0)),
    ];
    for (clock, facing, points) in cases {
        let goes = goes(facing, points);
        let [new, old] = [5, 4].map(|calc| all(calc, clock, &goes));
        for n in -30..=130 {
            assert!(same(&new, &old, n), "{clock} {facing} {points:?} {n}");
        }
    }
    let late = all(5, "{}", &goes(ALONG, &way(X, 1.0)));
    assert!((-30..24).all(|n| same(&late, &placed, 0) && late.both(n) == late.both(0)));
}

fn at_the_ball() -> String {
    let ball = World::new().id(BALL);
    format!(r#"{{"at":{{"target":{{"placement":"{ball}"}}}}}}"#)
}

/// All layers have the same time of their own. What it looks at when that begins is what it waits
/// with.
#[test]
fn the_layer_that_counts_at_the_beginning_counts_before_it() {
    let (east, angles) = (goes(ALONG, EAST), goes(ANGLES, &[]));
    for (below, above, looks, until) in [
        // The one above has not begun then.
        (&east, way(Z, 3.0), X, 95),
        (&east, way(Z, 0.0), Z, 90),
        (&angles, way(X, 0.0), X, 90),
    ] {
        let is = world(5, LATER, &[below, &goes(ALONG, &above)]);
        for n in 0..=until {
            is.faces(n, looks);
        }
    }
    let above = goes(ALONG, &way(Z, 3.0));
    let [new, old] = [5, 4].map(|calc| world(calc, LATER, &[&angles, &above]));
    assert!((0..=100).all(|n| same(&new, &old, n)));
}
