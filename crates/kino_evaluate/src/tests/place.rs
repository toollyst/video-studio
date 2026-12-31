//! Keys for each axis, seen from somewhere else.

use kino_document::{Axes, Handle, Key};
use kino_math::{FLICKS_PER_SECOND, Quat, Time, length, subtract};

use crate::layers::place::{Elsewhere, axes_elsewhere, places_at};

const SECOND: i64 = FLICKS_PER_SECOND;

fn key(t: f64, v: f64, shape: &str, slope: f64) -> Key<f64> {
    let handle = |by: i64| {
        Some(Handle {
            t: Time::from_flicks(by * SECOND / 5),
            v: by as f64 * slope / 5.0,
            ..Handle::default()
        })
    };
    Key {
        t: Time::from_flicks((t * SECOND as f64) as i64),
        v,
        shape: shape.into(),
        r#in: handle(-1).filter(|_| shape == "free"),
        out: handle(1).filter(|_| shape == "free"),
        ..Key::default()
    }
}

/// Along x with a jump in it, up and down, and nothing about z.
fn some() -> Axes {
    let mut axes = Axes::default();
    axes.x.keys = vec![
        key(0.0, -2.0, "line", 0.0),
        key(1.0, 3.0, "step", 0.0),
        key(1.5, 1.0, "auto", 0.0),
        key(3.0, 4.0, "auto", 0.0),
    ];
    axes.y.keys = vec![
        key(0.25, 0.5, "free", 7.0),
        key(1.25, 2.0, "jump", 0.0),
        key(2.0, 0.5, "free", -3.0),
        key(2.75, 1.0, "auto", 0.0),
    ];
    axes
}

const STILL: [f64; 3] = [9.0, 8.0, -1.5];

/// How far it is from where it should be, at 120 moments a second.
fn off(axes: &Axes, still: [f64; 3], to: &dyn Fn([f64; 3]) -> [f64; 3]) -> f64 {
    let all = (-20..400).map(|n| {
        let t = Time::from_flicks(n * SECOND / 120);
        let was = to(places_at(&some(), STILL, t, false));
        length(subtract(places_at(axes, still, t, false), was))
    });
    all.fold(0.0, f64::max)
}

fn seen(to: &dyn Fn([f64; 3]) -> [f64; 3], stands: [f64; 3]) -> Axes {
    let by = Elsewhere {
        to,
        still: [STILL, stands],
        off: 1e-5,
        round: |p| p,
    };
    axes_elsewhere(&some(), &by)
}

#[test]
fn an_axis_that_comes_from_one_alone_keeps_its_keys() {
    // Only further along z, where it has no keys and still needs none.
    let further = |p: [f64; 3]| [p[0], p[1], p[2] + 2.5];
    assert_eq!(seen(&further, further(STILL)), some());

    // A quarter around y, twice as large, and then somewhere else: x is z then.
    let turned = |p: [f64; 3]| [2.0 * p[2] + 1.0, 2.0 * p[1], 1.0 - 2.0 * p[0]];
    let new = seen(&turned, turned(STILL));
    let count = |axes: &Axes| axes.all().map(|axis| axis.keys.len());
    assert_eq!(count(&new), [0, 4, 4]);
    assert!(off(&new, turned(STILL), &turned) < 1e-12);
    let shapes = |axes: &Axes, i: usize| {
        let keys = &axes.all()[i].keys;
        keys.iter().map(|key| key.shape.clone()).collect::<Vec<_>>()
    };
    assert_eq!(shapes(&new, 2), shapes(&some(), 0));

    // Where it stands otherwise there, the axis without keys gets one.
    let new = seen(&turned, [0.0; 3]);
    assert_eq!(count(&new), [1, 4, 4]);
    assert!(off(&new, [0.0; 3], &turned) < 1e-12);
}

#[test]
fn axes_that_come_from_more_than_one_are_found_anew() {
    let lean = Quat::about([1.0, 2.0, 0.5], 0.7).unwrap();
    let leaning = |p: [f64; 3]| {
        let [x, y, z] = lean.turn(p);
        [x * 1.5 + 3.0, y * 0.4, z - 1.0]
    };
    let new = seen(&leaning, leaning(STILL));
    let far = off(&new, leaning(STILL), &leaning);
    assert!(far < 2e-5, "{far}");
    assert!(new.all().iter().all(|axis| axis.keys.len() < 80));

    // What only stands in one place does so there as well.
    let mut waits = Axes::default();
    waits.y.keys = vec![key(1.0, 2.0, "auto", 0.0)];
    let by = Elsewhere {
        to: &leaning,
        still: [STILL, leaning(STILL)],
        off: 1e-5,
        round: |p| p,
    };
    let new = axes_elsewhere(&waits, &by);
    let is = places_at(&new, leaning(STILL), Time::default(), false);
    let was = leaning([STILL[0], 2.0, STILL[2]]);
    assert!(length(subtract(is, was)) < 1e-9);
    assert!(new.all().iter().all(|axis| axis.keys.len() < 2));
}
