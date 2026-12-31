//! Layers that add to how something is turned.

use kino_document::{Along, Json, Layer, LayerId, Parent, PlacementId, Turn, Value};
use kino_math::{AxisOrder, Quat, atan2, dot, length, unit};

use crate::layers::stack::{Angles, Laid};
use crate::tests::stack::{between, layer, layers};
use crate::tests::{BALL, BOX, CAMERA, Dice, World, at, bits};
use crate::{Kept, said, swapped, times};

const BOTH: [&str; 2] = ["layer", "axes"];

fn some(dice: &mut Dice) -> Quat {
    let ([x, y, z], [w, ..]) = (dice.place(1.0), dice.place(1.0));
    Quat([x, y, z, w]).unit().unwrap()
}

/// So much of `e` on top of `b`, which has these angles if somebody wrote them down.
fn add(by: &str, w: f64, (b, is): (Quat, Angles), order: AxisOrder, e: [f64; 3]) -> Quat {
    let layer = Layer {
        mode: "add".into(),
        add_by: by.into(),
        ..Layer::default()
    };
    let laid = Laid {
        at: 0,
        layer: &layer,
        w,
    };
    let (turn, _) = laid.add_turn((b.to_axes().unwrap(), is), (order, e), None);
    Quat::from_axes(turn).unwrap()
}

/// Around which axis the angles turn all in one, and how far in degrees, as often as they do.
fn in_one(x: Quat, e: [f64; 3]) -> ([f64; 3], f64) {
    let Quat([x, y, z, w]) = x;
    let axis = unit([x, y, z]).unwrap();
    let far = 2.0 * atan2(length([x, y, z]), w).to_degrees();
    (axis, far + 720.0 * ((dot(e, axis) - far) / 720.0).round())
}

#[test]
fn a_turn_is_added_as_a_whole_or_by_half() {
    let (mut dice, mut nearer) = (Dice(42), 0);
    for n in 0..10_000 {
        let (_, order) = AxisOrder::ALL[n % 6];
        let b = some(&mut dice);
        let e = order.read(some(&mut dice));
        let x = order.turn(e);
        let [half, all] = [0.5, 1.0].map(|w| add("layer", w, (b, None), order, e));
        assert!(between(all, b * x) < 1e-9);
        let own = b.back() * half;
        assert!(between(own * own, x) < 1e-9, "{e:?}");
        let (axis, far) = in_one(x, e);
        let should = Quat::about(axis, far.to_radians() / 2.0).unwrap();
        assert!(between(own, should) < 1e-9, "{e:?}");
        if far.abs() <= 180.0 {
            nearer += 1;
            assert!((between(b, half) * 2.0 - between(b, b * x)).abs() < 1e-9);
        }
    }
    assert!(nearer > 5000, "{nearer}");
    // Written down by hand. The other way round it is [0.5, 0.5, 0.5, 0.5].
    let r = 0.5_f64.sqrt();
    let b = Quat([0.0, r, 0.0, r]);
    let is = add(
        "layer",
        1.0,
        (b, None),
        AxisOrder::default(),
        [90.0, 0.0, 0.0],
    );
    assert!(between(is, Quat([0.5, 0.5, -0.5, 0.5])) < 1e-12, "{is:?}");
}

#[test]
fn around_one_axis_both_ways_to_add_are_the_same() {
    let mut dice = Dice(43);
    for n in 0..10_000 {
        let (_, order) = AxisOrder::ALL[n % 6];
        let mut around = |far: f64| {
            let mut e = [0.0; 3];
            e[n % 3] = (dice.part() * 2.0 - 1.0) * far;
            e
        };
        let e = around(1440.0);
        let (below, written) = match n % 5 {
            0 => ([0.0; 3], true),
            1 | 2 => (around(89.0), false),
            _ => (around(1440.0), true),
        };
        let b = (order.turn(below), written.then_some((order, below)));
        let w = dice.part() * 2.0 - 0.5;
        let [one, other] = BOTH.map(|by| add(by, w, b, order, e));
        assert!(between(one, other) < 1e-9, "{below:?} {e:?} {w}");
    }
}

