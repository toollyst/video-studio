//! Letting a shot begin or end elsewhere touches nothing else: every picture that is seen before
//! and after is the same moment of its scene, and what is heard with it stays with it.

use std::collections::BTreeMap;

use kino_document::{FilmId, Project, Row, Shot, ShotId, Span, Speed};
use kino_evaluate::{FilmFrames, begins, evaluate_shot, scene_time, time_in_shot};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::Code;
use crate::tests::World;
use crate::tests::audio;
use crate::tests::cut::any_film;
use crate::tests::random::Dice;
use crate::tests::shot::row;

const SECOND: i64 = FLICKS_PER_SECOND;
const FRAME: i64 = SECOND / 24;

fn film(project: &Project) -> FilmId {
    *project.films.keys().next().unwrap()
}

fn trim(world: &mut World, shot: ShotId, edge: &str, by: i64) {
    let args = format!(r#"{{"shot":"{shot}","edge":"{edge}","by":{by}}}"#);
    let done = world.run("shot.trim", &args);
    done.unwrap_or_else(|why| panic!("{args}: {why:?}"));
}

fn roll(world: &mut World, front: ShotId, back: ShotId, by: i64) {
    let args = format!(r#"{{"front":"{front}","back":"{back}","by":{by}}}"#);
    let done = world.run("shot.roll", &args);
    done.unwrap_or_else(|why| panic!("{args}: {why:?}"));
}

/// Of a shot at least one frame has to be left. Whoever asks for less hears that.
fn is_refused(world: &mut World, name: &str, args: &str) {
    let before = world.project.to_files();
    let why = world.run(name, args).unwrap_err();
    assert_eq!(why.code.as_str(), "outOfRange", "{args}");
    assert!(why.fix.is_some_and(|fix| fix.contains("can go away")));
    assert!(world.project.to_files() == before);
}

fn shot(world: &World, id: ShotId) -> &Shot {
    &world.project.shots[&id].1
}

/// The moment of the scene at every picture of a shot.
fn moments(project: &Project, frames: &FilmFrames, id: ShotId) -> Vec<Time> {
    let count = frames.shots.iter().find(|shot| shot.shot == id);
    let shot = &project.shots[&id].1;
    let at = |k| scene_time(shot, time_in_shot(frames.rate, k, 0.0));
    (0..count.unwrap().frames).map(at).collect()
}

pub fn all_moments(project: &Project) -> (i64, BTreeMap<ShotId, Vec<Time>>) {
    let frames = FilmFrames::of(project, film(project)).unwrap();
    let all = frames.shots.iter();
    let all = all.map(|shot| (shot.shot, moments(project, &frames, shot.shot)));
    (frames.frames, all.collect())
}

#[test]
fn nothing_else_changes_in_ten_thousand_changes() {
    let (like, mut dice) = (World::new().project, Dice(65));
    let (mut done, mut rolled, mut refused) = (0, 0, 0);
    while done < 10_000 {
        let rate = [[24, 1], [30000, 1001], [60, 1]][dice.below(3)];
        let mut world = any_film(&mut dice, &like, rate, 5);
        let rate = FrameRate::new(rate[0], rate[1]).unwrap();
        let ids: Vec<_> = row(&world.project, film(&like));
        for _ in 0..40 {
            done += 1;
            let (all, before) = all_moments(&world.project);
            let n = dice.below(25) as i64 - 12;
            let by = rate.start_of(n.abs()).flicks() * n.signum();
            let at = dice.below(ids.len());
            let id = ids[at].0;
            // Between two of them, a bit more than a frame does not matter.
            let more = dice.below(100) as i64;
            if at + 1 < ids.len() && dice.below(3) == 0 {
                let back = ids[at + 1].0;
                let end = |world: &World| scene_time(shot(world, back), shot(world, back).length);
                let ends = end(&world);
                let left = [(id, n), (back, -n)].map(|(id, n)| before[&id].len() as i64 + n);
                if left[0] < 1 || left[1] < 1 {
                    let by = by + more;
                    let args = format!(r#"{{"front":"{id}","back":"{back}","by":{by}}}"#);
                    is_refused(&mut world, "shot.roll", &args);
                    refused += 1;
                    continue;
                }
                roll(&mut world, id, back, by + more);
                let (now, after) = all_moments(&world.project);
                assert_eq!((now, end(&world)), (all, ends));
                let kept = before[&id].len().min(after[&id].len());
                assert_eq!(after[&id][..kept], before[&id][..kept]);
                let (a, b) = (&after[&back], &before[&back]);
                let kept = a.len().min(b.len());
                assert_eq!(a[a.len() - kept..], b[b.len() - kept..]);
                let others = |all: &BTreeMap<ShotId, Vec<Time>>| {
                    let mut all = all.clone();
                    all.retain(|is, _| *is != id && *is != back);
                    all
                };
                assert!(others(&after) == others(&before));
                rolled += 1;
                continue;
            }
            let edge = ["start", "end"][dice.below(2)];
            let wanted = if edge == "end" { n } else { -n };
            if before[&id].len() as i64 + wanted < 1 {
                let by = by + more;
                let args = format!(r#"{{"shot":"{id}","edge":"{edge}","by":{by}}}"#);
                is_refused(&mut world, "shot.trim", &args);
                refused += 1;
                continue;
            }
            trim(&mut world, id, edge, by + more);
            let (now, mut after) = all_moments(&world.project);
            let (mut before, is) = (before, after.remove(&id).unwrap());
            let was = before.remove(&id).unwrap();
            assert!(before == after);
            let grown = is.len() as i64 - was.len() as i64;
            assert_eq!(grown, wanted);
            assert_eq!(now - all, grown);
            let kept = is.len().min(was.len());
            if edge == "end" {
                assert_eq!(is[..kept], was[..kept]);
            } else {
                assert_eq!(is[is.len() - kept..], was[was.len() - kept..]);
            }
        }
    }
    assert!(rolled > 1000 && refused > 100, "{rolled} {refused}");
}

/// The first two shots of the usual film.
fn two(world: &World) -> [ShotId; 2] {
    let all = row(&world.project, film(&world.project));
    [all[0].0, all[1].0]
}

#[test]
fn there_and_back_leaves_no_trace() {
    let mut world = World::new();
    let [front, back] = two(&world);
    let before = world.project.to_files();
    for by in [1, 12, 59, -7, -59] {
        for edge in ["start", "end"] {
            trim(&mut world, front, edge, by * FRAME);
            trim(&mut world, front, edge, -by * FRAME);
            assert!(world.project.to_files() == before, "{edge} {by}");
        }
        let by = by.clamp(-59, 35);
        roll(&mut world, front, back, by * FRAME);
        roll(&mut world, front, back, -by * FRAME);
        assert!(world.project.to_files() == before, "{by}");
    }
}

#[test]
fn a_shot_that_gets_slower_does_so_as_before() {
    let mut world = World::new();
    let [front, _] = two(&world);
    let span = Span {
        t: Some(Time::default()),
        to: Some(Speed(1, 5)),
        ..Span::default()
    };
    let (_, is) = world.project.shots.get_mut(&front).unwrap();
    (is.time, is.length) = (vec![span], Time::from_flicks(2 * SECOND));
    let before = all_moments(&world.project).1[&front].clone();
    trim(&mut world, front, "end", SECOND / 2);
    let after = all_moments(&world.project).1[&front].clone();
    assert_eq!((before.len(), after.len()), (48, 60));
    assert_eq!(after[..48], before[..]);
    // It goes on at the last speed.
    let step = after[59].flicks() - after[58].flicks();
    assert_eq!(step, FRAME / 5);
}

#[test]
fn before_the_scene_begins_everything_waits() {
    let mut world = World::new();
    let [front, _] = two(&world);
    let picture = |world: &World, k| {
        let rate = FrameRate::new(24, 1).unwrap();
        evaluate_shot(&world.project, front, rate, k, 0.0).unwrap()
    };
    let first = picture(&world, 0);
    let moment = first.at.moment.clone();
    // Also without that: what comes before a shot can be asked for.
    let early = picture(&world, -8);
    assert_eq!(early.t.flicks(), -8 * FRAME);
    trim(&mut world, front, "start", -SECOND);
    assert_eq!(all_moments(&world.project).0, 96 + 24);
    for k in 0..24 {
        let is = picture(&world, k);
        assert_eq!(is.t.flicks(), (k - 24) * FRAME);
        // Nothing moves yet, so no picture is different.
        assert!(is.at.moment == moment, "{k}");
    }
    assert_eq!(picture(&world, 24).t, first.t);
}

#[test]
fn what_is_heard_stays_with_the_picture() {
    let mut dice = Dice(6);
    for round in 0..90 {
        let mut world = audio::with_sounds(&mut dice, [24, 1], 4, 30);
        let id = film(&world.project);
        let locked = world.project.films[&id].audio.tracks[0].id;
        let [bus, master] = [dice.id("bu"), dice.id("bu")];
        let lock = format!(
            r#"{{"film":"{id}","track":"{locked}","locked":true,"newBus":{bus},"newMaster":{master}}}"#
        );
        world.run("audio.setTrack", &lock).unwrap();
        let ids = row(&world.project, id);
        let at = dice.below(3);
        let (one, next) = (ids[at].0, ids[at + 1].0);
        let start = |project: &Project, shot: ShotId| {
            let frames = FilmFrames::of(project, id).unwrap();
            let is = frames.shots.iter().find(|is| is.shot == shot).unwrap();
            frames.rate.start_of(is.first).flicks()
        };
        // When each is heard, counted from a picture of its shot.
        let heard = |project: &Project| {
            let rows = project.rows.values();
            let all = rows.map(|(_, row)| {
                let Row::Sound(sound) = row else { panic!() };
                let at = begins(project, id, sound).unwrap().start.flicks();
                let shot = sound.anchor.of.as_deref().and_then(ShotId::parse);
                let picture =
                    shot.map(|of| start(project, of) - project.shots[&of].1.skip.flicks());
                (picture.map(|picture| at - picture), at)
            });
            all.collect::<Vec<_>>()
        };
        let before = heard(&world.project);
        let by = (dice.below(13) as i64 - 6) * FRAME;
        if round % 3 == 0 {
            roll(&mut world, one, next, by);
            assert_eq!(heard(&world.project), before);
        } else {
            if round % 3 == 1 {
                trim(&mut world, one, "start", by);
            } else {
                let args = format!(r#"{{"shot":"{one}","by":{by}}}"#);
                world.run("shot.slip", &args).unwrap();
            }
            for (is, was) in heard(&world.project).iter().zip(&before) {
                // What stands in the film stays there.
                assert!(is.0 == was.0 && (is.0.is_some() || is.1 == was.1));
            }
        }
    }
}

#[test]
fn the_last_shot_gets_longer_until_somebody_ends_it() {
    let mut world = World::new();
    let id = film(&world.project);
    let [front, back] = two(&world);
    let auto = |world: &World| world.project.films[&id].last_shot_auto;
    let ends = |world: &World, shot: ShotId| {
        let is = &world.project.shots[&shot].1;
        scene_time(is, is.length).flicks()
    };
    let (motion, layers) = world
        .project
        .motions
        .iter()
        .next()
        .map(|(at, is)| (at.1, is))
        .unwrap();
    let path = layers.takes[0].layers[0].position.as_ref().unwrap();
    let last = path.path.as_ref().unwrap().points.last().unwrap().id;
    let move_to = |world: &mut World, seconds: i64| {
        let t = seconds * SECOND;
        let args = format!(r#"{{"placement":"{motion}","point":"{last}","t":{t}}}"#);
        world.run("motion.setPointTime", &args).unwrap();
    };
    move_to(&mut world, 9);
    let before = ends(&world, back);
    let on = |world: &mut World, on: bool| {
        let args = format!(r#"{{"film":"{id}","on":{on}}}"#);
        world.run("film.setLastShotAuto", &args).unwrap();
    };
    on(&mut world, true);
    assert_eq!(ends(&world, back), 12 * SECOND);
    let steps = world.steps().0;
    move_to(&mut world, 14);
    assert_eq!(ends(&world, back), 17 * SECOND);
    assert_eq!(world.steps().0, steps + 1);
    world.run("history.undo", "{}").unwrap();
    assert_eq!(ends(&world, back), 12 * SECOND);
    world.run("history.redo", "{}").unwrap();
    // Nothing that was seen goes away by itself, and nothing about another shot matters.
    move_to(&mut world, 10);
    trim(&mut world, front, "end", 5 * FRAME);
    trim(&mut world, back, "start", FRAME);
    roll(&mut world, front, back, -FRAME);
    assert_eq!((ends(&world, back), auto(&world)), (17 * SECOND, true));

    trim(&mut world, back, "end", -5 * SECOND);
    assert_eq!((ends(&world, back), auto(&world)), (12 * SECOND, false));
    move_to(&mut world, 14);
    assert_eq!(ends(&world, back), 12 * SECOND);
    world.run("history.goTo", r#"{"step":0}"#).unwrap();
    assert!(ends(&world, back) < before + 1 && !auto(&world));
}

/// Only the shot that was the last one goes on by itself, or what it was cut into. One that comes
/// last because others went away, or that is put there, ends where somebody let it end.
#[test]
fn a_shot_that_comes_last_ends_where_it_did() {
    let mut start = World::new();
    let id = film(&start.project);
    let [front, back] = two(&start);
    let args = format!(r#"{{"film":"{id}","on":true}}"#);
    trim(&mut start, front, "end", -3 * FRAME);
    start.run("film.setLastShotAuto", &args).unwrap();
    let start = start.project;
    let new = "sh_01kdvdna0fe00800000000000z";
    let run = |name: &str, args: String| {
        let mut world = World {
            project: start.clone(),
            history: Default::default(),
        };
        world.run(name, &args).unwrap();
        // Whatever comes then does not make it longer either.
        let args = format!(r#"{{"shot":"{front}","name":"A"}}"#);
        world.run("shot.rename", &args).unwrap();
        world
    };
    let last = |world: &World| row(&world.project, id).last().unwrap().0;
    let is = |world: &World| world.project.films[&id].last_shot_auto;
    let long = start.shots[&front].1.length;
    for (name, args) in [
        ("shot.delete", format!(r#"{{"shot":"{back}"}}"#)),
        (
            "shot.setEnabled",
            format!(r#"{{"shot":"{back}","enabled":false}}"#),
        ),
        (
            "shot.reorder",
            format!(r#"{{"shot":"{front}","after":"{back}"}}"#),
        ),
        (
            "shot.duplicate",
            format!(r#"{{"id":"{new}","shot":"{front}","after":"{back}"}}"#),
        ),
    ] {
        let mut world = run(name, args);
        for at in world.project.shots.keys().filter(|at| **at != back) {
            assert_eq!(shot(&world, *at).length, long, "{name}");
        }
        assert!(!is(&world), "{name}");
        world.run("history.undo", "{}").unwrap();
        world.run("history.undo", "{}").unwrap();
        assert!(world.project.to_files() == start.to_files(), "{name}");
    }

    // These go on where the last one did.
    let (frames, scene) = (
        FilmFrames::of(&start, id).unwrap(),
        start.shots[&back].1.scene,
    );
    let at = frames.rate.start_of(frames.frames - 5).flicks();
    let scene = scene.unwrap();
    for (name, args) in [
        (
            "shot.split",
            format!(r#"{{"id":"{new}","film":"{id}","t":{at}}}"#),
        ),
        (
            "shot.duplicate",
            format!(r#"{{"id":"{new}","shot":"{back}"}}"#),
        ),
        (
            "shot.add",
            format!(r#"{{"id":"{new}","film":"{id}","scene":"{scene}","length":{SECOND}}}"#),
        ),
    ] {
        let world = run(name, args);
        assert!(is(&world), "{name}");
        let is = shot(&world, last(&world));
        assert_eq!(is.id.to_string(), new, "{name}");
        let whole = &start.shots[&back].1;
        let ends = |shot: &Shot| scene_time(shot, shot.length).flicks();
        assert!((ends(is) - ends(whole)).abs() < FRAME, "{name}");
    }
}

/// What never comes to that moment is left alone, and one whose length somebody typed too.
#[test]
fn no_shot_gets_longer_in_vain() {
    for (rate, grows) in [((0, 1), false), ((-1, 1), false), ((1, 2), true)] {
        let mut world = World::new();
        let id = film(&world.project);
        let [_, back] = two(&world);
        let (_, is) = world.project.shots.get_mut(&back).unwrap();
        is.time[0].rate = Speed(rate.0, rate.1);
        let was = is.length;
        let args = format!(r#"{{"film":"{id}","on":true}}"#);
        world.run("film.setLastShotAuto", &args).unwrap();
        assert_eq!(shot(&world, back).length != was, grows, "{rate:?}");
        assert!(world.project.films[&id].last_shot_auto);

        let args = format!(r#"{{"of":"{back}","path":["length"],"to":{SECOND}}}"#);
        world.run("value.set", &args).unwrap();
        assert_eq!(shot(&world, back).length.flicks(), SECOND);
        assert!(!world.project.films[&id].last_shot_auto);
    }
}

#[test]
fn only_two_shots_beside_each_other_have_a_cut() {
    let mut world = World::new();
    let [front, back] = two(&world);
    let args = format!(r#"{{"front":"{back}","back":"{front}","by":{FRAME}}}"#);
    let refusal = world.run("shot.roll", &args).unwrap_err();
    assert_eq!(refusal.code, Code::BadValue);
    assert_eq!(refusal.say, "\"back\" has to come after \"front\"");
}
