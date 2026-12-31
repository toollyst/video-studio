//! When something is where on its path, and that the way stays as it is.

use kino_document::{Pace, Point, PointId, ShotId};
use kino_evaluate::{curves_of, handles_of, legs_of, passes_at};
use kino_math::{Bezier, Time, length, subtract};

use crate::tests::path::{Moving, SECOND, Three, every_second, part, point, some_path};
use crate::tests::random::Dice;
use crate::{Code, History, Refusal};

const MOMENT: i64 = SECOND / 1000;

fn bits(points: &[Point]) -> Vec<Vec<u64>> {
    let bits = |curve: &Bezier| curve.as_flattened().iter().map(|x| x.to_bits()).collect();
    let curves = curves_of(points, &handles_of(points));
    curves.iter().map(bits).collect()
}

fn t(point: &Point) -> i64 {
    point.t.unwrap().flicks()
}

fn times(points: &[Point]) -> Vec<Option<i64>> {
    points
        .iter()
        .map(|point| point.t.map(Time::flicks))
        .collect()
}

/// A path as `some_path` makes it, on which something stays at some points and is said to be fast
/// or slow. It may begin before the scene does.
fn some_pace(dice: &mut Dice) -> Vec<Point> {
    let mut points = some_path(dice);
    let mut later = dice.below(9) as i64 * -SECOND / 2;
    for point in points.iter_mut().filter(|point| point.t.is_some()) {
        point.t = Some(Time::from_flicks(t(point) + later));
        if dice.below(3) == 0 {
            point.stay = Time::from_flicks(dice.below(SECOND as usize) as i64);
            later += point.stay.flicks();
        }
        for pace in [&mut point.arrive, &mut point.leave] {
            *pace = match dice.below(4) {
                0 => Pace::Speed(part(dice) * 1000.0),
                1 => Pace::Word("even".into()),
                2 => Pace::Word("slow".into()),
                _ => Pace::default(),
            };
        }
    }
    points
}

/// The place of any point, or of one with a moment.
fn some(dice: &mut Dice, points: &[Point], timed: bool) -> usize {
    loop {
        let at = dice.below(points.len());
        if points[at].t.is_some() || !timed {
            return at;
        }
    }
}

fn said(refused: Result<(), Refusal>) -> (Code, String) {
    let refused = refused.unwrap_err();
    (
        refused.code,
        format!("{} | {}", refused.say, refused.fix.unwrap_or_default()),
    )
}

