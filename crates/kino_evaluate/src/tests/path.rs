//! The curves between the points of a path.

use kino_document::{Calc, Point};
use kino_math::{Bezier, Time, add, length, on_curve, pow, sqrt, subtract, unit};

use crate::tests::Dice;
use crate::way::path::Path;
use crate::{curves_of, handles_of, passes_at};

fn points(places: &[[f64; 3]], shape: &str) -> Vec<Point> {
    let point = |p: &[f64; 3]| Point {
        p: *p,
        shape: shape.into(),
        ..Point::default()
    };
    places.iter().map(point).collect()
}

fn curves(points: &[Point]) -> Vec<Bezier> {
    curves_of(points, &handles_of(points))
}

/// The place after `s` meters of straight lines.
fn on_lines(places: &[[f64; 3]], mut s: f64) -> [f64; 3] {
    for two in places.windows(2) {
        let way = subtract(two[1], two[0]);
        if s <= length(way) {
            return [0, 1, 2].map(|i| two[0][i] + way[i] * s / length(way));
        }
        s -= length(way);
    }
    places[places.len() - 1]
}

#[test]
fn a_bend_is_also_passed_before_the_beginning_of_time() {
    let passed = |start: i64| {
        let mut all = points(&[[0.0; 3], [1.0, 0.0, 0.0], [3.0, 0.0, 0.0]], "corner");
        all[0].t = Some(Time::from_flicks(start));
        all[2].t = Some(Time::from_flicks(start + 1001));
        passes_at(&Calc::default(), &all, 1).unwrap().flicks() - start
    };
    assert!((1..1001).contains(&passed(0)));
    for start in [-1, -500, -1001, -90_000] {
        assert_eq!(passed(start), passed(0), "{start}");
    }
}

#[test]
fn corners_are_joined_by_straight_lines() {
    let mut dice = Dice(33);
    for round in 0..1000 {
        let mut places: Vec<_> = (0..2 + round % 7).map(|_| dice.place(20.0)).collect();
        // One of the lines is 40 meters long.
        let way = unit(dice.place(1.0)).unwrap().map(|x| x * 40.0);
        places.push(add(places[places.len() - 1], way));
        places.push(dice.place(20.0));
        let path = Path::through(&points(&places, "corner"));
        for (at, two) in path.stops.windows(2).enumerate() {
            let most = [1e-4, 1e-9][usize::from(at == places.len() - 3)];
            let on_the_way = (0..=20).map(|i| two[0] + (two[1] - two[0]) * f64::from(i) / 20.0);
            for s in on_the_way.chain([two[0] - 1e-3, two[0] + 1e-3, two[1] - 1e-3]) {
                let off = length(subtract(path.place(s), on_lines(&places, s.max(0.0))));
                assert!(off < most || (s < two[0] && off < 1e-4) || s < 0.0, "{off}");
            }
        }
    }
}

/// Whether a flat curve meets itself, or stops on its way.
fn has_a_loop(curve: &Bezier) -> bool {
    let [p0, p1, p2, p3] = curve.map(|[x, _, z]| [x, z]);
    let of = |f: &dyn Fn(usize) -> f64| [f(0), f(1)];
    let one = of(&|i| 3.0 * (p1[i] - p0[i]));
    let two = of(&|i| 3.0 * (p2[i] - 2.0 * p1[i] + p0[i]));
    let three = of(&|i| p3[i] - 3.0 * p2[i] + 3.0 * p1[i] - p0[i]);
    // Where it is the same at s and t: one + two·(s + t) + three·(s² + st + t²) = 0.
    let cross = |a: [f64; 2], b: [f64; 2]| a[0] * b[1] - a[1] * b[0];
    let sum = -cross(one, three) / cross(two, three);
    let along = |i: usize| (one[i] + two[i] * sum) * three[i];
    let square = three[0] * three[0] + three[1] * three[1];
    let product = sum * sum + (along(0) + along(1)) / square;
    let apart = sum * sum - 4.0 * product;
    let [s, t] = [-1.0, 1.0].map(|sign| (sum + sign * kino_math::sqrt(apart)) / 2.0);
    let meets = apart > 0.0 && s >= 0.0 && t <= 1.0;
    // How fast it goes at `u`, and the slowest place between the slowest of many.
    let speed = |u: f64| {
        let way = of(&|i| one[i] + 2.0 * two[i] * u + 3.0 * three[i] * u * u);
        kino_math::sqrt(way[0] * way[0] + way[1] * way[1])
    };
    let slowest = (0..=64).map(|i| f64::from(i) / 64.0);
    let slowest = slowest.min_by(|a, b| speed(*a).total_cmp(&speed(*b)));
    let near = slowest.unwrap_or_default();
    let (mut from, mut to) = ((near - 1.0 / 64.0).max(0.0), (near + 1.0 / 64.0).min(1.0));
    for _ in 0..60 {
        let [a, b] = [1.0, 2.0].map(|third| from + (to - from) * third / 3.0);
        if speed(a) < speed(b) {
            to = b;
        } else {
            from = a;
        }
    }
    let long = length(subtract(curve[3], curve[0]));
    meets || speed((from + to) / 2.0) <= long * 1e-9
}

