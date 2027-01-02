//! What is put into a film shows the part that was meant, and everything else shows what it did.

use kino_document::{FilmId, Project, ShotId, Speed};
use kino_evaluate::{FilmFrames, scene_time, speed_of, time_in_shot};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::tests::World;
use crate::tests::audio::{heard, with_sounds};
use crate::tests::cut::any_film;
use crate::tests::random::Dice;
use crate::tests::shot::row;

const FRAME: i64 = FLICKS_PER_SECOND / 24;

fn film(project: &Project) -> FilmId {
    *project.films.keys().next().unwrap()
}

/// The moment of the scene in every frame of the film.
fn moments(project: &Project) -> Vec<Time> {
    let frames = FilmFrames::of(project, film(project)).unwrap();
    let at = |n| {
        let (shot, k) = frames.at(n).unwrap();
        let shot = &project.shots[&shot.shot].1;
        scene_time(shot, time_in_shot(frames.rate, k, 0.0))
    };
    (0..frames.frames).map(at).collect()
}

/// The same where somebody rounded once more.
fn close(a: &[Time], b: &[Time]) -> bool {
    let near = |(a, b): (&Time, &Time)| (a.flicks() - b.flicks()).abs() <= 2;
    a.len() == b.len() && a.iter().zip(b).all(near)
}

/// The moments of a part that runs on or back from there.
fn part(rate: FrameRate, from: i64, n: i64, way: i64) -> Vec<Time> {
    let at = |k| Time::from_flicks(from + way * rate.start_of(k).flicks());
    (0..n).map(at).collect()
}