/// Any other of these commands.
fn another(dice: &mut Dice, points: &[Point]) -> String {
    let id = |at: usize| points[at].id;
    let (any, timed) = (id(dice.below(points.len())), id(some(dice, points, true)));
    let keep = dice.below(4) == 0;
    let to = [r#""auto""#, r#""even""#, r#""slow""#, "-4", "7.5", "900"][dice.below(6)];
    match dice.below(6) {
        0 => format!(r#"clearPointTime "point":"{any}""#),
        1 => {
            let speed = 0.01 + part(dice) * [1.0, 30.0, 1e6][dice.below(3)];
            format!(r#"setSpeed "from":"{timed}","speed":{speed},"keepRest":{keep}"#)
        }
        2 => "evenSpeed".into(),
        3 => format!(r#"setArrive "point":"{timed}","to":{to}"#),
        4 => format!(r#"setLeave "point":"{timed}","to":{to}"#),
        _ => {
            let stay = dice.below(2 * SECOND as usize);
            format!(r#"setStay "point":"{timed}","stay":{stay},"keepRest":{keep}"#)
        }
    }
}

/// Ten times on each of these paths: any point gets a moment, and any other command. How far it is
/// from there then at most, and how many of the others were done.
fn change(seed: u64, paths: usize) -> (f64, usize) {
    let (mut dice, mut moving) = (Dice(seed), Moving::new());
    let (mut worst, mut done) = (0.0_f64, 0);
    for _ in 0..paths {
        let points = some_pace(&mut dice);
        moving.put(&points);
        // It keeps only so many steps.
        moving.world.history = History::default();
        let (before, first) = (bits(&points), moving.world.project.to_files());
        for _ in 0..10 {
            let points = moving.points();
            let at = some(&mut dice, &points, false);
            let left = points[..at].iter().rev().find_map(Point::leaves);
            let to = left.map_or(-3 * SECOND, |t| t.flicks() + MOMENT)
                + dice.below(2 * SECOND as usize) as i64;
            moving.did(&format!(
                r#"setPointTime "point":"{}","t":{to}"#,
                points[at].id
            ));
            let off = length(subtract(moving.p(to), points[at].p));
            assert!(off < 1e-4, "{off} {to} {points:?}");
            worst = off.max(worst);
            assert!(bits(&moving.points()) == before, "{at} {points:?}");

            let points = moving.points();
            let what = another(&mut dice, &points);
            let is = if what == "evenSpeed" {
                let args = format!(r#"{{"placement":"{}"}}"#, moving.id);
                moving.world.run("motion.evenSpeed", &args).map(|_| ())
            } else {
                moving.does(&what)
            };
            done += usize::from(is.is_ok());
            assert!(bits(&moving.points()) == before, "{what} {points:?}");
            assert!(
                moving.world.project.broken().is_empty(),
                "{what} {points:?}"
            );
        }
        let last = moving.world.project.to_files();
        let many = moving.world.steps().0;
        for (name, is) in [("history.undo", &first), ("history.redo", &last)] {
            (0..many).for_each(|_| assert!(moving.world.run(name, "{}").is_ok()));
            assert!(moving.world.project.to_files() == *is, "{name}");
        }
    }
    (worst, done)
}

#[test]
fn the_way_stays_as_it_is_and_it_is_there_in_time() {
    let all = std::thread::scope(|scope| {
        let some = |seed| scope.spawn(move || change(seed, 250));
        [1, 2, 3, 4].map(some).map(|paths| paths.join().unwrap())
    });
    let worst = all.iter().fold(0.0, |worst, one| f64::max(worst, one.0));
    let done: usize = all.iter().map(|one| one.1).sum();
    println!("at most {worst} m off, and {done} other commands");
    assert!(done > 5000);
}

/// Five points in a row, ten meters and a second apart.
fn five() -> (Moving, Vec<Point>, Vec<i64>) {
    let places = [0.0, 10.0, 20.0, 30.0, 40.0].map(|x| [x, 0.0, 0.0]);
    let (mut moving, points) = (Moving::new(), every_second(&places));
    moving.put(&points);
    let before = points.iter().map(t).collect();
    (moving, points, before)
}

#[test]
fn what_comes_later_moves_along() {
    let more = SECOND * 13 / 10;
    for (what, rest, alone) in [
        (
            format!(r#"setPointTime "point":"P2","t":{}"#, 2 * SECOND + more),
            2..5,
            2,
        ),
        (format!(r#"setStay "point":"P1","stay":{more}"#), 2..5, 5),
        (
            r#"setSpeed "from":"P1","speed":4.347826086956522"#.into(),
            2..5,
            2,
        ),
    ] {
        for keep in [false, true] {
            let (mut moving, mut points, before) = five();
            // There is room for it.
            for (at, point) in points.iter_mut().enumerate().skip(3) {
                point.t = Some(Time::from_flicks((at as i64 + 4) * SECOND));
            }
            if what.contains("P1\",\"stay") {
                points[2].t = Some(Time::from_flicks(3 * SECOND));
            }
            moving.put(&points);
            let mut what = what.clone();
            for (at, point) in points.iter().enumerate() {
                what = what.replace(&format!("P{at}"), &point.id.to_string());
            }
            moving.did(&format!(r#"{what},"keepRest":{keep}"#));
            for (at, (is, was)) in moving.points().iter().zip(&points).enumerate() {
                let moves = if keep {
                    at == alone
                } else {
                    rest.contains(&at)
                };
                let by = if moves { 917_280_000 } else { 0 };
                assert_eq!(t(is) - t(was), by, "{what} {keep} {at}");
            }
            assert_eq!(before.len(), 5);
        }
    }
}

#[test]
fn it_stands_still_where_it_stays() {
    let (mut moving, points, before) = five();
    let id = points[2].id;
    let legs = |points: &[Point], moving: &Moving| {
        let legs = legs_of(&moving.world.project.settings.calc, points).legs;
        legs.iter().map(|leg| leg.time.flicks()).collect::<Vec<_>>()
    };
    let was = legs(&points, &moving);
    moving.did(&format!(r#"setStay "point":"{id}","stay":{}"#, 2 * SECOND));
    let now = moving.points();
    assert_eq!(
        (t(&now[2]), t(&now[3])),
        (before[2], before[3] + 2 * SECOND)
    );
    assert_eq!(legs(&now, &moving), was);
    for part in 0..=200 {
        let is = moving.p(before[2] + part * (SECOND / 100));
        assert_eq!(is.map(f64::to_bits), points[2].p.map(f64::to_bits));
    }
    assert!(
        moving.p(before[2] - MOMENT * 50)[0] < 20.0
            && moving.p(before[2] + 2050 * MOMENT)[0] > 20.0
    );
    // The last one stays as well, and the take is long enough for that.
    moving.did(&format!(
        r#"setStay "point":"{}","stay":{SECOND}"#,
        points[4].id
    ));
    let motion = moving.world.project.motions.values().next().unwrap();
    assert_eq!(motion.takes[0].range[1].flicks(), 7 * SECOND);
    assert_eq!(moving.points()[4].leaves().unwrap().flicks(), 7 * SECOND);
}

#[test]
fn it_is_as_fast_as_somebody_says() {
    let mut moving = Moving::new();
    let points = [
        point(0, [0.0; 3], Some(0)),
        point(1, [44.0, 0.0, 0.0], Some(SECOND * 32 / 10)),
    ];
    moving.put(&points);
    for (speed, wanted) in [(50.0 / 3.6, 2_235_340_800), (40_000.0, 776_160)] {
        moving.did(&format!(
            r#"setSpeed "from":"{}","speed":{speed}"#,
            points[0].id
        ));
        let is = t(&moving.points()[1]);
        assert!((is - wanted).abs() <= 1, "{is}");
    }
    // Two moments are a millisecond apart at least.
    let args = format!(
        r#"{{"placement":"{}","from":"{}","speed":1e9}}"#,
        moving.id, points[0].id
    );
    let why = moving.world.run("motion.setSpeed", &args).unwrap_err();
    assert_eq!(why.code.as_str(), "outOfRange");
    for name in ["setArrive", "setLeave"] {
        let point = points[usize::from(name == "setArrive")].id;
        let args = format!(
            r#"{{"placement":"{}","point":"{point}","to":-1}}"#,
            moving.id
        );
        let why = moving
            .world
            .run(&format!("motion.{name}"), &args)
            .unwrap_err();
        assert_eq!(why.code.as_str(), "outOfRange");
    }
}

#[test]
fn an_even_speed_is_the_same_everywhere() {
    let (mut dice, mut moving) = (Dice(35), Moving::new());
    for _ in 0..1000 {
        let points = some_pace(&mut dice);
        moving.put(&points);
        let args = format!(r#"{{"placement":"{}"}}"#, moving.id);
        moving.world.run("motion.evenSpeed", &args).unwrap();
        let (calc, now) = (moving.world.project.settings.calc.clone(), moving.points());
        let ends = |points: &[Point]| {
            let timed: Vec<_> = points.iter().filter(|point| point.t.is_some()).collect();
            let stays: Vec<_> = timed.iter().map(|point| point.stay).collect();
            (timed[0].t, timed[timed.len() - 1].t, stays)
        };
        assert_eq!(ends(&points), ends(&now));
        let mut speeds = Vec::new();
        for (was, is) in legs_of(&calc, &points)
            .legs
            .iter()
            .zip(legs_of(&calc, &now).legs)
        {
            if is.meters == 0.0 {
                assert_eq!(was.time, is.time);
            } else if is.time.flicks() > MOMENT + 1 {
                speeds.push(is.speed());
            }
        }
        let (least, most) = (
            speeds.iter().copied().fold(f64::MAX, f64::min),
            speeds.iter().copied().fold(0.0, f64::max),
        );
        assert!(
            speeds.is_empty() || most <= least * 1.001,
            "{least} {most} {points:?}"
        );
    }
}

#[test]
fn a_point_can_only_bend_the_path_and_have_a_moment_again() {
    let (mut moving, mut points, before) = five();
    (points[2].stay, points[2].arrive) = (Time::from_flicks(SECOND / 2), Pace::Speed(3.0));
    points[2].leave = Pace::Word("slow".into());
    moving.put(&points);
    let id = points[2].id;
    moving.did(&format!(r#"clearPointTime "point":"{id}""#));
    let bends = moving.points();
    let nothing = Point {
        t: None,
        stay: Time::default(),
        arrive: Pace::default(),
        leave: Pace::default(),
        ..points[2].clone()
    };
    assert_eq!(bends[2], nothing);
    let others = [before[0], before[1], before[3], before[4]].map(Some);
    assert_eq!(
        times(&bends),
        [others[0], others[1], None, others[2], others[3]]
    );
    let passed = passes_at(&moving.world.project.settings.calc, &bends, 2)
        .unwrap()
        .flicks();
    moving.did(&format!(r#"clearPointTime "point":"{id}""#));

    moving.did(&format!(r#"setPointTime "point":"{id}","t":{passed}"#));
    assert_eq!(
        times(&moving.points()),
        [others[0], others[1], Some(passed), others[2], others[3]]
    );
    moving.did(&format!(r#"clearPointTime "point":"{id}""#));
    assert_eq!(times(&moving.points()), times(&bends));
    moving.did(&format!(
        r#"setPointTime "point":"{id}","t":{}"#,
        passed + SECOND
    ));
    let later = [others[2], others[3]].map(|t| t.map(|t| t + SECOND));
    assert_eq!(
        times(&moving.points()),
        [
            others[0],
            others[1],
            Some(passed + SECOND),
            later[0],
            later[1]
        ]
    );
    for end in [&points[0], &points[4]] {
        let refused = said(moving.does(&format!(r#"clearPointTime "point":"{}""#, end.id)));
        assert_eq!(refused.0, Code::BadValue);
    }
}

fn apart(a: Three, b: Three) -> f64 {
    length(subtract(a, b))
}

#[test]
fn a_path_ends_where_it_comes_to_and_goes_on_smoothly() {
    let mut moving = Moving::new();
    let points = [
        point(0, [0.0; 3], Some(0)),
        point(1, [6.0, 0.0, 3.0], None),
        point(2, [10.0, 0.0, 0.0], Some(2 * SECOND)),
    ];
    moving.put(&points);
    let passed = passes_at(&moving.world.project.settings.calc, &points, 1);
    moving.did(&format!(r#"deletePoints "points":["{}"]"#, points[2].id));
    let now = moving.points();
    assert!(passed.is_some() && now[1].t == passed && now.len() == 2);
    assert!(apart(moving.p(t(&now[1])), points[1].p) < 1e-4);

    let new = |n: u64| PointId::new(n, [1; 10]);
    let go_on = format!(
        r#"setPointAt "t":{},"p":[20,0,-9],"point":"{}""#,
        4 * SECOND,
        new(8)
    );
    let bend = format!(
        r#"insertPoint "after":"{}","u":0.5,"by":[0,0,2],"point":"{}""#,
        points[0].id,
        new(7)
    );
    for by_hand in [false, true] {
        moving.put(&[points[0].clone(), points[2].clone()]);
        moving.did(&bend);
        if by_hand {
            moving.did(&format!(
                r#"setPointShape "point":"{}","shape":"free","out":[1,2,0]"#,
                points[2].id
            ));
        }
        moving.did(&go_on);
        let end = moving.points()[2].clone();
        let (into, out) = (end.r#in.unwrap(), end.out.unwrap());
        if by_hand {
            assert_eq!(out, [1.0, 2.0, 0.0]);
            continue;
        }
        let across = length(kino_math::cross(into, out)) / (length(into) * length(out));
        let along: f64 = into.iter().zip(out).map(|(a, b)| a * b).sum();
        assert!(across < 1.7e-4 && along < 0.0, "{into:?} {out:?}");
        assert!((length(out) - apart([20.0, 0.0, -9.0], points[2].p) / 3.0).abs() < 1e-5);
    }
}

/// What comes down to a floor by handles of its own, as a path does that was made of keys, goes on
/// along the floor from there. So does one that begins on it when it has to begin earlier.
#[test]
fn a_path_that_goes_on_is_never_lower_than_its_points() {
    let mut moving = Moving::new();
    let mut dice = Dice(24);
    let mut down = 0;
    for round in 0..200 {
        let mut roll = |far: f64| (part(&mut dice) - 0.5) * 2.0 * far;
        let floor = [2.0, 0.5, 0.0];
        let (high, handle) = (
            [0.0, 3.0, roll(3.0)],
            [roll(1.0), roll(1.0).abs(), roll(1.0)],
        );
        // Level, up or down from there.
        let to = [roll(9.0), [0.5, 0.5 + roll(2.0)][round % 2], roll(9.0)];
        let is_end = round % 4 < 2;
        let (first, second, then) = if is_end {
            (high, floor, 5)
        } else {
            (floor, high, 0)
        };
        let mut points = [
            point(0, first, Some(2 * SECOND)),
            point(1, second, Some(3 * SECOND)),
        ];
        let end = &mut points[usize::from(is_end)];
        end.shape = "free".into();
        *(if is_end { &mut end.r#in } else { &mut end.out }) = Some(handle);
        moving.put(&points);
        let new = PointId::new(9, [1; 10]);
        let then = then * SECOND;
        moving.did(&format!(
            r#"setPointAt "t":{then},"p":{to:?},"point":"{new}""#
        ));
        assert_eq!(moving.points().len(), 3);
        let new = if is_end { 3 * SECOND } else { 0 };
        let heights = (0..=200).map(|n| moving.p(new + n * SECOND / 100)[1]);
        let (least, most) = (to[1].min(0.5) - 1e-6, to[1].max(0.5) + 1e-6);
        for y in heights {
            assert!(
                (least..=most).contains(&y),
                "{round}: {y} {to:?} {handle:?}"
            );
        }
        down += usize::from(to[1] < 0.4);
    }
    assert!(down > 20, "{down}");
}

/// What is added after an end, or before a beginning, and taken out again leaves nothing behind for
/// what is added next.
#[test]
fn a_point_that_is_taken_out_does_not_count_any_more() {
    let mut dice = Dice(25);
    for round in 0..200 {
        let mut roll = |far: f64| (part(&mut dice) - 0.5) * 2.0 * far;
        let mut spot = || [0; 3].map(|_| roll(5.0));
        let is_end = round % 2 == 0;
        let mut points = [
            point(0, spot(), Some(2 * SECOND)),
            point(1, spot(), Some(3 * SECOND)),
        ];
        let end = &mut points[usize::from(is_end)];
        end.shape = "free".into();
        *(if is_end { &mut end.r#in } else { &mut end.out }) = Some(spot());
        let then = if is_end { 5 * SECOND } else { 0 };
        let (first, second) = (spot(), spot());
        let add = |moving: &mut Moving, p: [f64; 3], n: u64| {
            let id = PointId::new(n, [1; 10]);
            moving.did(&format!(
                r#"setPointAt "t":{then},"p":{p:?},"point":"{id}""#
            ));
            id
        };
        let mut ways = [true, false].map(|both| {
            let mut moving = Moving::new();
            moving.put(&points);
            if both {
                let id = add(&mut moving, first, 9);
                moving.did(&format!(r#"deletePoints "points":["{id}"]"#));
                assert_eq!(moving.points().len(), 2);
            }
            add(&mut moving, second, 10);
            moving
        });
        let [one, other] = ways.each_mut().map(|moving| moving.points());
        assert_eq!(one, other, "{round}");
    }
}

#[test]
fn what_cannot_be_says_why() {
    let (mut moving, mut points, _) = five();
    points[1].t = None;
    points[2].stay = Time::from_flicks(SECOND / 2);
    // Where the first point has no length on its way to the next.
    points[4].p = points[3].p;
    moving.put(&points);
    let id = |at: usize| points[at].id;
    let time = |at, t: i64| format!(r#"setPointTime "point":"{}","t":{t}"#, id(at));
    let before = moving.world.project.to_files();
    let nobody = PointId::default();
    let (unknown, bad, range) = (Code::UnknownId, Code::BadValue, Code::OutOfRange);
    for (what, code) in [
        (format!(r#"setPointTime "point":"{nobody}","t":0"#), unknown),
        (time(2, 0), range),
        (time(2, 3 * SECOND) + r#","keepRest":true"#, range),
        (time(2, i64::MAX - 9), range),
        (format!(r#"setPointTime "point":"{}""#, id(2)), bad),
        (time(2, 9) + r#","T":9"#, bad),
        (format!(r#"clearPointTime "point":"{}""#, id(0)), bad),
        (format!(r#"clearPointTime "point":"{}""#, id(4)), bad),
        (format!(r#"setSpeed "from":"{}","speed":0"#, id(0)), bad),
        (format!(r#"setSpeed "from":"{}","speed":-1"#, id(0)), bad),
        (format!(r#"setSpeed "from":"{}","speed":1"#, id(1)), bad),
        (format!(r#"setSpeed "from":"{}","speed":1"#, id(3)), bad),
        (format!(r#"setSpeed "from":"{}","speed":1"#, id(4)), bad),
        (
            format!(r#"setSpeed "from":"{}","speed":1e-300"#, id(0)),
            range,
        ),
        (
            format!(r#"setSpeed "from":"{}","speed":1e-300"#, id(2)),
            range,
        ),
        (
            format!(r#"setSpeed "from":"{}","speed":1e-30"#, id(2)),
            range,
        ),
        (
            format!(r#"setSpeed "from":"{}","speed":0.1,"keepRest":true"#, id(0)),
            range,
        ),
        (format!(r#"setStay "point":"{}","stay":9"#, id(1)), bad),
        (format!(r#"setArrive "point":"{}","to":"slow""#, id(1)), bad),
        (format!(r#"setLeave "point":"{}","to":"slow""#, id(1)), bad),
        (format!(r#"setLeave "point":"{}","to":"fast""#, id(2)), bad),
        (format!(r#"setLeave "point":"{}","to":1e999"#, id(2)), bad),
        (format!(r#"setStay "point":"{}","stay":-1"#, id(2)), bad),
        (
            format!(
                r#"setStay "point":"{}","stay":{SECOND},"keepRest":true"#,
                id(2)
            ),
            range,
        ),
    ] {
        assert_eq!(said(moving.does(&what)).0, code, "{what}");
        assert!(moving.world.project.to_files() == before, "{what}");
    }
    // What it says can be is so.
    let (_, why) = said(moving.does(&(time(2, 0) + r#","keepRest":true"#)));
    let wanted = "it can be there from 0.001 s to 2.499 s | say a moment, from 705600 to 1763294400 in flicks";
    assert_eq!(why, wanted);
    for t in [MOMENT, 2499 * MOMENT] {
        moving.did(&(time(2, t) + r#","keepRest":true"#));
    }
    let least = (0..5).map(|at| Point {
        t: Some(Time::from_flicks(at * (MOMENT - 1))),
        stay: Time::default(),
        ..points[at as usize].clone()
    });
    moving.put(&least.collect::<Vec<_>>());
    let args = format!(r#"{{"placement":"{}"}}"#, moving.id);
    let refused = said(moving.world.run("motion.evenSpeed", &args).map(|_| ()));
    assert_eq!(refused.0, range);
}

/// Three points, of which the middle one only bends the path, from before the scene begins until
/// after that, or never. Everything that asks when it passes there gets an answer.
#[test]
fn a_path_may_begin_before_the_scene() {
    let mut moving = Moving::new();
    let all = ["setPointTime", "setSpeed", "evenSpeed", "setStay", "move"];
    let all = [&all[..], &["clearPointTime", "deletePoints"]].concat();
    for (first, last) in (-10..1).flat_map(|at| [(at, at + 2), (at, at + 7), (at, 4)]) {
        let [first, last] = [first, last].map(|at| at * SECOND / 2);
        let points = [
            point(0, [0.0; 3], Some(first)),
            point(1, [6.0, 0.0, 3.0], None),
            point(2, [10.0, 0.0, 0.0], Some(last)),
            point(3, [12.0, 5.0, 0.0], Some(last + SECOND / 3)),
        ];
        let [a, b, c, d] = points.each_ref().map(|point| point.id);
        for what in &all {
            moving.put(&points);
            let args = match *what {
                "setPointTime" => format!(r#""point":"{b}","t":{}"#, last - SECOND / 5),
                "setSpeed" => format!(r#""from":"{a}","speed":7"#),
                "setStay" => format!(r#""point":"{a}","stay":{SECOND}"#),
                "clearPointTime" => format!(r#""point":"{c}""#),
                "deletePoints" => format!(r#""points":["{c}","{d}"]"#),
                "move" => format!(
                    r#""point":"{a}","t":{},"keepRest":true"#,
                    first - SECOND / 7
                ),
                _ => String::new(),
            };
            let name = format!("motion.{}", what.replace("move", "setPointTime"));
            let args = format!(r#"{{"placement":"{}",{args}}}"#, moving.id).replace(",}", "}");
            moving.world.run(&name, &args).unwrap();
            assert!(moving.world.project.broken().is_empty(), "{what} {first}");
            let now = moving.points();
            let legs = legs_of(&moving.world.project.settings.calc, &now);
            let is = legs.points[1].at.or(now[1].t).unwrap().flicks();
            assert!(apart(moving.p(is), points[1].p) < 1e-4, "{what} {first}");
        }
    }
}

/// The last moment there is comes long after the others.
#[test]
fn a_path_may_last_nearly_for_ever() {
    let mut moving = Moving::new();
    for first in [0, -9 * SECOND, i64::MIN] {
        let mut points = [
            point(0, [0.0; 3], Some(first)),
            point(1, [1e-9, 0.0, 0.0], Some(first + SECOND)),
            point(2, [10.0, 0.0, 0.0], Some(2 * SECOND)),
            point(3, [1e6, 0.0, 0.0], Some(i64::MAX)),
        ];
        points[2].stay = Time::from_flicks(SECOND);
        moving.put(&points);
        let args = format!(r#"{{"placement":"{}"}}"#, moving.id);
        moving.world.run("motion.evenSpeed", &args).unwrap();
        let now = moving.points();
        let brief = first + MOMENT;
        assert_eq!([0, 1, 3].map(|at| t(&now[at])), [first, brief, i64::MAX]);
        assert!(moving.world.project.broken().is_empty(), "{first}");
        let more = format!(r#"setStay "point":"{}","stay":9"#, points[0].id);
        assert_eq!(said(moving.does(&more)).0, Code::OutOfRange);
    }
}

#[test]
fn a_moment_of_the_film_is_answered_with_moments_of_the_film() {
    let (mut moving, points, _) = five();
    let refused = said(moving.does(&format!(r#"setPointTime "point":"{}","T":0"#, points[1].id)));
    let (_, film) = refused.1.split_once("In this shot, that is from ").unwrap();
    let first = film.split(['(', ')']).nth(1).unwrap();
    moving.did(&format!(
        r#"setPointTime "point":"{}","T":{first}"#,
        points[1].id
    ));
}

/// Something is put elsewhere while it stays at the middle one of three points.
#[test]
fn it_can_be_somewhere_else_while_it_stays() {
    let mut moving = Moving::new();
    let shot: ShotId = *moving.world.project.shots.keys().next().unwrap();
    for (begins, last) in [
        (0, false),
        (SECOND * 3 / 2, false),
        (0, true),
        (SECOND * 3 / 2, true),
    ] {
        let mut points = every_second(&[[0.0; 3], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]]);
        points[1].stay = Time::from_flicks(2 * SECOND);
        points[2].t = Some(Time::from_flicks(5 * SECOND));
        if last {
            points.pop();
        }
        moving.world.project.shots.get_mut(&shot).unwrap().1.time[0].t =
            Some(Time::from_flicks(begins));
        // Within, and after it left, when the shot may have begun before that.
        for at in [2 * SECOND, 4 * SECOND] {
            moving.put(&points);
            let text = format!(
                r#"{{"name":"motion.setPointAt","args":{{"placement":"{}","t":{at},"p":[1,2,3],"point":"{}","start":"{}"}},"by":"pe_me","seenShot":"{shot}"}}"#,
                moving.id,
                PointId::new(77, [1; 10]),
                PointId::new(78, [1; 10]),
            );
            let envelope = crate::Envelope::read(&text).unwrap();
            let world = &mut moving.world;
            world.history.run(&mut world.project, envelope).unwrap();
            let now = moving.points();
            assert!(moving.world.project.broken().is_empty() && now.len() == points.len() + 1);
            assert!(apart(moving.p(at), [1.0, 2.0, 3.0]) < 1e-9);
            assert_eq!(moving.p(SECOND), [10.0, 0.0, 0.0]);
            let stay = if at > 3 * SECOND {
                2 * SECOND
            } else {
                (begins - SECOND).max(0)
            };
            assert_eq!(now[1].stay.flicks(), stay, "{begins} {last}");
        }
    }
}

/// Whatever a hand does in the time of it, nothing is refused, and the way stays as it is.
#[test]
fn wherever_a_hand_lets_go_it_comes_as_near_as_it_can() {
    let (mut dice, mut exact) = (Dice(88), 0);
    for _ in 0..1000 {
        let (mut moving, points) = (Moving::new(), some_pace(&mut dice));
        moving.put(&points);
        let before = bits(&points);
        for _ in 0..10 {
            let was = moving.points();
            let keep = dice.below(2) == 0;
            let mut anywhere = || (dice.below(30 * SECOND as usize) as i64) - 10 * SECOND;
            let (to, from) = (anywhere(), anywhere());
            let timed = dice.below(2) == 0;
            let at = some(&mut dice, &was, timed);
            let what = dice.below(4);
            let more = format!(r#""t":{to},"keepRest":{keep},"nearest":true"#);
            match what {
                0 => {
                    moving.did(&format!(r#"setPointTime "point":"{}",{more}"#, was[at].id));
                    exact += usize::from(moving.points()[at].t.map(Time::flicks) == Some(to));
                }
                1 if was[at].t.is_some() => {
                    moving.did(&format!(r#"setStay "point":"{}",{more}"#, was[at].id));
                    let is = &moving.points()[at];
                    assert_eq!(is.t, was[at].t);
                    exact += usize::from(is.leaves().map(Time::flicks) == Some(to));
                }
                2 => {
                    moving.did(&format!(r#"shift "from":{from},"t":{to}"#));
                    for (is, was) in moving.points().iter().zip(&was) {
                        let later = was.t.map(|t| t.flicks() + to - from);
                        assert_eq!((is.t.map(Time::flicks), is.stay), (later, was.stay));
                    }
                }
                _ => {
                    // The last moment comes elsewhere, and any other one stays.
                    let timed: Vec<_> = was.iter().filter_map(|point| point.t).collect();
                    let [first, last] = [timed[0], timed[timed.len() - 1]].map(Time::flicks);
                    let fixed = first - SECOND - dice.below(SECOND as usize) as i64;
                    let to = last + dice.below(2 * SECOND as usize) as i64;
                    moving.did(&format!(
                        r#"stretch "from":{last},"t":{to},"fixed":{fixed}"#
                    ));
                    let now = moving.points();
                    let now = now.iter().rev().find_map(|point| point.t);
                    assert_eq!(now.map(Time::flicks), Some(to));
                }
            }
            let now = moving.points();
            assert!(bits(&now) == before, "{what} {was:?}");
            let timed: Vec<_> = now.iter().filter(|point| point.t.is_some()).collect();
            for two in timed.windows(2) {
                let apart = t(two[1]) - two[0].leaves().unwrap().flicks();
                assert!(apart >= MOMENT, "{what} {keep} {apart} {was:?}");
            }
        }
    }
    println!("{exact} came exactly there");
    assert!(exact > 1000);
}

#[test]
fn how_long_and_until_when_are_not_said_both() {
    let (mut moving, points, before) = five();
    let id = points[1].id;
    moving.did(&format!(
        r#"setStay "point":"{id}","t":{}"#,
        before[1] + SECOND / 2
    ));
    assert_eq!(moving.points()[1].stay.flicks(), SECOND / 2);
    assert_eq!(t(&moving.points()[2]), before[2] + SECOND / 2);
    for what in [
        format!(r#"setStay "point":"{id}","stay":1,"t":1"#),
        format!(r#"setStay "point":"{id}","keepRest":true"#),
        r#"shift "by":1,"from":1,"t":2"#.into(),
        r#"shift "from":1"#.into(),
        r#"shift "t":1"#.into(),
        r#"stretch "rate":2,"from":1,"t":2"#.into(),
        r#"stretch "from":5,"fixed":5,"t":7"#.into(),
        // It would go the other way around.
        format!(r#"stretch "from":{SECOND},"t":{}"#, -SECOND),
    ] {
        let was = moving.points();
        let (code, why) = said(moving.does(&what));
        let codes = [Code::BadValue, Code::OutOfRange];
        assert!(codes.contains(&code), "{what}: {why}");
        assert!(moving.points() == was);
    }
}