#[test]
fn a_smooth_path_never_makes_a_loop_between_two_points() {
    let flat =
        |all: [[i32; 2]; 4]| has_a_loop(&all.map(|[x, z]| [f64::from(x), 0.0, f64::from(z)]));
    assert!(flat([[0, 0], [3, 2], [-2, 2], [1, 0]]));
    // This one has a cusp.
    assert!(flat([[0, 0], [1, 1], [0, 1], [1, 0]]));
    assert!(!flat([[0, 0], [1, 0], [2, 1], [3, 0]]));
    let mut dice = Dice(7);
    let (mut done, mut slowest) = (0, f64::MAX);
    while done < 10_000 {
        let mut places = vec![[0.0; 3]];
        let mut ways: Vec<[f64; 3]> = Vec::new();
        for _ in 0..3 + dice.below(5) {
            let [x, _, z] = dice.place(1.0);
            let way = unit([x, 0.0, z]).unwrap();
            // From a micrometer to ten meters, each size as often.
            let far = (0..dice.below(8)).fold(10.0, |far, _| far * 0.1);
            let far: f64 = (far * (0.1 + 0.9 * dice.part())).max(1e-6);
            places.push(add(places[places.len() - 1], way.map(|x| x * far)));
            ways.push(way);
        }
        // Whoever goes straight back has to stop for that.
        let back = |two: &[[f64; 3]]| length(add(two[0], two[1])) < 2.0 * 8.7e-4;
        if ways.windows(2).any(back) {
            continue;
        }
        done += 1;
        for curve in curves(&points(&places, "auto")) {
            assert!(!has_a_loop(&curve), "{places:?}");
            slowest = length(subtract(curve[3], curve[0])).min(slowest);
        }
    }
    assert!(slowest < 1e-5);
}

/// From 2 to 8 places, each between a millimetre and twenty metres from the one before, every
/// size as often, or at the same place. A third of the ways is level.
fn hills(dice: &mut Dice) -> Vec<[f64; 3]> {
    let mut places = vec![dice.place(20.0)];
    for _ in 0..=dice.below(7) {
        let mut way = dice.place(1.0);
        way[1] *= [0.0, 1.0, 1.0][dice.below(3) as usize];
        let far = 0.001 * pow(20_000.0, dice.part()) * [0.0, 1.0][usize::from(dice.below(9) > 0)];
        let way = unit(way).unwrap().map(|x| x * far);
        places.push(add(places[places.len() - 1], way));
    }
    places
}

#[test]
fn a_smooth_path_is_never_higher_or_lower_than_both_points_beside_it() {
    let mut dice = Dice(12);
    let (mut most, mut turns) = (0.0, 0.0);
    for _ in 0..10_000 {
        let all = points(&hills(&mut dice), "auto");
        for curve in curves(&all) {
            let [a, b] = [curve[0][1], curve[3][1]];
            for i in 0..=64 {
                let y = on_curve(&curve, f64::from(i) / 64.0)[1];
                most = f64::max(most, f64::max(y - a.max(b), a.min(b) - y));
            }
        }
        // It still comes in and goes out the same way.
        for both in handles_of(&all) {
            if let [Some(into), Some(out)] = both.map(|x| unit(x).filter(|_| length(x) > 1e-9)) {
                turns = length(add(into, out)).max(turns);
            }
        }
    }
    assert!(most < 1e-9 && turns < 1e-9, "{most} m, {turns}");
}

