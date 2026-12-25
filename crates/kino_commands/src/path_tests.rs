//! Changing the shape of a path, and what stays as it is.

use std::f64::consts::{FRAC_PI_6, TAU};
use std::ops::Range;

use kino_document::{PlacementId, Point, PointId};
use kino_evaluate::whereabouts;
use kino_math::{FLICKS_PER_SECOND, Quat, Time, add, length, subtract};

use crate::Refusal;
use crate::random::Dice;
use crate::tests::World;

pub const SECOND: i64 = FLICKS_PER_SECOND;
pub type Three = [f64; 3];

pub fn part(dice: &mut Dice) -> f64 {
    dice.below(1 << 30) as f64 / f64::from(1 << 30)
}

pub fn way(dice: &mut Dice) -> Three {
    [0; 3].map(|_| part(dice) * 2.0 - 1.0)
}

pub fn point(at: usize, p: Three, t: Option<i64>) -> Point {
    Point {
        id: PointId::new(at as u64 + 1, [0; 10]),
        p,
        t: t.map(Time::from_flicks),
        ..Point::default()
    }
}

/// Points at these places, one every second.
pub fn every_second(places: &[Three]) -> Vec<Point> {
    let each = |(at, p): (usize, &Three)| point(at, *p, Some(at as i64 * SECOND));
    places.iter().enumerate().map(each).collect()
}

fn ids(points: &[Point]) -> String {
    let all: Vec<_> = points.iter().map(|point| point.id.to_string()).collect();
    format!("{all:?}")
}

/// From 2 to 8 points in one to three seconds, from a centimeter to 20 meters apart or at one
/// place, of any shape, some without a moment.
pub fn some_path(dice: &mut Dice) -> Vec<Point> {
    let count = 2 + dice.below(7);
    let long = SECOND + dice.below(2 * SECOND as usize) as i64;
    let some = |_| dice.below(long as usize) as i64;
    let mut times: Vec<_> = (0..count).map(some).collect();
    times.sort_unstable();
    let (mut p, mut last) = (way(dice).map(|x| x * 9.0), -SECOND);
    let points = times.into_iter().enumerate().map(|(at, t)| {
        if dice.below(4) > 0 {
            let far = [0.02, 1.0, 20.0][dice.below(3)] / 1.74;
            p = add(p, way(dice).map(|x| x * far));
        }
        let ends = at == 0 || at + 1 == count;
        // At least two milliseconds after the one before.
        last = t.max(last + SECOND / 500);
        let mut point = point(at, p, (ends || dice.below(3) > 0).then_some(last));
        point.shape = ["auto", "corner", "free"][dice.below(3)].into();
        if point.shape == "free" && dice.below(8) > 0 {
            let far = part(dice) * 10.0 / 1.74;
            point.r#in = Some(way(dice).map(|x| x * far));
            point.out = Some(way(dice).map(|x| x * far));
        }
        point
    });
    points.collect()
}

pub struct Moving {
    pub world: World,
    pub id: PlacementId,
}

impl Moving {
    pub fn new() -> Self {
        let world = World::new();
        let id = world.project.motions.keys().next().unwrap().1;
        Self { world, id }
    }

    pub fn put(&mut self, points: &[Point]) {
        let motion = self.world.project.motions.values_mut().next().unwrap();
        let position = motion.takes[0].layers[0].position.as_mut().unwrap();
        position.path.as_mut().unwrap().points = points.to_vec();
        self.world.project.check();
    }

    pub fn points(&self) -> Vec<Point> {
        let motion = self.world.project.motions.values().next().unwrap();
        let position = motion.takes[0].layers[0].position.as_ref().unwrap();
        position.path.as_ref().unwrap().points.clone()
    }

