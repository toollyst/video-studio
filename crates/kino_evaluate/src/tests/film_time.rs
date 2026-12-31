//! From a film to its scenes and back again.

use kino_document::{Film, FilmId, Order, Project, Scene, SceneId, Shot, ShotId};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::film::time_map::tests::any_shot;
use crate::tests::Dice;
use crate::{FilmFrames, Shows, scene_time, seen_at, seen_by};

fn time(flicks: i64) -> Time {
    Time::from_flicks(flicks)
}

fn scene(number: u64) -> SceneId {
    SceneId::new(number, [0; 10])
}

/// A film with these shots, each of one of the scenes.
fn film(rate: [u32; 2], shots: Vec<(Shot, u64)>) -> (Project, FilmFrames) {
    let mut project = Project::default();
    let film = FilmId::new(0, [0; 10]);
    let is = Film {
        id: film,
        fps: rate,
        ..Film::default()
    };
    project.films.insert(film, is);
    let mut order = None;
    for (at, (shot, of)) in shots.into_iter().enumerate() {
        project.scenes.entry(scene(of)).or_insert_with(|| Scene {
            id: scene(of),
            ..Scene::default()
        });
        order = Order::between(order.as_ref(), None);
        let id = ShotId::new(at as u64, [0; 10]);
        let shot = Shot {
            id,
            order: order.clone().unwrap(),
            kind: "live".into(),
            scene: Some(scene(of)),
            ..shot
        };
        project.shots.insert(id, (film, shot));
    }
    let frames = FilmFrames::of(&project, film).unwrap();
    (project, frames)
}

/// Every flick is a frame, so that all of them can be looked at.
#[test]
fn every_moment_is_found_and_no_other() {
    let mut dice = Dice(67);
    let [mut never, mut once, mut often, mut long] = [0; 4];
    for _ in 0..1000 {
        let shots = 1 + dice.below(4);
        let shots = (0..shots).map(|_| {
            let length = 1 + dice.below(60) as i64;
            let mut shot = any_shot(&mut dice, length);
            shot.skip = time(dice.below(40) as i64 - 20);
            for span in &mut shot.time {
                span.t = span.t.map(|t| time(t.flicks() % 100));
            }
            (shot, dice.below(2))
        });
        let shots = shots.collect();
        let (project, frames) = film([FLICKS_PER_SECOND as u32, 1], shots);
        for of in 0..2 {
            let shows = Shows::of(&project, &frames, scene(of));
            let from = dice.below(200) as i64 - 100;
            let until = from + dice.below(60) as i64;
            let there = frames.each().filter(|(_, shot, k)| {
                let (_, is) = &project.shots[shot];
                let t = scene_time(is, time(*k)).flicks();
                is.scene == Some(scene(of)) && (from..=until).contains(&t)
            });
            let there: Vec<_> = there.map(|(n, shot, _)| (n, shot)).collect();
            let said = shows.during([from, until].map(time)).into_iter();
            let said = said.flat_map(|one| {
                let all = one.from.flicks()..=one.to.flicks();
                all.map(move |n| (n, one.shot))
            });
            // Of what goes by between two flicks one of them is there.
            let near = |n: &(i64, ShotId)| {
                let (_, _, t) = seen_at(&project, &frames, time(n.0)).unwrap();
                t.flicks() < from || t.flicks() > until
            };
            let said: Vec<_> = said.filter(|n| !near(n)).collect();
            assert_eq!(said, there, "{from} to {until} in {:?}", project.shots);
            for t in -120..120 {
                let found = shows.at(time(t));
                let mut there = Vec::new();
                for (n, shot, k) in frames.each() {
                    let (_, is) = &project.shots[&shot];
                    if is.scene == Some(scene(of)) && scene_time(is, time(k)) == time(t) {
                        there.push((n, shot));
                    }
                }
                let mut said = Vec::new();
                for one in &found {
                    let all = one.from.flicks()..=one.to.flicks();
                    // One that is only near is between two flicks.
                    let is_near = {
                        let (_, _, at) = seen_at(&project, &frames, one.from).unwrap();
                        assert!((at.flicks() - t).abs() <= 4);
                        at != time(t)
                    };
                    if !is_near {
                        said.extend(all.map(|n| (n, one.shot)));
                    }
                }
                assert_eq!(said, there, "{t} in {:?}", project.shots);
                match found[..] {
                    [] => never += 1,
                    [_] => once += 1,
                    _ => often += 1,
                }
                long += usize::from(found.iter().any(|one| one.to > one.from));
                if found.is_empty()
                    && let Some(beside) = shows.beside(time(t))
                {
                    let (_, is) = &project.shots[&beside.shot];
                    let near = frames.each().filter(|(_, shot, _)| *shot == beside.shot);
                    let near = near.map(|(_, _, k)| t - scene_time(is, time(k)).flicks());
                    let near = near.min_by_key(|by| by.abs());
                    // Within what it jumps over, it is beside nothing.
                    assert!(near.unwrap().abs() >= beside.by.flicks().abs());
                    if beside.by != Time::default() {
                        assert_eq!(near, Some(beside.by.flicks()));
                    }
                }
            }
        }
    }
    println!("never {never}, once {once}, often {often}, long {long}");
    assert!(never > 1000 && once > 1000 && often > 1000 && long > 1000);
}