/// The handles of points at different places, if up were a direction like the others.
fn without_an_up(points: &[Point]) -> Vec<[[f64; 3]; 2]> {
    let ways = points.windows(2).map(|two| subtract(two[1].p, two[0].p));
    let ways: Vec<_> = ways.map(|way| (way, sqrt(length(way)))).collect();
    let handle = |at: usize, out: bool| {
        let before = at.checked_sub(1).map(|before| ways[before]);
        let beside = [before, ways.get(at).copied()];
        let (point, sign) = (&points[at], [-1.0, 1.0][usize::from(out)]);
        let by_hand = [point.r#in, point.out][usize::from(out)];
        let Some((way, step)) = beside[usize::from(out)] else {
            return by_hand.unwrap_or_default();
        };
        if point.shape != "auto" {
            return by_hand.unwrap_or(way.map(|x| sign * (x / 3.0)));
        }
        let through = match beside {
            [Some((a, last)), Some((b, next))] => {
                [0, 1, 2].map(|i| a[i] / last - (a[i] + b[i]) / (last + next) + b[i] / next)
            }
            _ => way.map(|x| x / step),
        };
        through.map(|x| sign * (x * step / 3.0))
    };
    let all = (0..points.len()).map(|at| [false, true].map(|out| handle(at, out)));
    all.collect()
}

#[test]
fn only_the_height_of_smooth_points_knows_what_is_up() {
    let (mut dice, mut held) = (Dice(13), 0);
    for round in 0..4000 {
        let level = round % 4 == 0;
        let mut places = hills(&mut dice);
        places.dedup();
        let height = [0.0, places[0][1]][round / 4 % 2];
        if level {
            places.iter_mut().for_each(|p| p[1] = height);
        }
        let mut all = points(&places, "auto");
        for point in all.iter_mut().filter(|_| !level) {
            point.shape = ["auto", "corner", "free"][dice.below(3) as usize].into();
            if point.shape == "free" && dice.below(4) > 0 {
                (point.r#in, point.out) = (Some(dice.place(5.0)), Some(dice.place(5.0)));
            }
        }
        // Equal numbers have the same bits here, but for the sign of a zero.
        let (is, was) = (handles_of(&all), without_an_up(&all));
        assert!(!level || curves_of(&all, &is) == curves_of(&all, &was));
        for ((is, was), point) in is.into_iter().zip(was).zip(&all) {
            assert!(
                [0, 1]
                    .iter()
                    .all(|i| is[*i][0] == was[*i][0] && is[*i][2] == was[*i][2])
            );
            assert!(is == was || (point.shape == "auto" && !level), "{point:?}");
            held += usize::from(is != was);
        }
    }
    assert!(held > 1000, "{held}");
}

#[test]
fn any_handles_make_a_path() {
    let (a, b) = ([1.0, 2.0, 3.0], [4.0, 6.0, 3.0]);
    for far in [0.0, 1e-7, 1.0, 1000.0, 1e12, 1e200] {
        let mut all = points(&[a, a, b, b, a, [1.0, 9.0, 3.0]], "free");
        for (at, point) in all.iter_mut().enumerate() {
            let side = [1.0, -1.0][at % 2] * far;
            (point.r#in, point.out) = (Some([side, 0.0, far]), Some([0.0, side, -far]));
        }
        let path = Path::through(&all);
        // Between two at one place it goes nowhere, whatever they say.
        assert_eq!((path.stops[1], path.stops[3]), (0.0, path.stops[2]));
        let mut all_over = (0..=50).map(|i| path.place(path.length() * f64::from(i) / 50.0));
        assert!(far > 1e100 || all_over.all(|p| p.iter().all(|x| x.is_finite())));
        let handles = handles_of(&all);
        assert!(handles[0] == handles[1] && handles[2] == handles[3]);
        assert_eq!(handles[2], [all[2].r#in.unwrap(), all[3].out.unwrap()]);
        let line = curves(&all);
        assert!(line[0] == [a; 4] && line[2] == [b; 4]);
    }
    // One that is free and says nothing goes straight, like a corner.
    let of = |shape| curves(&points(&[a, b, [0.0; 3]], shape));
    assert!(of("free") == of("corner") && of("newer") == of("auto"));
    assert_eq!(Path::through(&points(&[a], "free")).place(5.0), a);
}

#[test]
fn points_that_are_endlessly_far_apart_end_nothing() {
    let far = [[0.0; 3], [1e300, 0.0, 0.0], [0.0, -1e300, 5.0], [1.0; 3]];
    for shape in ["auto", "corner", "free"] {
        let path = Path::through(&points(&far, shape));
        for point in 0..far.len() {
            let part = path.part(point, 1.0);
            assert!((0.0..=1.0).contains(&part), "{shape} {point} {part}");
        }
    }
}