    /// Runs a command: its name without the `motion.`, and its arguments but the placement.
    pub fn does(&mut self, what: &str) -> Result<(), Refusal> {
        let (name, args) = what.split_once(' ').unwrap();
        let args = format!(r#"{{"placement":"{}",{args}}}"#, self.id);
        let name = ["motion.", ""][usize::from(name.contains('.'))].to_string() + name;
        self.world.run(&name, &args).map(|_| ())
    }

    pub fn did(&mut self, what: &str) {
        self.does(what).unwrap();
    }

    pub fn p(&self, t: i64) -> Three {
        let t = Time::from_flicks(t);
        whereabouts(&self.world.project, self.id, t).unwrap().p
    }

    /// Where it is in one of so many frames, from a second before its path to a second after it.
    fn frames(&self, one_of: usize) -> Vec<Three> {
        let last = self.points().iter().filter_map(|point| point.t).max();
        let last = last.unwrap_or_default().flicks() / (SECOND / 24) + 25;
        let all = (-24..=last).step_by(one_of);
        all.map(|n| self.p(n * (SECOND / 24))).collect()
    }

    /// Every moment, as the files have it.
    fn times(&self) -> Vec<String> {
        let files = self.world.project.to_files().into_values();
        let all: String = files
            .map(|bytes| String::from_utf8(bytes).unwrap())
            .collect();
        let parts = all.split(r#""t":"#).skip(1);
        parts
            .map(|t| t.split([',', '}']).next().unwrap().into())
            .collect()
    }
}

/// How far the two are apart at most.
fn most(a: &[Three], b: &[Three]) -> f64 {
    let off = a.iter().zip(b).map(|(a, b)| length(subtract(*a, *b)));
    assert!(a.iter().chain(b).flatten().all(|x| x.is_finite()));
    off.fold(0.0, f64::max)
}

/// How far a new point moves anything at most, in this many random paths.
fn put_in(seed: u64, paths: usize) -> f64 {
    let (mut dice, mut moving) = (Dice(seed), Moving::new());
    let mut worst = 0.0;
    for _ in 0..paths {
        let points = some_path(&mut dice);
        moving.put(&points);
        let before = moving.frames(1);
        let after = points[dice.below(points.len() - 1)].id;
        let (u, new) = (0.001 + 0.998 * part(&mut dice), dice.id("pt"));
        let what = format!(r#"insertPoint "after":"{after}","u":{u},"point":{new}"#);
        moving.did(&what);
        assert_eq!(moving.points().len(), points.len() + 1);
        let off = most(&before, &moving.frames(1));
        assert!(off < 1e-4, "{off} {what} {points:?}");
        worst = off.max(worst);
    }
    worst
}

fn put_in_many(paths: usize) {
    let all = std::thread::scope(|scope| {
        let some = |seed| scope.spawn(move || put_in(seed, paths / 4));
        let all = [1, 2, 3, 4].map(some);
        all.map(|one| one.join().unwrap())
    });
    let most = all.into_iter().fold(0.0, f64::max) * 1000.0;
    println!("at most {most} mm");
}

#[test]
fn a_new_point_changes_nothing() {
    put_in_many(1000);
}

#[test]
#[ignore = "takes minutes: nice -n -20 cargo nextest run --release -p kino_commands --run-ignored only"]
fn a_new_point_changes_nothing_in_ten_thousand_paths() {
    put_in_many(10_000);
}

#[test]
fn moved_points_keep_their_moments() {
    let (mut dice, mut moving) = (Dice(4), Moving::new());
    for _ in 0..1000 {
        let mut points = some_path(&mut dice);
        moving.put(&points);
        let before = moving.times();
        let chosen: Vec<usize> = (0..=dice.below(4))
            .map(|_| dice.below(points.len()))
            .collect();
        let by = way(&mut dice).map(|x| (x * 9e6).round() / 1e6);
        let some: Vec<_> = chosen.iter().map(|at| points[*at].clone()).collect();
        let what = format!(r#"movePoints "points":{},"by":{by:?}"#, ids(&some));
        moving.did(&what);
        for at in kino_math::set(chosen) {
            let point = &mut points[at];
            point.p = add(point.p, by).map(|x| (x * 1e6).round() / 1e6);
            if let Some(t) = point.t {
                assert!(length(subtract(moving.p(t.flicks()), point.p)) < 1e-9);
            }
        }
        assert_eq!(moving.points(), points);
        assert_eq!(moving.times(), before);
    }
}

#[test]
fn a_point_with_handles_of_its_own_changes_nothing_at_first() {
    let (mut dice, mut moving) = (Dice(5), Moving::new());
    for _ in 0..1000 {
        let points = some_path(&mut dice);
        moving.put(&points);
        let (before, index) = (moving.frames(3), dice.below(points.len()));
        let id = points[index].id;
        let shape = |shape| format!(r#"setPointShape "point":"{id}","shape":"{shape}""#);
        moving.did(&shape("free"));
        let off = most(&before, &moving.frames(3));
        assert!(off < 1e-4, "{off} {id} {points:?}");
        assert!(moving.points()[index].out.is_some());
        moving.did(&shape("auto"));
        let now = &moving.points()[index];
        assert_eq!((&*now.shape, now.r#in, now.out), ("auto", None, None));
    }
    // Several at one place are one corner, whichever of them is asked.
    let b = [4.0, 0.0, 1.0];
    let all = every_second(&[[0.0; 3], b, b, [8.0, 0.0, 0.0]]);
    for one in [1, 2] {
        moving.put(&all);
        let id = all[one].id;
        let what = format!(r#"setPointShape "point":"{id}","shape":"free","in":[0,0,-3]"#);
        moving.did(&what);
        let points = moving.points();
        assert_eq!(points[1].out, points[2].out);
        assert_eq!(
            [1, 2].map(|at| points[at].r#in),
            [Some([0.0, 0.0, -3.0]); 2]
        );
        assert!(points[0].shape == "auto" && points[3].shape == "auto");
    }
}

#[test]
fn a_moment_in_a_path_that_was_bent_never_sends_it_too_far_and_back() {
    let (mut dice, mut moving) = (Dice(9), Moving::new());
    let along = |far: &[f64]| every_second(&far.iter().map(|x| [*x, 0.7, 0.0]).collect::<Vec<_>>());
    let (goes, rests) = (along(&[0.0, 10.0, 20.0]), along(&[0.0, 10.0, 10.0, 20.0]));
    let aside = Some([10.0, 0.7, 3.0]);
    let mut asks = vec![(&rests, 15, aside), (&rests, 20, aside)];
    asks.extend((1..10).map(|tenth| (&goes, tenth, None)));
    asks.extend((1..5).map(|tenth| (&goes, tenth, Some([0.3, 0.7, 0.2]))));
    for (points, tenth, p) in asks {
        moving.put(points);
        // Whoever presses twice on the line never sees that there are handles now.
        let (after, new) = (points[0].id, dice.id("pt"));
        let what = format!(r#"insertPoint "after":"{after}","u":0.5,"point":{new}"#);
        moving.did(&what);
        let (t, beside) = (tenth * SECOND / 10, p.is_none() && tenth < 5);
        let p = p.unwrap_or_else(|| add(moving.p(t), [0.0, 0.0, 0.05]));
        let what = format!(r#"setPointAt "t":{t},"p":{p:?},"point":{}"#, dice.id("pt"));
        moving.did(&what);
        assert!(length(subtract(moving.p(t), p)) < 2e-6);
        // Two handles of 5/3 m where the curve is cut: what one of them loses the other one keeps.
        let now = moving.points();
        let handles = [now[0].out, now[2].r#in].map(|x| x.unwrap_or_default()[0]);
        assert!(!beside || (handles[0] - handles[1] - 5.0 / 3.0).abs() < 1e-5);
        let x: Vec<_> = (0..600).map(|n| moving.p(n * SECOND / 200)[0]).collect();
        let back = x.windows(2).find(|x| x[1] < x[0] - 1e-6);
        assert!(back.is_none(), "{back:?} {tenth} {p:?}");
    }
}

#[test]
fn without_its_first_point_a_path_begins_when_it_was_passed() {
    let (mut moving, mut before) = (Moving::new(), Moving::new());
    let line = |times: &[Option<i64>]| -> Vec<Point> {
        let place = |at: usize| [at as f64 * 3.0, 0.0, (at % 2) as f64];
        let all = times.iter().enumerate();
        all.map(|(at, t)| point(at, place(at), *t)).collect()
    };
    let mut without = |points: &[Point], gone: Range<usize>| {
        moving.put(points);
        moving.did(&format!(r#"deletePoints "points":{}"#, ids(&points[gone])));
        (moving.points(), moving.p(SECOND))
    };
    let all = line(&[Some(0), Some(SECOND), Some(2 * SECOND)]);
    assert_eq!(without(&all, 0..1).0, all[1..]);
    assert_eq!(without(&all, 1..2).0, [all[0].clone(), all[2].clone()]);
    let stands = &before.world.project.placements[&before.id].1.at.p;
    let stands = *stands.fixed().unwrap();
    assert_eq!(without(&all, 0..3), (vec![], stands));

    let bends = line(&[Some(0), None, Some(2 * SECOND), None]);
    before.put(&bends);
    let passed = without(&bends, 0..1).0[0].t.unwrap().flicks();
    let off = |t| length(subtract(before.p(t), bends[1].p));
    assert!(off(passed) < 1e-4 && off(passed - SECOND / 100) > 1e-3);
    // The path after the last moment never was passed. It begins when the old one did.
    assert_eq!(without(&bends, 0..3).0[0].t, bends[0].t);
    // Before its first moment it stands there, and nobody passes anything.
    let late = line(&[None, None, Some(SECOND)]);
    assert_eq!(without(&late, 0..1).0, late[1..]);
    for gap in [SECOND / 1000, SECOND / 1000 - 5, 1] {
        let left = without(&line(&[Some(0), None, Some(gap), Some(SECOND)]), 0..1).0;
        assert!(left[0].t >= Some(Time::default()) && left[0].t < left[1].t);
    }
}

#[test]
fn whatever_the_path_is_its_points_can_be_changed() {
    let mut moving = Moving::new();
    let (a, b) = ([0.0, 1.0, 0.0], [4.0, 3.0, 0.0]);
    let new = PointId::new(9, [9; 10]);
    let paths: [&[Three]; 5] = [&[a, a, b, b], &[a], &[a, b, a, b], &[a, a, a], &[a, b, a]];
    let with = |places| [0.0, 1.0, 1e3].map(|far| (places, far));
    for (places, far) in paths.iter().flat_map(with) {
        let mut points = every_second(places);
        for point in &mut points {
            point.shape = "free".into();
            (point.r#in, point.out) = (Some([-far, 0.0, far]), Some([far, far, 0.0]));
        }
        let (all, one) = (ids(&points), points[0].id);
        for what in [
            format!(r#"movePoints "points":{all},"by":[1,0,-2]"#),
            format!(r#"setPointShape "point":"{one}","shape":"corner""#),
            format!(r#"insertPoint "after":"{one}","u":0.3,"point":"{new}""#),
            format!(r#"deletePoints "points":["{one}"]"#),
        ] {
            moving.put(&points);
            let is_last = what.starts_with("insert") && points.len() == 1;
            assert_eq!(moving.does(&what).is_ok(), !is_last, "{what}");
            most(&moving.frames(1), &[]);
        }
    }
    // Two that are moved together still are a place to rest, also with a new one between them.
    let rest = every_second(&[a, b, b, a]);
    moving.put(&rest);
    let what = format!(r#"movePoints "points":{},"by":[0,0,5]"#, ids(&rest[1..3]));
    moving.did(&what);
    let after = rest[1].id;
    let what = format!(r#"insertPoint "after":"{after}","u":0.5,"point":"{new}""#);
    moving.did(&what);
    for t in [SECOND, SECOND * 5 / 4, SECOND * 2] {
        assert_eq!(moving.p(t), [4.0, 3.0, 5.0]);
    }
}

/// What is refused: the command, its arguments and why. F and L are the first and the last
/// point, and N is not there.
const REFUSED: &str = r#"
movePoints "points":["F","N"],"by":[1,0,0] UnknownId
movePoints "points":["F"],"by":[1.7e308,0,0] OutOfRange
setPointShape "point":"N","shape":"auto" UnknownId
setPointShape "point":"F","shape":"round" BadValue
setPointShape "point":"F","shape":"auto","in":[1,0,0] BadValue
insertPoint "after":"N","u":0.5,"point":"N" UnknownId
insertPoint "after":"F","u":0,"point":"N" BadValue
insertPoint "after":"F","u":1,"point":"N" BadValue
insertPoint "after":"L","u":0.5,"point":"N" BadValue
insertPoint "after":"F","u":0.5,"point":"L" BadValue
deletePoints "points":["N"] UnknownId
"#;

#[test]
fn what_cannot_be_says_why_and_everything_can_be_taken_back() {
    let (mut dice, mut moving) = (Dice(6), Moving::new());
    let points = every_second(&[[1.7e308; 3]; 4]);
    let (none, id) = (PointId::new(99, [9; 10]), moving.id);
    let floor = *moving.world.project.placements.keys().next().unwrap();
    moving.put(&points);
    let far = moving.world.project.to_files();
    for line in REFUSED.trim().lines() {
        let (what, code) = line.rsplit_once(' ').unwrap();
        let ids = [("F", points[0].id), ("L", points[3].id), ("N", none)];
        let what = ids.iter().fold(what.to_string(), |what, (letter, id)| {
            what.replace(&format!(r#""{letter}""#), &format!(r#""{id}""#))
        });
        let refused = |moving: &mut Moving| format!("{:?}", moving.does(&what).unwrap_err().code);
        assert_eq!(refused(&mut moving), code, "{line}");
        assert!(moving.world.project.to_files() == far);
        // Something that does not move, and something that is not there.
        for other in [floor, PlacementId::new(5, [5; 10])] {
            moving.id = other;
            assert_eq!(refused(&mut moving), "UnknownId");
        }
        moving.id = id;
    }

    moving.put(&every_second(&[0; 4].map(|_| way(&mut dice))));
    let (start, steps) = (moving.world.project.to_files(), moving.world.steps());
    moving.did(r#"movePoints "points":[],"by":[1,0,0]"#);
    assert_eq!(moving.world.steps(), steps);
    for _ in 0..1000 {
        let now = moving.points();
        let some = |dice: &mut Dice| now[dice.below(now.len())].id;
        let (one, two, by) = (some(&mut dice), some(&mut dice), way(&mut dice));
        let (u, new) = (0.01 + 0.98 * part(&mut dice), dice.id("pt"));
        let shape = ["auto", "corner", "free"][dice.below(3)];
        // There are always some left.
        let what = match dice.below(if now.len() > 4 { 5 } else { 4 }) {
            0 => format!(r#"movePoints "points":["{one}","{two}"],"by":{by:?}"#),
            1 => format!(r#"setPointShape "point":"{one}","shape":"{shape}""#),
            4 => format!(r#"deletePoints "points":["{one}","{two}"]"#),
            _ => format!(r#"insertPoint "after":"{one}","u":{u},"point":{new},"by":{by:?}"#),
        };
        let done = moving.does(&what).is_ok();
        assert!(done || what.starts_with("insert"), "{what}");
    }
    let end = moving.world.project.to_files();
    let steps = moving.world.steps().0;
    assert!(steps > 800, "{steps}");
    for (does, files) in [("history.undo", start), ("history.redo", end)] {
        for _ in 0..steps {
            moving.world.run(does, "{}").unwrap();
        }
        assert!(moving.world.project.to_files() == files);
    }
}

#[test]
fn the_whole_path_turns_to_the_side_however_it_leans() {
    let mut dice = Dice(8);
    for _ in 0..200 {
        let mut moving = Moving::new();
        moving.put(&some_path(&mut dice));
        let before = moving.frames(1);
        let leans = Quat([0; 4].map(|_| part(&mut dice) - 0.5)).unit().unwrap();
        moving.did(&format!(
            r#"placement.rotate "q":{:?},"alone":true"#,
            leans.0
        ));
        assert_eq!(moving.frames(1), before);
        let stands = &moving.world.project.placements[&moving.id].1.at.p;
        let from = *stands.fixed().unwrap();
        let to = way(&mut dice).map(|x| (x * 9e6).round() / 1e6);
        let turn = Quat::about([0.0, 1.0, 0.0], part(&mut dice) * TAU).unwrap();
        moving.did(&format!(r#"placement.move "p":{to:?}"#));
        moving.did(&format!(r#"placement.rotate "q":{:?}"#, (turn * leans).0));
        let moved = |p: &Three| add(to, turn.turn(subtract(*p, from)));
        let expected: Vec<_> = before.iter().map(moved).collect();
        let off = most(&expected, &moving.frames(1));
        assert!(off < 1e-4, "{off}");
    }
}

#[test]
fn a_turned_path_stays_as_it_was_made() {
    let mut moving = Moving::new();
    let (a, b) = ([-2.37, 0.5, -1.22], [2.37, 0.5, -1.22]);
    let mut points = every_second(&[[0.0, 0.5, 0.0], a, b, [2.37, 3.17, -1.22]]);
    for (point, t) in points.iter_mut().zip([0, 2, 4, 5]) {
        point.t = Some(Time::from_flicks(t * SECOND));
    }
    moving.put(&points);
    let stands = &moving.world.project.placements[&moving.id].1.at.p;
    let from = *stands.fixed().unwrap();
    for lean in [0.0, FRAC_PI_6] {
        let leans = Quat::about([1.0, 0.0, 0.0], lean).unwrap();
        moving.did(&format!(r#"placement.rotate "q":{:?}"#, leans.0));
        assert_eq!(moving.points(), points);
        let (start, before) = (moving.world.project.to_files(), moving.frames(1));
        let turn = Quat::about([0.0, 1.0, 0.0], FRAC_PI_6).unwrap();
        let to = [1.0, 2.0, 3.0];
        moving.did(&format!(r#"placement.move "p":{to:?}"#));
        moving.did(&format!(r#"placement.rotate "q":{:?}"#, (turn * leans).0));
        let now = moving.points();
        let as_made = |point: &Point| point.shape == "auto" && point.r#in.or(point.out).is_none();
        assert!(now.iter().all(as_made), "{now:?}");
        let moved = |p: &Three| add(to, turn.turn(subtract(*p, from)));
        let expected: Vec<_> = before.iter().map(moved).collect();
        let off = most(&expected, &moving.frames(1));
        assert!(off < 1e-4, "{off}");
        for _ in 0..2 {
            moving.world.run("history.undo", "{}").unwrap();
        }
        assert!(moving.world.project.to_files() == start);
    }
}