/// Whatever the angles are, the whole way is as far as they go, in even steps.
#[test]
fn a_weight_that_goes_on_never_jumps() {
    let mut dice = Dice(44);
    for n in 0..60 {
        let (_, order) = AxisOrder::ALL[n % 6];
        let (b, e) = (some(&mut dice), dice.place(1000.0));
        let far = [
            in_one(order.turn(e), e).1.abs(),
            e.iter().map(|e| e.abs()).sum(),
        ];
        for (by, far) in BOTH.into_iter().zip(far) {
            let mut last = b;
            for step in 1..=1000 {
                let is = add(by, f64::from(step) / 1000.0, (b, None), order, e);
                let moved = between(last, is).to_degrees();
                assert!(
                    moved <= far / 1000.0 + 1e-6,
                    "{by} {e:?}: {moved} at {step}"
                );
                last = is;
            }
        }
    }
}

/// A layer whose angles are these, or go there from nothing in two seconds.
fn turns(mode: &str, by: &str, w: f64, (order, e): (&str, [f64; 3]), goes: bool) -> Layer {
    let axis = |name: &str, v: f64| match goes {
        true => format!(
            r#""{name}":{{"keys":[{{"t":0,"v":0,"shape":"line"}},{{"t":{},"v":{v:?}}}]}}"#,
            at(2.0).flicks()
        ),
        false => format!(r#""{name}":{{"keys":[{{"t":0,"v":{v:?}}}]}}"#),
    };
    let axes = [axis("x", e[0]), axis("y", e[1]), axis("z", e[2])].join(",");
    let rest = format!(r#","addBy":"{by}","facing":{{"axes":{{{axes},"order":"{order}"}}}}"#);
    let mut layer = layer(mode, &w.to_string(), None, &rest);
    layer.id = LayerId::new(9, [1; 10]);
    layer
}

fn turn_of(world: &World, id: PlacementId, seconds: f64) -> Quat {
    let frame = Kept::default().frame_at(&world.0, id, at(seconds));
    Quat::from_axes(frame.unwrap().turn).unwrap()
}

#[test]
fn angles_are_added_to_those_that_somebody_wrote() {
    let named = |name| AxisOrder::named(name).unwrap();
    let (order, below, e) = ("YXZ", [100.0, 20.0, 30.0], [420.0, -50.0, 10.0]);
    let mut world = World::new();
    let id = world.id(BOX);
    let mut look = |is: Turn, all: Vec<Layer>, should: [f64; 3]| {
        world.placement(BOX).at.q = Value::Fixed(is);
        layers(&mut world, BOX, all);
        let is = turn_of(&world, id, 0.5);
        assert!(between(is, named(order).turn(should)) < 1e-9, "{should:?}");
    };
    let is = Turn::Angles(below, named(order));
    let add = |w| turns("add", "axes", w, (order, e), false);
    look(is, vec![add(1.0)], [520.0, -30.0, 40.0]);
    look(is, vec![add(0.5)], [310.0, -5.0, 35.0]);
    look(is, vec![add(0.5), add(1.0)], [730.0, -55.0, 45.0]);
    let covers = turns("over", "", 1.0, (order, below), false);
    look(Turn::default(), vec![covers, add(0.5)], [310.0, -5.0, 35.0]);
    // A direction without angles is read in the order of the layer.
    let (q, order_) = (Quat(is.q()), named(order));
    let read = order_.read(q);
    assert!(read[0] < 90.0);
    let sum = [0, 1, 2].map(|i| read[i] + 0.5 * e[i]);
    look(Turn::Quat(q.0), vec![add(0.5)], sum);
    let other = Turn::Angles([10.0, 20.0, 30.0], named("ZXY"));
    let read = order_.read(Quat(other.q()));
    look(other, vec![add(1.0)], [0, 1, 2].map(|i| read[i] + e[i]));
}

/// An axis without a key turns no further, and not by the angle that it is placed at.
#[test]
fn an_axis_without_a_key_adds_nothing() {
    let (order, below) = (AxisOrder::default(), [100.0, 20.0, 30.0]);
    let mut world = World::new();
    let id = world.id(BOX);
    world.placement(BOX).at.q = Value::Fixed(Turn::Angles(below, order));
    let own = order.turn(below);
    for (by, should) in [
        ("layer", own * order.turn([0.0, 0.0, 20.0])),
        ("axes", order.turn([100.0, 20.0, 50.0])),
    ] {
        let mut only = turns("add", by, 0.5, ("YXZ", [0.0, 0.0, 40.0]), false);
        let axes = only.facing.as_mut().unwrap().axes.as_mut().unwrap();
        axes.x.keys.clear();
        axes.y.keys.clear();
        layers(&mut world, BOX, vec![only]);
        assert!(between(turn_of(&world, id, 0.5), should) < 1e-9, "{by}");
        let said = said(&world.0, id, "turn.x", at(0.5), None, false).unwrap();
        assert_eq!(said.value(), ("usual", Json::read("0", 1).unwrap()));
    }
}

/// The angles below count as long as it is turned by just them. After anything else they are read
/// from how it is turned by then.
#[test]
fn angles_that_turn_it_no_more_are_forgotten() {
    let (order, covering) = (AxisOrder::default(), [-130.0, 70.0, 15.0]);
    let mut world = World::new();
    let id = world.id(BALL);
    let is = Turn::Angles([100.0, 20.0, 30.0], order);
    world.placement(BALL).at.q = Value::Fixed(is);
    let [along, looks] = goes_and_looks(&mut world);
    let covers = |w| turns("over", "", w, ("YXZ", covering), false);
    let add = |by, e| turns("add", by, 1.0, ("YXZ", e), false);
    let mut seen = |all: &[Layer]| {
        layers(&mut world, BALL, all.to_vec());
        turn_of(&world, id, 0.5)
    };
    let more = [10.0, 40.0, 0.0];
    let on = |e: [f64; 3]| order.turn([0, 1, 2].map(|i| e[i] + more[i]));
    let whole = add("layer", [50.0, 0.0, 0.0]);
    for (n, mut all) in [
        vec![along],
        vec![covers(0.5)],
        vec![whole.clone()],
        vec![looks.clone()],
        vec![looks.clone(), covers(0.5)],
        vec![looks.clone(), covers(1.0), whole],
    ]
    .into_iter()
    .enumerate()
    {
        let should = on(order.read(seen(&all)));
        all.push(add("axes", more));
        assert!(between(seen(&all), should) < 1e-9, "{n}");
    }
    // What covers all of it has written them down again, also on top of what looks at something,
    // and so has what adds to them.
    let twice = [0, 1, 2].map(|i| covering[i] + more[i]);
    for below in [vec![], vec![looks]] {
        let more = add("axes", more);
        let all = [below, vec![covers(1.0), more.clone(), more]].concat();
        assert!(between(seen(&all), on(twice)) < 1e-9);
    }
}

#[test]
fn more_than_once_around_stays_that() {
    let mut world = World::new();
    let id = world.id(BOX);
    for by in BOTH {
        let around = turns("add", by, 0.5, ("YXZ", [0.0, 0.0, 420.0]), false);
        layers(&mut world, BOX, vec![around]);
        let should = AxisOrder::default().turn([0.0, 0.0, 210.0]);
        assert!(between(turn_of(&world, id, 1.0), should) < 1e-9);
        let said = said(&world.0, id, "turn.z", at(1.0), None, false).unwrap();
        assert_eq!(said.value().1, Json::read("420", 1).unwrap());
        assert_eq!(said.say.unwrap(), "it adds to how it is turned below");

        for n in 1..=9 {
            let w = f64::from(n) / 10.0;
            let spins = turns("add", by, w, ("YXZ", [1260.0, 0.0, 0.0]), true);
            layers(&mut world, BOX, vec![spins]);
            let mut last = turn_of(&world, id, 0.0);
            for step in 1..=240 {
                let is = turn_of(&world, id, f64::from(step) / 120.0);
                let moved = between(last, is).to_degrees();
                assert!(
                    (moved - w * 5.25).abs() < 1e-6,
                    "{by} {w}: {moved} at {step}"
                );
                last = is;
            }
        }
    }
}

/// Lets the ball look where its path goes, and at the camera.
fn goes_and_looks(world: &mut World) -> [Layer; 2] {
    let points = [([0.0; 3], Some(0.0)), ([3.0, 1.0, -2.0], Some(2.0))];
    world.moves(BALL, &points, Some(Along::default()));
    let key = (world.scene(), world.id(BALL));
    let along = world.0.motions[&key].takes[0].layers[0].clone();
    let camera = world.id(CAMERA);
    let look = format!(r#","facing":{{"at":{{"target":{{"placement":"{camera}"}}}}}}"#);
    [along, layer("over", "1", None, &look)]
}

/// The ball goes along with a box that leans and turns. It looks at the camera or where its path
/// goes, or stands, and something is added to that.
#[test]
fn what_adds_lies_on_whatever_turns_it() {
    let mut world = World::new();
    let lean = Quat::about([0.3, 1.0, 0.2], 1.1).unwrap();
    world.placement(BOX).at.q = Value::Fixed(Turn::Quat(lean.0));
    let spins = turns("over", "", 0.7, ("YXZ", [20.0, 170.0, -40.0]), true);
    layers(&mut world, BOX, vec![spins]);
    let (inside, id) = (world.id(BOX), world.id(BALL));
    world.placement(BALL).parent = Some(Parent {
        placement: inside,
        ..Parent::default()
    });
    let [along, looks] = goes_and_looks(&mut world);
    let (name, order) = AxisOrder::ALL[3];
    let e = [200.0, -30.0, 75.0];
    for below in [
        vec![],
        vec![along.clone()],
        vec![looks.clone()],
        vec![along, looks],
    ] {
        for by in BOTH {
            let seen = |world: &mut World, more: &[Layer], seconds| {
                layers(world, BALL, [&below, more].concat());
                let is = bits(&world.at(Some(CAMERA), at(seconds)));
                (turn_of(world, id, seconds), is)
            };
            for seconds in [0.3, 1.0, 1.7] {
                let added = turns("add", by, 0.6, (name, e), false);
                let (is, picture) = seen(&mut world, std::slice::from_ref(&added), seconds);
                let (without, gone) = seen(&mut world, &[], seconds);
                assert!(picture != gone);
                // What does nothing leaves nothing behind, to the last bit.
                let mut off = added.clone();
                off.on = false;
                let nothing = turns("add", by, 0.0, (name, e), false);
                let level = turns("add", by, 0.6, (name, [0.0; 3]), true);
                for other in [off, nothing, level] {
                    assert!(seen(&mut world, &[other], seconds).1 == gone);
                }
                let frame = Kept::default().frame_at(&world.0, inside, at(seconds));
                let frame = frame.unwrap().turn;
                let should = if by == "layer" {
                    without * order.part(e, 0.6)
                } else {
                    let own = times(&swapped(&frame), &without.to_axes().unwrap());
                    let read = order.read(Quat::from_axes(own).unwrap());
                    let own = order.turn([0, 1, 2].map(|i| read[i] + 0.6 * e[i]));
                    Quat::from_axes(frame).unwrap() * own
                };
                assert!(between(is, should) < 1e-6, "{by} {seconds}");
            }
        }
    }
}
