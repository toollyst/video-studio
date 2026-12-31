//! What is said about how something moves from point to point, held against the path itself.

use kino_document::{Field, Is, Json, Pace};
use kino_evaluate::{curves_of, handles_of, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Time, length, on_curve, subtract};

use crate::answer::line;
use crate::tests::here::{BOX, Dice, World, between, points_of, some_place};

const SECOND: i64 = FLICKS_PER_SECOND;

fn number(json: &Json, name: &str) -> f64 {
    let mut number = f64::NAN;
    let there = json.get(name).unwrap().clone();
    number.read(there, &mut Vec::new()).unwrap();
    number
}

fn list<'a>(json: &'a Json, name: &str) -> &'a [Json] {
    match &json
        .get(name)
        .unwrap_or_else(|| panic!("{}", line(json)))
        .is
    {
        Is::List(all) => all,
        _ => panic!(),
    }
}

fn legs(world: &mut World) -> Json {
    let args = format!(r#"{{"placement":"{}"}}"#, world.id(BOX));
    world.ask("motion.legs", &args)
}

#[test]
fn the_numbers_are_those_of_the_path() {
    let (mut dice, mut world) = (Dice(6), World::new());
    let mut worst = [0.0; 3];
    for _ in 0..1000 {
        // It may begin before the scene does.
        let mut t = dice.below(9) as i64 * -SECOND;
        let (count, mut p) = (2 + dice.below(7), some_place(&mut dice));
        let points = (0..count).map(|at| {
            t += dice.below(3 * SECOND as usize) as i64 + SECOND / 500;
            if dice.below(4) > 0 {
                p = some_place(&mut dice);
            }
            let ends = at == 0 || at + 1 == count;
            ((ends || dice.below(3) > 0).then_some(t), p)
        });
        let points: Vec<_> = points.collect();
        world.path(BOX, &points);
        for point in points_of(&mut world.project) {
            point.shape = ["auto", "corner", "free"][dice.below(3)].into();
            // Shorter than until the next one.
            point.stay = Time::from_flicks([0, SECOND / 1000 - 1][dice.below(2)]);
            for pace in [&mut point.arrive, &mut point.leave] {
                let speed = Pace::Speed(between(&mut dice, 0.0, 99.0));
                *pace = [speed, Pace::Word("even".into()), Pace::default()][dice.below(3)].clone();
            }
        }
        let points = world.points(BOX);
        let said = legs(&mut world);
        let long: Vec<f64> = curves_of(&points, &handles_of(&points))
            .iter()
            .map(|curve| {
                let places = (0..=4096).map(|i| on_curve(curve, f64::from(i) / 4096.0));
                let places: Vec<_> = places.collect();
                places
                    .windows(2)
                    .map(|two| length(subtract(two[1], two[0])))
                    .sum()
            })
            .collect();
        let timed: Vec<_> = (0..count).filter(|at| points[*at].t.is_some()).collect();
        assert_eq!(list(&said, "legs").len(), timed.len() - 1);
        for (two, leg) in timed.windows(2).zip(list(&said, "legs")) {
            let meters: f64 = long[two[0]..two[1]].iter().sum();
            let off = (number(leg, "meters") - meters).abs();
            assert!(off < 1e-3, "{off} {points:?}");
            let time =
                points[two[1]].t.unwrap().flicks() - points[two[0]].leaves().unwrap().flicks();
            assert_eq!(number(leg, "time"), time as f64);
            let seconds = time as f64 / SECOND as f64;
            let kmh = (number(leg, "kmh") - meters / seconds * 3.6).abs();
            if seconds >= 0.1 {
                assert!(kmh < 0.01, "{kmh} {points:?}");
                worst = [f64::max(worst[0], off), f64::max(worst[1], kmh), worst[2]];
            }
        }
        for (point, is) in points.iter().zip(list(&said, "points")) {
            let passes = &is.get("passes").unwrap().is;
            assert_eq!(*passes == Is::Nothing, point.t.is_some());
            if point.t.is_none() {
                let t = Time::from_flicks(number(is, "passes") as i64);
                let there = whereabouts(&world.project, world.id(BOX), t).unwrap();
                let off = length(subtract(there.p, point.p));
                assert!(off < 1e-4, "{off} {points:?}");
                worst[2] = f64::max(worst[2], off);
            }
        }
    }
    println!("at most {worst:?} m, km/h and m off");
}

/// Two points, 44 meters and 3.2 seconds apart.
fn two() -> World {
    let mut world = World::new();
    world.path(
        BOX,
        &[
            (Some(0), [0.0; 3]),
            (Some(SECOND * 32 / 10), [44.0, 0.0, 0.0]),
        ],
    );
    world
}

fn less(said: &Json) -> Option<(String, f64, f64)> {
    assert!(said.get("changed").is_some(), "{}", line(said));
    said.get("less")?;
    let [one] = list(said, "less") else { panic!() };
    let what = one.get("what").unwrap().is.text().unwrap();
    Some((what.into(), number(one, "asked"), number(one, "is")))
}

#[test]
fn a_speed_is_reached_or_it_says_what_it_is_instead() {
    let mut world = two();
    let id = world.id(BOX);
    let [first, last] = [0, 1].map(|at| world.points(BOX)[at].id);
    let speed = |speed: f64| format!(r#"{{"placement":"{id}","from":"{first}","speed":{speed}}}"#);
    assert_eq!(
        less(&world.run("motion.setSpeed", &speed(50.0 / 3.6))),
        None
    );
    let kmh = number(&list(&legs(&mut world), "legs")[0], "kmh");
    assert!((kmh - 50.0).abs() < 0.01, "{kmh}");
    // It would take less than a millisecond, and nothing does.
    let no = line(&world.run("motion.setSpeed", &speed(1e9)));
    assert!(no.contains("at most 44000 meters per second"), "{no}");

    // Ten meters per second on average.
    world.run("motion.setSpeed", &speed(10.0));
    let args = |to: f64| format!(r#"{{"placement":"{id}","point":"{last}","to":{to}}}"#);
    for (asked, really, file) in [(60.0, 30.0, 60.0), (20.0, 20.0, 20.0), (0.0, 0.0, 0.0)] {
        let said = less(&world.run("motion.setArrive", &args(asked)));
        let is = number(&list(&legs(&mut world), "points")[1], "in");
        assert!((is - really).abs() < 1e-6, "{is}");
        match said {
            Some((what, said, now)) => assert!((what.as_str(), said, now) == ("arrive", asked, is)),
            None => assert_eq!(is, asked),
        }
        assert_eq!(world.points(BOX)[1].arrive, Pace::Speed(file));
    }

    // What was slower before is only said again when it is another number.
    world.run("motion.setArrive", &args(60.0));
    assert_eq!(less(&world.run("motion.setArrive", &args(60.0))), None);
    assert_eq!(
        less(&world.run("motion.evenSpeed", &format!(r#"{{"placement":"{id}"}}"#))),
        None
    );
    world.run("motion.setArrive", &args(60.0));
    let (_, asked, is) = less(&world.run("motion.setSpeed", &speed(5.0))).unwrap();
    assert!(asked == 60.0 && (is - 15.0).abs() < 1e-6);

    // Nothing moves the floor.
    let still = format!(r#"{{"placement":"{}"}}"#, world.id(0));
    assert_eq!(
        line(&world.ask("motion.legs", &still)).trim(),
        r#"{"points":[],"legs":[]}"#
    );
}
