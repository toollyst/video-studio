//! What a shot shows moves, or where it stands, or what is before or after a moment goes away.
//! Everything else shows the same moments as before.

use std::collections::BTreeMap;

use kino_document::{FilmId, Project, ShotId, Speed};
use kino_evaluate::{FilmFrames, scene_time, speed_of};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::tests::World;
use crate::tests::cut::any_film;
use crate::tests::random::Dice;
use crate::tests::shot::row;
use crate::tests::trim::all_moments;

const SECOND: i64 = FLICKS_PER_SECOND;
const FRAME: i64 = SECOND / 24;

type Moments = BTreeMap<ShotId, Vec<Time>>;

fn film(project: &Project) -> FilmId {
    *project.films.keys().next().unwrap()
}

/// The same without these.
fn others(all: &Moments, but: &[ShotId]) -> Moments {
    let mut all = all.clone();
    all.retain(|id, _| !but.contains(id));
    all
}

/// These end, or begin, with the same moments.
fn same(a: &[Time], b: &[Time], at_end: bool) -> bool {
    let kept = a.len().min(b.len());
    if at_end {
        a[a.len() - kept..] == b[b.len() - kept..]
    } else {
        a[..kept] == b[..kept]
    }
}

#[test]
fn nothing_else_changes_in_ten_thousand_changes() {
    let (like, mut dice) = (World::new().project, Dice(98));
    let (mut done, mut refused) = ([0; 4], 0);
    while done.iter().sum::<usize>() < 10_000 {
        let fps = [[24, 1], [30000, 1001], [60, 1]][dice.below(3)];
        let mut world = any_film(&mut dice, &like, fps, 5);
        let rate = FrameRate::new(fps[0], fps[1]).unwrap();
        let ids: Vec<_> = row(&world.project, film(&like));
        for _ in 0..40 {
            let (files, steps) = (world.project.to_files(), world.steps().0);
            let (all, before) = all_moments(&world.project);
            let n = dice.below(25) as i64 - 12;
            let by = rate.start_of(n.abs()).flicks() * n.signum();
            let at = dice.below(ids.len());
            let id = ids[at].0;
            let was = world.project.shots[&id].1.clone();
            let what = dice.below(4);
            let near = |at: usize| ids.get(at).map(|(id, _)| *id);
            let (front, back) = (at.checked_sub(1).and_then(near), near(at + 1));
            let frames = FilmFrames::of(&world.project, film(&like)).unwrap();
            let moment = rate.start_of(dice.below(all as usize) as i64).flicks();
            let film = film(&like);
            let side = ["start", "end", "near"][dice.below(3)];
            let (name, args) = match what {
                0 => ("shot.slip", format!(r#"{{"shot":"{id}","by":{by}}}"#)),
                1 => ("shot.slide", format!(r#"{{"shot":"{id}","by":{by}}}"#)),
                2 => {
                    let args = format!(r#"{{"film":"{film}","t":{moment},"side":"{side}"}}"#);
                    ("shot.trimTo", args)
                }
                _ => {
                    let Some(back) = back else { continue };
                    let args = format!(r#"{{"front":"{id}","back":"{back}","t":{moment}}}"#);
                    ("shot.rollTo", args)
                }
            };
            if let Err(why) = world.run(name, &args) {
                assert_eq!(why.code.as_str(), "outOfRange", "{name} {args}");
                assert!(what != 0 && world.project.to_files() == files);
                refused += 1;
                continue;
            }
            done[what] += 1;
            let (now, after) = all_moments(&world.project);
            match what {
                0 => {
                    assert_eq!(now, all);
                    assert!(others(&after, &[id]) == others(&before, &[id]));
                    assert_eq!(after[&id].len(), before[&id].len());
                    if let Some(Speed(above, below)) = speed_of(&was) {
                        let far = if above == 0 {
                            i128::from(by)
                        } else {
                            i128::from(by) * i128::from(above) / i128::from(below)
                        };
                        for (a, b) in after[&id].iter().zip(&before[&id]) {
                            let is = i128::from(a.flicks() - b.flicks());
                            assert!((is - far).abs() <= 1, "{is} {far}");
                        }
                    }
                }
                1 => {
                    let (front, back) = (front.unwrap(), back.unwrap());
                    assert_eq!(now, all);
                    let two = [front, back];
                    assert!(others(&after, &two) == others(&before, &two));
                    let grown = |id| after[&id].len() as i64 - before[&id].len() as i64;
                    assert_eq!([grown(front), grown(back)], [n, -n]);
                    assert!(same(&after[&front], &before[&front], false));
                    assert!(same(&after[&back], &before[&back], true));
                }
                2 => {
                    let (shot, k) = frames
                        .at(rate.frame_at(Time::from_flicks(moment)))
                        .map(|(is, k)| (is.shot, k))
                        .unwrap();
                    assert!(others(&after, &[shot]) == others(&before, &[shot]));
                    let (is, was) = (&after[&shot], &before[&shot]);
                    let half = k <= was.len() as i64 - k;
                    let kept = if side == "start" || side == "near" && half {
                        &was[k as usize..]
                    } else {
                        &was[..k as usize]
                    };
                    assert_eq!(is, kept);
                    assert_eq!(now - all, is.len() as i64 - was.len() as i64);
                }
                _ => {
                    let back = back.unwrap();
                    assert_eq!(now, all);
                    let is = FilmFrames::of(&world.project, film).unwrap();
                    let first = is.shots.iter().find(|one| one.shot == back).unwrap().first;
                    assert_eq!(first, rate.frame_at(Time::from_flicks(moment)));
                    assert!(others(&after, &[id, back]) == others(&before, &[id, back]));
                    assert!(same(&after[&id], &before[&id], false));
                    assert!(same(&after[&back], &before[&back], true));
                }
            }
            if dice.below(2) == 0 && world.steps().0 > steps {
                world.run("history.undo", "{}").unwrap();
                assert!(world.project.to_files() == files, "{name}");
            }
        }
    }
    assert!(
        done.iter().all(|n| *n > 1000) && refused > 100,
        "{done:?} {refused}"
    );
}

#[test]
fn what_stands_still_shows_another_moment() {
    let mut world = World::new();
    let all = row(&world.project, film(&world.project));
    let id = all[0].0;
    let at = |world: &World| scene_time(&world.project.shots[&id].1, Time::default()).flicks();
    let args = format!(r#"{{"shot":"{id}","rate":[0,1]}}"#);
    world.run("shot.setTimeMap", &args).unwrap();
    let was = at(&world);
    let args = format!(r#"{{"shot":"{id}","by":{}}}"#, 5 * FRAME);
    world.run("shot.slip", &args).unwrap();
    assert_eq!(at(&world) - was, 5 * FRAME);
}

#[test]
fn the_last_shot_that_gets_longer_by_itself_keeps_its_length() {
    let mut world = World::new();
    let film = film(&world.project);
    let (id, _) = *row(&world.project, film).last().unwrap();
    let args = format!(r#"{{"film":"{film}","on":true}}"#);
    world.run("film.setLastShotAuto", &args).unwrap();
    let length = world.project.shots[&id].1.length;
    let args = format!(r#"{{"shot":"{id}","by":{}}}"#, -SECOND);
    world.run("shot.slip", &args).unwrap();
    assert_eq!(world.project.shots[&id].1.length, length);
    assert!(!world.project.films[&film].last_shot_auto);
}

#[test]
fn the_first_and_the_last_shot_do_not_slide() {
    let mut world = World::new();
    for (id, _) in row(&world.project, film(&world.project)) {
        let args = format!(r#"{{"shot":"{id}","by":{FRAME}}}"#);
        let why = world.run("shot.slide", &args).unwrap_err();
        assert_eq!(why.code.as_str(), "outOfRange");
    }
}
