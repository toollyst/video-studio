use std::collections::BTreeMap;
use std::rc::Rc;

use kino_evaluate::Kept;
use kino_frame::{Flat, Place};
use kino_math::FrameRate;

use super::*;
use crate::engine::choose_tests::{Dice, drop, engine, open};

const SIZE: [u32; 2] = [1280, 720];

/// One that looks along the axis z from `far` metres before the middle.
fn camera(far: f64, across: Option<f64>) -> Camera {
    Camera {
        place: Place {
            at: [0.0, 1.0, far],
            ..Place::default()
        },
        flat: across.map(|across| Flat {
            across,
            toward: [0.0, 0.0, 1.0],
            first: 100.0,
            last: -100.0,
        }),
        ..Camera::default()
    }
}

/// So many things that go around, at the frames of ten seconds. The shot has the third to the
/// sixth of them.
fn paths(count: u64, dice: &mut Dice) -> Paths {
    let mut engine = engine();
    let engine = engine.as_mut().unwrap();
    let scene = open(engine, &drop("box", [0.0; 3], ""));
    let second = |seconds: i64| Time::from_flicks(seconds * 705_600_000);
    let mut trails = Kept::default()
        .trails(
            &engine.project,
            (scene, FrameRate::new(24, 1).unwrap(), Time::default()),
            &|_| true,
            usize::MAX,
        )
        .clone();
    let frames = trails.frames.as_mut().unwrap();
    frames.count = 1000;
    let all = (0..count).map(|n| {
        let [a, b, c] = [(); 3].map(|()| dice.roll(-3.0, 3.0));
        let place = |n: i64| {
            let t = n as f64 / 100.0;
            [
                a + kino_math::sin(t + b) * 4.0,
                1.0 + kino_math::sin(t * c),
                kino_math::cos(t) * 4.0,
            ]
        };
        (
            PlacementId::new(n, [1; 10]),
            Some(Rc::new((0..1000).map(place).collect())),
        )
    });
    trails.all = all.collect();
    Paths {
        trails,
        shot: Some([second(3), second(6)]),
        ..Paths::default()
    }
}

/// Every frame is on the line or nearly, as far as it is in the picture. The part of the shot is
/// stronger, and the marks of the frames do not touch each other.
#[test]
fn a_way_is_seen_as_it_is() {
    if engine().is_none() {
        return;
    }
    let mut dice = Dice(56);
    for round in 0..12 {
        let mut paths = paths(1, &mut dice);
        let is_chosen = round % 3 == 0;
        paths
            .marks
            .extend(is_chosen.then_some(paths.trails.all[0].0));
        let flat = (round % 2 == 1).then_some(8.0);
        let camera = camera(dice.roll(3.0, 40.0), flat);
        let strokes = paths.over(&camera, SIZE, true);
        let look = Look::new(&camera, SIZE).unwrap();
        let frames = paths.trails.frames.unwrap();
        let [from, to] = paths.shot.unwrap();
        let trail = paths.trails.all[0].1.clone().unwrap();
        let paint = &paths.usual.marks().paths;
        // This is where the renderer draws it.
        for place in trail.iter().step_by(37) {
            let at = look.at(*place);
            let is = camera.point(*place, 1280.0 / 720.0);
            let is = is.map(|[x, y]| [(x - 0.5) * 1280.0, (0.5 - y) * 720.0]);
            assert_eq!(at.is_some(), is.is_some());
            assert!(
                at.zip(is).is_none_or(|(a, b)| far(a, b) < 1e-6),
                "{at:?} {is:?}"
            );
        }
        let color = if is_chosen {
            paint.chosen
        } else {
            paint.others
        };
        let color = &colored(color, 1.0)[..3];
        let own = strokes.iter().filter(|one| one.color[..3] == *color);
        let (dots, lines): (Vec<&Stroke>, Vec<&Stroke>) =
            own.partition(|one| one.ends[0] == one.ends[1]);
        let mut spots = BTreeMap::new();
        for (number, place) in trail.iter().enumerate() {
            let is_now = from <= frames.time(number) && frames.time(number) < to;
            let covers = if is_now { paint.now } else { paint.elsewhere };
            let covers = colored(paint.chosen, covers)[3];
            for one in dots.iter().filter(|one| one.ends[0] == *place) {
                assert_eq!(one.color[3], covers, "{number}");
                spots.insert(number, look.at(*place).unwrap());
            }
            let Some(at) = look.at(*place).filter(|at| !look.is_beside(*at, *at)) else {
                continue;
            };
            let off = lines.iter().filter_map(|one| {
                let [a, b] = [look.at(one.ends[0])?, look.at(one.ends[1])?];
                let way = [b[0] - a[0], b[1] - a[1]];
                let along = (at[0] - a[0]) * way[0] + (at[1] - a[1]) * way[1];
                let part = along / (way[0] * way[0] + way[1] * way[1]).max(1e-9);
                let part = part.clamp(0.0, 1.0);
                Some(far(at, [a[0] + way[0] * part, a[1] + way[1] * part]))
            });
            let off = off.fold(f64::MAX, f64::min);
            assert!(off < NEAR + 0.1, "{round} {number}: {off}");
        }
        assert!(spots.len() > 8, "{round}: {}", spots.len());
        let numbers: Vec<_> = spots.keys().copied().collect();
        let every = numbers.windows(2).map(|two| two[1] - two[0]).min().unwrap();
        assert!(paint.every.contains(&(every as i64)), "{every}");
        assert!(numbers.iter().all(|number| number % every == 0));
        let all: Vec<_> = spots.values().collect();
        let long: f64 = all.windows(2).map(|two| far(*two[0], *two[1])).sum();
        assert!(
            long / all.len() as f64 > paint.apart * 0.6,
            "{long} {}",
            all.len()
        );
        // In a picture where only what is chosen is seen, nothing else is.
        assert_eq!(paths.over(&camera, SIZE, false).is_empty(), !is_chosen);
    }
}

/// `cargo test --release -p kino_engine a_hundred_ways -- --ignored --nocapture`
#[test]
#[ignore = "only says something without debug checks"]
#[allow(clippy::disallowed_methods)]
fn a_hundred_ways() {
    let (paths, camera) = (paths(100, &mut Dice(57)), camera(12.0, None));
    for _ in 0..3 {
        let start = std::time::Instant::now();
        let strokes = paths.over(&camera, SIZE, true).len();
        println!("{strokes} strokes: {:?}", start.elapsed());
    }
}
