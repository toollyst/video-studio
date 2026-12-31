//! A shot can show its scene slower, faster and back, and nothing else changes with that.

use std::collections::BTreeMap;

use kino_document::{FilmId, Project, Row, ShotId, Speed};
use kino_evaluate::{FilmFrames, FilmMoment, begins, evaluate_shot, scene_time, time_in_shot};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::tests::World;
use crate::tests::audio::with_sounds;
use crate::tests::cut::any_film;
use crate::tests::random::Dice;
use crate::tests::shot::row;

const SECOND: i64 = FLICKS_PER_SECOND;
const FRAME: i64 = SECOND / 24;

fn film(project: &Project) -> FilmId {
    *project.films.keys().next().unwrap()
}

fn run(world: &mut World, name: &str, args: &str) {
    let done = world.run(name, args);
    done.unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
}

fn runs(world: &mut World, shot: ShotId, (above, below): (i32, u32), keep: &str) {
    let args = format!(r#"{{"shot":"{shot}","rate":[{above},{below}],"keep":"{keep}"}}"#);
    run(world, "shot.setTimeMap", &args);
}

fn count(world: &World, shot: ShotId) -> i64 {
    let frames = FilmFrames::of(&world.project, film(&world.project)).unwrap();
    let is = frames.shots.iter().find(|is| is.shot == shot);
    is.unwrap().frames
}

/// Everything that is seen in the shot, without which picture of it that is.
fn pictures(world: &World, shot: ShotId) -> Vec<FilmMoment> {
    let [frames, seconds] = world.project.films[&film(&world.project)].fps;
    let rate = FrameRate::new(frames, seconds).unwrap();
    let all = 0..count(world, shot);
    let all = all.map(|k| FilmMoment {
        k: 0,
        still: false,
        ..evaluate_shot(&world.project, shot, rate, k, 0.0).unwrap()
    });
    all.collect()
}

fn first(world: &World) -> ShotId {
    row(&world.project, film(&world.project))[0].0
}

#[test]
fn slower_and_back_again_leaves_no_trace() {
    let mut world = World::new();
    let shot = first(&world);
    let before = world.project.to_files();
    for rate in [(3, 10), (1, 2), (1, 7), (99, 100), (1, 1000)] {
        let was = pictures(&world, shot);
        runs(&mut world, shot, rate, "action");
        let wanted = 60.0 * f64::from(rate.1) / f64::from(rate.0);
        assert_eq!(count(&world, shot), wanted.round() as i64, "{rate:?}");
        assert!(pictures(&world, shot)[0] == was[0]);
        runs(&mut world, shot, (1, 1), "action");
        assert!(world.project.to_files() == before, "{rate:?}");
        runs(&mut world, shot, rate, "length");
        assert_eq!(count(&world, shot), 60);
        // Written otherwise it is still the same.
        let is = world.steps().0;
        runs(&mut world, shot, (rate.0 * 3, rate.1 * 3), "length");
        assert_eq!(world.steps().0, is);
        runs(&mut world, shot, (1, 1), "length");
        assert!(world.project.to_files() == before, "{rate:?}");
    }
}

#[test]
fn backwards_is_the_same_pictures_the_other_way_around() {
    for split in [false, true] {
        let mut world = World::new();
        let mut shot = first(&world);
        if split {
            // The second part of a shot has a time that goes on from the first.
            let id = ShotId::new(3, [3; 10]);
            let film = film(&world.project);
            let args = format!(r#"{{"id":"{id}","film":"{film}","t":{}}}"#, 13 * FRAME);
            run(&mut world, "shot.split", &args);
            shot = id;
        }
        let before = world.project.to_files();
        for rate in [(1, 1), (1, 2)] {
            runs(&mut world, shot, rate, "action");
            let there = pictures(&world, shot);
            runs(&mut world, shot, (-rate.0, rate.1), "action");
            let mut back = pictures(&world, shot);
            back.reverse();
            assert!(there == back, "{rate:?} {split}");
            // From backwards on it is as from there on.
            runs(&mut world, shot, (-1, 3), "action");
            let mut slow = pictures(&world, shot);
            runs(&mut world, shot, (1, 3), "action");
            slow.reverse();
            assert!(slow == pictures(&world, shot));
        }
        runs(&mut world, shot, (1, 1), "action");
        assert!(world.project.to_files() == before);

        runs(&mut world, shot, (0, 1), "action");
        let still = pictures(&world, shot);
        assert_eq!(still.len(), if split { 47 } else { 60 });
        assert!(still.iter().all(|is| *is == still[0]));
        runs(&mut world, shot, (1, 1), "action");
        assert!(world.project.to_files() == before);
    }
}

#[test]
fn the_other_shots_of_a_long_film_stay_as_they_are() {
    let mut dice = Dice(1842);
    let mut world = any_film(&mut dice, &World::new().project, [24, 1], 1842);
    let id = film(&world.project);
    let moments = |project: &Project| -> BTreeMap<ShotId, Vec<Time>> {
        let frames = FilmFrames::of(project, id).unwrap();
        let all = frames.shots.iter().map(|is| {
            let shot = &project.shots[&is.shot].1;
            let at = |k| scene_time(shot, time_in_shot(frames.rate, k, 0.0));
            (is.shot, (0..is.frames).map(at).collect())
        });
        all.collect()
    };
    for _ in 0..12 {
        let shot = row(&world.project, id)[dice.below(1842)].0;
        let mut before = moments(&world.project);
        let rate = (dice.below(400) as i32 - 200, 100);
        runs(&mut world, shot, rate, ["action", "length"][dice.below(2)]);
        let mut after = moments(&world.project);
        (before.remove(&shot).unwrap(), after.remove(&shot).unwrap())
            .0
            .clear();
        assert!(before == after);
    }
}

#[test]
fn any_order_keeps_what_each_shot_shows() {
    let mut dice = Dice(500);
    let mut world = any_film(&mut dice, &World::new().project, [24, 1], 9);
    let id = film(&world.project);
    let strip = |world: &World| -> Vec<ShotId> {
        row(&world.project, id)
            .into_iter()
            .map(|(shot, _)| shot)
            .collect()
    };
    let all: Vec<_> = strip(&world);
    let shows =
        |world: &World| -> Vec<_> { all.iter().map(|shot| pictures(world, *shot)).collect() };
    let before = shows(&world);
    let mut several = 0;
    for step in 0..500 {
        let now = strip(&world);
        let mut go: Vec<ShotId> = now.iter().copied().filter(|_| dice.below(3) == 0).collect();
        let one = dice.pick(&now).unwrap();
        if !go.contains(&one) {
            go.push(one);
        }
        let after = [None, Some(dice.pick(&now).unwrap())][dice.below(2)];
        // By hand: without those that go, and then all of them behind the last that stays.
        let at = after.and_then(|after| now.iter().position(|id| *id == after));
        let head = at.map_or(0, |at| at + 1);
        let is_put = |ids: &[ShotId], goes: bool| -> Vec<ShotId> {
            ids.iter()
                .copied()
                .filter(|id| go.contains(id) == goes)
                .collect()
        };
        let wanted = [
            is_put(&now[..head], false),
            is_put(&now, true),
            is_put(&now[head..], false),
        ];
        let with: Vec<_> = go.iter().map(|id| format!("\"{id}\"")).collect();
        let after = after.map_or("null".into(), |after| format!("\"{after}\""));
        let args = format!(
            r#"{{"shot":"{one}","with":[{}],"after":{after}}}"#,
            with.join(",")
        );
        let steps = world.steps().0;
        run(&mut world, "shot.reorder", &args);
        assert_eq!(strip(&world), wanted.concat(), "{step}");
        assert_eq!(world.steps().0 > steps, wanted.concat() != now);
        several += usize::from(go.len() > 1);
        if step % 100 == 0 {
            assert!(shows(&world) == before);
        }
    }
    assert!(several > 300 && shows(&world) == before);
}

#[test]
fn many_shots_go_at_once_and_their_orders_stay_short() {
    let mut world = any_film(&mut Dice(4), &World::new().project, [24, 1], 1000);
    let id = film(&world.project);
    let all = row(&world.project, id);
    let with: Vec<_> = all[1..990]
        .iter()
        .map(|(id, _)| format!("\"{id}\""))
        .collect();
    let (first, last) = (all[0].0, all[994].0);
    let args = format!(
        r#"{{"shot":"{first}","with":[{}],"after":"{last}"}}"#,
        with.join(",")
    );
    run(&mut world, "shot.reorder", &args);
    let now = row(&world.project, id);
    assert_eq!(now[..5], all[990..995]);
    assert_eq!(now[5..995], all[..990]);
    let longest = world
        .project
        .shots
        .values()
        .map(|(_, shot)| shot.order.as_str().len());
    assert!(longest.max().unwrap() < 12);
}

#[test]
fn what_is_heard_goes_with_its_picture() {
    let mut dice = Dice(7);
    for round in 0..40 {
        let mut world = with_sounds(&mut dice, [24, 1], 3, 20);
        let id = film(&world.project);
        let shot = row(&world.project, id)[1].0;
        // A film like any other, but without speeds that change.
        let (_, is) = world.project.shots.get_mut(&shot).unwrap();
        is.time.truncate(1);
        (is.time[0].to, is.time[0].rate) = (None, Speed(1, 1));
        // The moment of the scene at which each begins, for those of this shot.
        let moments = |project: &Project| -> Vec<Option<i64>> {
            let frames = FilmFrames::of(project, id).unwrap();
            let start = frames
                .shots
                .iter()
                .find(|is| is.shot == shot)
                .unwrap()
                .first;
            let start = frames.rate.start_of(start).flicks();
            let rows = project.rows.values().map(|(_, row)| {
                let Row::Sound(sound) = row else { panic!() };
                let begins = begins(project, id, sound).unwrap().start.flicks();
                let its = sound.anchor.of == Some(shot.to_string());
                let at = Time::from_flicks(begins - start);
                its.then(|| scene_time(&project.shots[&shot].1, at).flicks())
            });
            rows.collect()
        };
        let before = moments(&world.project);
        assert!(before.iter().any(Option::is_some));
        let rate = [(1, 2), (3, 10), (-1, 1), (2, 1)][round % 4];
        runs(&mut world, shot, rate, ["action", "length"][round / 4 % 2]);
        for (is, was) in moments(&world.project).iter().zip(&before) {
            let far = is.zip(*was).map(|(is, was)| is.abs_diff(was));
            assert!(far.is_none_or(|far| far <= 2), "{rate:?}: {far:?}");
            assert_eq!(is.is_some(), was.is_some());
        }
    }
}

#[test]
fn the_same_moment_is_seen_again_with_another_camera() {
    let mut world = World::new();
    let shot = first(&world);
    let cameras = world.project.placements.iter();
    let cameras =
        cameras.filter(|(_, (_, is))| world.project.entities[&is.entity].kind() == "camera");
    let ids: Vec<_> = cameras.map(|(id, _)| *id).collect();
    let is = world.project.shots[&shot].1.camera;
    let other = *ids.iter().find(|id| Some(**id) != is).unwrap();
    let new = ShotId::new(9, [9; 10]);
    let args = format!(r#"{{"id":"{new}","shot":"{shot}","camera":"{other}"}}"#);
    run(&mut world, "shot.again", &args);
    let all = row(&world.project, film(&world.project));
    assert_eq!((all.len(), all[1].0), (3, new));
    let (_, made) = &world.project.shots[&new];
    assert_eq!(made.camera, Some(other));
    assert_eq!(made.origin.as_ref().unwrap().shot, shot);
    let times = |shot| {
        pictures(&world, shot)
            .iter()
            .map(|is| is.t)
            .collect::<Vec<_>>()
    };
    assert_eq!(times(shot), times(new));

    // Not with something that is no camera, and then nothing is there.
    let floor = world
        .project
        .placements
        .keys()
        .find(|id| !ids.contains(id))
        .unwrap();
    let args =
        format!(r#"{{"id":"sh_00000000000000000000000001","shot":"{shot}","camera":"{floor}"}}"#);
    let why = world.run("shot.again", &args).unwrap_err().say;
    assert!(why.ends_with("is not a camera"), "{why}");
    let args = format!(r#"{{"shot":"{shot}","rate":[1,4000000000]}}"#);
    let why = world.run("shot.setTimeMap", &args).unwrap_err().say;
    assert_eq!(why, "nobody can count how long the shot would be");
}