#[test]
fn from_the_film_to_the_scene_and_back_is_the_same_moment() {
    let mut dice = Dice(68);
    let rates = [[24, 1], [30_000, 1001], [60, 1]];
    let mut most = 0;
    for number in 0..10_000 {
        let rate = rates[number % 3];
        let frame = FrameRate::new(rate[0], rate[1]).unwrap().start_of(1);
        let shots = (0..1 + dice.below(5)).map(|_| {
            let length = frame.flicks() * (1 + dice.below(80) as i64);
            (any_shot(&mut dice, length), dice.below(2))
        });
        let shots = shots.collect();
        let (project, frames) = film(rate, shots);
        let end = frames.rate.start_of(frames.frames).flicks();
        for _ in 0..3 {
            let at = dice.below(end as u64) as i64;
            let (shot, _, t) = seen_at(&project, &frames, time(at)).unwrap();
            let of = project.shots[&shot].1.scene.unwrap();
            let all = Shows::of(&project, &frames, of).at(t);
            let away = |from: Time, to: Time| (from.flicks() - at).max(at - to.flicks()).max(0);
            let here = all.iter().filter(|one| one.shot == shot);
            let away = here.map(|one| away(one.from, one.to)).min();
            most = most.max(away.unwrap());
            assert!(away.unwrap() <= 1, "{at}: {all:?} in {:?}", project.shots);
        }
    }
    println!("at most {most} away");
}

#[test]
fn a_moment_that_three_shots_show_is_seen_three_times() {
    let mut dice = Dice(69);
    let second = FLICKS_PER_SECOND;
    let shot = any_shot(&mut dice, second);
    let usual = |skip: i64| Shot {
        time: Vec::new(),
        skip: time(skip * second),
        length: time(2 * second),
        ..shot.clone()
    };
    let shots = [(0, 0), (1, 0), (0, 1), (1, 0), (9, 0)];
    let shots = shots.map(|(skip, of)| (usual(skip), of)).to_vec();
    let (project, frames) = film([24, 1], shots);
    let shows = Shows::of(&project, &frames, scene(0));
    let all = shows.at(time(second * 3 / 2));
    let said: Vec<_> = all
        .iter()
        .map(|one| (one.frame, one.from.flicks()))
        .collect();
    // The second shot begins with the last flick of the third one, and a flick after that.
    let cut = shows.at(time(2 * second));
    assert_eq!(
        cut.iter().map(|one| one.frame).collect::<Vec<_>>(),
        [72, 168]
    );
    let half = second / 2;
    assert_eq!(said, [(36, half * 3), (60, half * 5), (156, half * 13)]);
    // Two seconds after the second shot, which ends with the last flick before three seconds.
    let beside = shows.beside(time(5 * second)).unwrap();
    assert_eq!(beside.shot, ShotId::new(1, [0; 10]));
    assert_eq!(beside.by.flicks(), 2 * second + 1);
    let used: Vec<_> = shows
        .used()
        .map(|(_, [from, _])| from.flicks() / second)
        .collect();
    assert_eq!(used, [0, 1, 1, 9]);
}

#[test]
fn what_is_beside_a_shot_has_the_moment_at_which_the_shot_would_come_there() {
    let mut dice = Dice(70);
    let (mut some, mut none) = (0, 0);
    for _ in 0..2000 {
        let shot = any_shot(&mut dice, FLICKS_PER_SECOND * 2);
        let of = [(shot, 0)];
        let (project, frames) = film([24, 1], of.to_vec());
        let shows = Shows::of(&project, &frames, scene(0));
        let id = frames.shots[0].shot;
        // Some moments that it comes to outside, and some that it may never come to.
        let film = time(dice.below(1 << 36) as i64 - (1 << 35));
        let there = seen_by(&project, &frames, id, film).unwrap();
        for t in [there, time(dice.below(1 << 40) as i64 - (1 << 39))] {
            let Some(beside) = shows.at(t).is_empty().then(|| shows.beside(t)).flatten() else {
                continue;
            };
            let Some(film) = beside.film else {
                assert!(t != there, "{t:?} in {:?}", project.shots);
                none += 1;
                continue;
            };
            let is = seen_by(&project, &frames, id, film).unwrap();
            assert!((is.flicks() - t.flicks()).abs() <= 4, "{is:?} for {t:?}");
            some += 1;
        }
    }
    println!("{some} would be seen, {none} never");
    assert!(some > 500 && none > 100);
}