/// The names and values of those that are given.
fn given(all: &[(&str, Option<i64>)]) -> String {
    let all = all.iter().filter_map(|(name, is)| Some((name, (*is)?)));
    all.map(|(name, is)| format!(r#","{name}":{is}"#)).collect()
}

#[test]
fn the_rest_stays_in_ten_thousand_parts() {
    let (like, mut dice) = (World::new().project, Dice(101));
    let mut done = [0; 4];
    while done.iter().sum::<usize>() < 10_000 {
        let fps = [[24, 1], [30000, 1001], [60, 1]][dice.below(3)];
        let rate = FrameRate::new(fps[0], fps[1]).unwrap();
        let mut world = any_film(&mut dice, &like, fps, 5);
        let (film, scene) = (film(&like), world.scene());
        // Now and then one is off, and nothing may happen to it.
        let some = row(&world.project, film)[dice.below(5)].0;
        if dice.below(2) == 0 {
            let args = format!(r#"{{"shot":"{some}","enabled":false}}"#);
            world.go("shot.setEnabled", &args);
        }
        for _ in 0..20 {
            let (files, was) = (world.project.to_files(), moments(&world.project));
            let (all, n) = (was.len() as i64, 1 + dice.below(25) as i64);
            let first = dice.below(was.len() + 1) as i64;
            let flicks = |n| rate.start_of(n).flicks();
            let way = [1, 1, -1][dice.below(3)];
            let from = dice.below(1000) as i64 * 7_001;
            let to = from + way * flicks(n);
            let is = part(rate, from, n, way);
            let new: ShotId = ShotId::new(dice.next(), [3; 10]);
            let rest = ShotId::new(dice.next(), [4; 10]);
            let what = dice.below(4);
            if what == 3 {
                let ids = row(&world.project, film);
                let id = ids[dice.below(ids.len())].0;
                let args = format!(r#"{{"shot":"{id}","note":"Mine"}}"#);
                world.go("shot.setNote", &args);
                let before = world.project.shots[&id].1.clone();
                let frames = FilmFrames::of(&world.project, film).unwrap();
                let its = frames.shots.iter().find(|one| one.shot == id);
                let files = world.project.to_files();
                let args = format!(
                    r#"{{"shot":"{id}","scene":"{scene}","from":{from},"to":{to},"fit":"film"}}"#
                );
                let steps = world.steps();
                world.go("shot.replace", &args);
                let after = &world.project.shots[&id].1;
                assert_eq!(
                    (
                        after.length,
                        &after.number,
                        &after.note,
                        after.off,
                        after.skip
                    ),
                    (
                        before.length,
                        &before.number,
                        &before.note,
                        before.off,
                        before.skip
                    )
                );
                if let Some(its) = its {
                    let mut wanted = was.clone();
                    let here = its.first as usize..(its.first + its.frames) as usize;
                    wanted.splice(here, part(rate, from, its.frames, way));
                    assert!(close(&moments(&world.project), &wanted), "{args}");
                }
                if world.steps() != steps {
                    world.go("history.undo", "{}");
                }
                assert!(world.project.to_files() == files);
                done[what] += 1;
                continue;
            }
            let name = ["shot.insert", "shot.overwrite", "shot.insert"][what];
            let at = (what != 2).then(|| flicks(first));
            let args = format!(
                r#"{{"id":"{new}","rest":"{rest}","film":"{film}","scene":"{scene}"{}}}"#,
                given(&[("from", Some(from)), ("to", Some(to)), ("t", at)])
            );
            world.go(name, &args);
            let first = if what == 2 { all } else { first } as usize;
            let under = if what == 1 { n as usize } else { 0 };
            let mut wanted = was.clone();
            wanted.splice(first..(first + under).min(was.len()), is);
            assert!(close(&moments(&world.project), &wanted), "{name} {args}");
            if what == 1 {
                assert_eq!(wanted.len() as i64, all.max(first as i64 + n));
            }
            done[what] += 1;
            // No number is there twice.
            let mut numbers: Vec<_> = world.project.shots.values().collect();
            numbers.sort_by(|a, b| a.1.number.cmp(&b.1.number));
            assert!(
                numbers
                    .windows(2)
                    .all(|two| two[0].1.number != two[1].1.number)
            );
            if dice.below(3) > 0 {
                world.go("history.undo", "{}");
                assert!(world.project.to_files() == files, "{name}");
            }
        }
    }
    assert!(done.iter().all(|n| *n > 1000), "{done:?}");
}

/// Twelve frames of the scene from 2 s on, and the film from its frame 20 on. What of that is
/// given decides what comes out.
#[test]
fn three_moments_say_the_fourth() {
    const FROM: i64 = 2 * FLICKS_PER_SECOND;
    for fps in [[24, 1], [30000, 1001], [60, 1]] {
        let rate = FrameRate::new(fps[0], fps[1]).unwrap();
        let at = |n| rate.start_of(n).flicks();
        let (from, to) = (Some(FROM), Some(FROM + at(12)));
        let (t, until) = (Some(at(20)), Some(at(32)));
        let (slow, early) = (Some(at(44)), Some(at(26)));
        // What is given, and then the first frame in the film, how many, where the scene begins
        // and how fast it runs.
        let table = [
            ([from, to, t, None], None, (20, 12, FROM, (1, 1))),
            ([from, to, None, until], None, (20, 12, FROM, (1, 1))),
            ([from, None, t, until], None, (20, 12, FROM, (1, 1))),
            ([None, to, t, until], None, (20, 12, FROM, (1, 1))),
            ([from, to, t, until], None, (20, 12, FROM, (1, 1))),
            ([from, to, t, slow], Some("speed"), (20, 24, FROM, (1, 2))),
            ([from, to, t, slow], Some("scene"), (20, 12, FROM, (1, 1))),
            ([from, to, t, early], Some("film"), (20, 6, FROM, (1, 1))),
        ];
        for (is, fit, (first, n, begins, (above, below))) in table {
            let mut dice = Dice(5);
            let mut world = any_film(&mut dice, &World::new().project, fps, 5);
            let (film, scene) = (film(&world.project), world.scene());
            let names = ["from", "to", "t", "until"];
            let all: Vec<_> = names.into_iter().zip(is).collect();
            let fit = fit.map_or(String::new(), |fit| format!(r#","fit":"{fit}""#));
            let new = ShotId::new(77, [3; 10]);
            let rest = ShotId::new(78, [3; 10]);
            let args = format!(
                r#"{{"id":"{new}","rest":"{rest}","film":"{film}","scene":"{scene}"{}{fit}}}"#,
                given(&all)
            );
            world.go("shot.insert", &args);
            let frames = FilmFrames::of(&world.project, film).unwrap();
            let its = frames.shots.iter().find(|one| one.shot == new).unwrap();
            let shot = &world.project.shots[&new].1;
            assert_eq!(
                (its.first, its.frames, scene_time(shot, Time::default())),
                (first, n, Time::from_flicks(begins)),
                "{args}"
            );
            assert_eq!(speed_of(shot), Some(Speed(above, below)), "{args}");
        }
    }
}

#[test]
fn what_cannot_be_says_what_is_missing() {
    let mut world = World::new();
    let (film, scene) = (film(&world.project), world.scene());
    let all = FilmFrames::of(&world.project, film).unwrap().frames;
    let at = |n: i64| Some(n * FRAME);
    let files = world.project.to_files();
    for ([from, to, t, until], code, says) in [
        ([None, None, at(1), at(2)], "badValue", "three are needed"),
        ([at(1), None, at(1), None], "badValue", "three are needed"),
        (
            [at(1), at(4), at(1), at(9)],
            "badValue",
            "3 frames and that of the film 8",
        ),
        ([at(1), at(1), at(1), None], "outOfRange", "nothing between"),
        ([at(1), None, at(3), at(3)], "outOfRange", "has to be after"),
        (
            [at(1), at(9), None, at(3)],
            "outOfRange",
            "before the film does",
        ),
        (
            [at(1), at(9), at(all + 1), None],
            "outOfRange",
            "does not go that far",
        ),
        (
            [at(1), at(9), at(-1), None],
            "outOfRange",
            "does not go that far",
        ),
    ] {
        for name in ["shot.insert", "shot.overwrite"] {
            let args = format!(
                r#"{{"id":"{}","rest":"{}","film":"{film}","scene":"{scene}"{}}}"#,
                ShotId::new(1, [9; 10]),
                ShotId::new(2, [9; 10]),
                given(&[("from", from), ("to", to), ("t", t), ("until", until)])
            );
            let why = world.run(name, &args).unwrap_err();
            assert_eq!(why.code.as_str(), code, "{args} {why:?}");
            assert!(why.say.contains(says), "{args} {why:?}");
            assert!(world.project.to_files() == files);
        }
    }
}

/// The part stands still when it is no more than a moment.
#[test]
fn a_moment_fills_a_part_of_the_film() {
    let mut world = World::new();
    let (film, scene) = (film(&world.project), world.scene());
    let (new, rest) = (ShotId::new(1, [9; 10]), ShotId::new(2, [9; 10]));
    let args = format!(
        r#"{{"id":"{new}","rest":"{rest}","film":"{film}","scene":"{scene}","from":{FRAME},"to":{FRAME},"t":{},"until":{},"fit":"speed"}}"#,
        5 * FRAME,
        9 * FRAME
    );
    let was = moments(&world.project);
    world.go("shot.overwrite", &args);
    let now = moments(&world.project);
    assert_eq!(now[5..9], [Time::from_flicks(FRAME); 4]);
    assert!(now[..5] == was[..5] && now[9..] == was[9..]);
}

/// All of it: what goes along with a shot that stays, and with one that is gone.
#[test]
fn what_is_heard_stays_under_a_part_that_lies_over_it() {
    let mut dice = Dice(1010);
    let mut gone = 0;
    for number in 0..300 {
        let fps = [[24, 1], [30000, 1001], [60, 1]][number % 3];
        let mut world = with_sounds(&mut dice, fps, 5, 12);
        for (_, row) in world.project.rows.values_mut().step_by(3) {
            if let kino_document::Row::Sound(sound) = row
                && sound.anchor.of.is_some()
            {
                sound.anchor.to = "map".into();
            }
        }
        let (film, scene) = (film(&world.project), world.scene());
        let frames = FilmFrames::of(&world.project, film).unwrap();
        let first = dice.below(frames.frames as usize) as i64;
        let n = 1 + dice.below((frames.frames - first) as usize) as i64;
        let [t, until] = [first, first + n].map(|n| frames.rate.start_of(n).flicks());
        let (was, shots) = (heard(&world.project), world.project.shots.len());
        let args = format!(
            r#"{{"id":"{}","rest":"{}","film":"{film}","scene":"{scene}","from":0,"t":{t},"until":{until}}}"#,
            ShotId::new(dice.next(), [3; 10]),
            ShotId::new(dice.next(), [4; 10]),
        );
        world.go("shot.overwrite", &args);
        let now = heard(&world.project);
        let sorted = |mut all: Vec<_>| {
            all.sort_unstable();
            all
        };
        assert_eq!(sorted(now), sorted(was), "{number} {args}");
        gone += usize::from(world.project.shots.len() <= shots);
        // What goes along with the picture stays at its moment too.
        let after = FilmFrames::of(&world.project, film).unwrap();
        assert_eq!(after.frames, frames.frames);
    }
    assert!(gone > 100, "{gone}");
}
