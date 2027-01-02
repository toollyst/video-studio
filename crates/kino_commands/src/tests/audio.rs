//! Sounds begin where they were put, whatever happens to the shots around them.

use std::collections::BTreeMap;

use kino_document::{FilmId, Project, ShotId, Sound};
use kino_evaluate::{FilmFrames, FilmSound, heard_of, sounds_of};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::tests::World;
use crate::tests::cut::{any_film, join, split};
use crate::tests::random::Dice;

const FILE: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
const SECOND: i64 = FLICKS_PER_SECOND;
/// A sound is a millisecond long at least.
const LEAST: i64 = SECOND / 1000;

fn run(world: &mut World, name: &str, args: &str) {
    let done = world.run(name, args);
    done.unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
}

fn film(world: &World) -> FilmId {
    *world.project.films.keys().next().unwrap()
}

/// Two tracks, and the first shots of the film, which have so many sounds.
pub fn with_sounds(dice: &mut Dice, rate: [u32; 2], shots: usize, sounds: usize) -> World {
    let mut world = any_film(dice, &World::new().project, rate, shots);
    let film = film(&world);
    for bus in ["effects", "music"] {
        let args = format!(
            r#"{{"id":{},"film":"{film}","name":"{bus}","bus":"{bus}","newBus":{},"newMaster":{}}}"#,
            dice.id("tr"),
            dice.id("bu"),
            dice.id("bu")
        );
        run(&mut world, "audio.addTrack", &args);
    }
    let shots: Vec<ShotId> = world.project.shots.keys().copied().collect();
    for _ in 0..sounds {
        let tracks = &world.project.films[&film].audio.tracks;
        let track = tracks[dice.below(2)].id;
        let shot = match dice.pick(&shots).filter(|_| dice.below(3) > 0) {
            Some(shot) => format!(r#","shot":"{shot}""#),
            None => String::new(),
        };
        // Also a bit before the film, and never on a sample.
        let at = dice.below(SECOND as usize) as i64 - SECOND / 10;
        let len = match dice.below(2) {
            0 => String::new(),
            _ => format!(r#","len":{}"#, LEAST + dice.below(SECOND as usize) as i64),
        };
        let args = format!(
            r#"{{"id":{},"film":"{film}","track":"{track}","asset":"{FILE}","at":{at},"from":{}{shot}{len}}}"#,
            dice.id("au"),
            dice.below(SECOND as usize)
        );
        run(&mut world, "audio.addClip", &args);
    }
    world
}

fn all(project: &Project) -> Vec<FilmSound<'_>> {
    let film = *project.films.keys().next().unwrap();
    sounds_of(project, film, false).unwrap()
}

/// Which moment of its file is heard at the moment 0 of the film, and from when to when.
pub fn heard(project: &Project) -> Vec<(i64, Option<Time>, Option<Time>)> {
    let all = all(project);
    let all = all.iter().map(|one| {
        let start = one.start().unwrap().flicks();
        (one.sound.from.flicks() - start, one.start(), one.end())
    });
    all.collect()
}

#[test]
fn a_sound_begins_where_it_was_put() {
    let mut dice = Dice(3);
    for rate in [[24, 1], [30000, 1001], [60, 1]] {
        let mut world = with_sounds(&mut dice, rate, 5, 200);
        let film = film(&world);
        // Some go along with the moment of a shot's own time.
        for (_, row) in world.project.rows.values_mut().step_by(4) {
            let kino_document::Row::Sound(sound) = row else {
                panic!()
            };
            if sound.anchor.of.is_some() {
                sound.anchor.to = "map".into();
            }
        }
        let frames = FilmFrames::of(&world.project, film).unwrap();
        let all = sounds_of(&world.project, film, false).unwrap();
        let heard = heard_of(&world.project, film, 48_000, &all).unwrap().sounds;
        assert_eq!((all.len(), heard.len()), (200, 200));
        for (one, heard) in all.iter().zip(&heard) {
            let Sound { anchor, len, .. } = one.sound;
            let shot = anchor.of.as_deref().map(|of| {
                let shot = frames.shots.iter().find(|shot| shot.shot.to_string() == of);
                let first = shot.unwrap().first;
                let skip = world.project.shots[&shot.unwrap().shot].1.skip.flicks();
                let own = if anchor.to == "map" { skip } else { 0 };
                // By hand: so many flicks of a frame, to the nearest one.
                let frame = SECOND as f64 * f64::from(rate[1]) / f64::from(rate[0]);
                (first as f64 * frame).round() as i64 - own
            });
            let start = shot.unwrap_or(0) + anchor.offset.flicks();
            let sample = (start as f64 / 14_700.0 + 0.5).floor() as i64;
            assert_eq!(
                (one.start(), heard.start),
                (Some(Time::from_flicks(start)), sample)
            );
            let end =
                len.map(|len| ((start + len.flicks()) as f64 / 14_700.0 + 0.5).floor() as i64);
            assert_eq!(heard.len, end.map(|end| end - sample));
        }
    }
}

/// The same with one instead of two where the second goes on with the file of the first.
fn pieces(project: &Project) -> Vec<(i64, Option<Time>, Option<Time>)> {
    let mut all = heard(project);
    all.sort_unstable();
    all.dedup_by(|next, one| {
        let goes_on = next.0 == one.0 && next.1 == one.2;
        if goes_on {
            one.2 = next.2;
        }
        goes_on
    });
    // One that begins after its shot ends is silent.
    all.retain(|(_, start, end)| end.is_none_or(|end| Some(end) > *start));
    all
}

/// Lets some of them end with their shots. They come and go in up to two seconds.
fn end_some(world: &mut World, dice: &mut Dice) {
    let ids: Vec<_> = world.project.rows.keys().copied().collect();
    for id in ids {
        if dice.below(3) == 0 {
            let [comes, goes] = [0, 1].map(|_| dice.below(2) * dice.below(2 * SECOND as usize));
            let fades = format!(r#""fadeIn":{comes},"fadeOut":{goes}"#);
            let args = format!(r#"{{"clip":"{id}","onShotEnd":"cut",{fades}}}"#);
            run(world, "audio.setClip", &args);
        }
    }
}

/// How loud every sound is because it comes or goes, at many moments of the film. Those that go
/// on with the file of another one count as that one, and where a sound begins or ends it can
/// have none of both.
fn faded(project: &Project) -> BTreeMap<(i64, i64), f64> {
    let mut all = BTreeMap::new();
    for one in self::all(project) {
        // Nobody knows here how long the file is.
        let start = one.start().unwrap().flicks();
        let end = one.end().map_or(i64::MAX / 2, Time::flicks);
        let from = one.sound.from.flicks() - start;
        let part = |far: i64, whole: Time| match far < whole.flicks() {
            true => far as f64 / whole.flicks() as f64,
            false => 1.0,
        };
        let step = SECOND / 7;
        for t in (start / step..=end.min(90 * SECOND) / step).map(|n| n * step) {
            if t > start && t < end {
                let [before, after] = one.sound.faded.map(Time::flicks);
                let comes = part(t - start + before, one.sound.fade_in);
                let goes = part(end - t + after, one.sound.fade_out);
                *all.entry((from, t)).or_insert(1.0) *= comes * goes;
            }
        }
    }
    all
}

/// Whether nobody hears a difference, except for what is not a flick.
fn is_as_loud(project: &Project, was: &BTreeMap<(i64, i64), f64>) -> bool {
    let is = faded(project);
    was.iter()
        .all(|(at, was)| is.get(at).is_none_or(|is| (is - was).abs() < 1e-6))
}

#[test]
fn a_sound_goes_along_with_the_part_of_the_shot_where_it_begins() {
    let mut dice = Dice(28);
    let mut locked = 0;
    for number in 0..200 {
        let rate = [[24, 1], [30000, 1001], [60, 1]][number % 3];
        let mut world = with_sounds(&mut dice, rate, 3, 6);
        for (_, row) in world.project.rows.values_mut().step_by(3) {
            if let kino_document::Row::Sound(sound) = row
                && sound.anchor.of.is_some()
            {
                sound.anchor.to = "map".into();
            }
        }
        let film = film(&world);
        // Whoever locks the sounds can cut the pictures all the same.
        let is_locked = number % 2 == 0;
        if is_locked {
            for track in world.project.films[&film].audio.tracks.clone() {
                let args = format!(
                    r#"{{"film":"{film}","track":"{}","locked":true,"newBus":{},"newMaster":{}}}"#,
                    track.id,
                    dice.id("bu"),
                    dice.id("bu")
                );
                run(&mut world, "audio.setTrack", &args);
            }
        } else {
            end_some(&mut world, &mut dice);
        }
        let before = pieces(&world.project);
        let frames = FilmFrames::of(&world.project, film).unwrap();
        let shot = &frames.shots[dice.below(3)];
        let (front, first) = (shot.shot, shot.first);
        let cut = first + 1 + dice.below(shot.frames as usize - 1) as i64;
        let [first, cut] = [first, cut].map(|k| frames.rate.start_of(k));
        let new = ShotId::new(dice.next(), [7; 10]);
        let loud = faded(&world.project);
        split(&mut world, new, cut.flicks()).unwrap();
        assert!(pieces(&world.project) == before, "{number}");
        assert!(is_as_loud(&world.project, &loud), "{number}");
        let after = all(&world.project);
        for one in &after {
            let which = one.shot.filter(|shot| [front, new].contains(shot));
            if let Some(which) = which {
                assert_eq!(which == new, one.start().unwrap() >= cut, "{number}");
                locked += i32::from(is_locked && which == new);
            }
        }
        // The first part goes away, and what belongs to the second one is as much earlier.
        let its = |project: &Project| -> Vec<_> {
            let all = all(project).into_iter().filter(|one| one.shot == Some(new));
            all.map(|one| (one.sound.id, one.start(), one.end()))
                .collect()
        };
        let was = its(&world.project);
        run(
            &mut world,
            "shot.delete",
            &format!(r#"{{"shot":"{front}"}}"#),
        );
        let by = cut.flicks() - first.flicks();
        let sooner = |t: Option<Time>| t.map(|t| Time::from_flicks(t.flicks() - by));
        let was: Vec<_> = was
            .into_iter()
            .map(|(id, start, end)| (id, sooner(start), sooner(end)))
            .collect();
        assert_eq!(its(&world.project), was, "{number}");
    }
    assert!(locked > 20, "{locked}");
}

#[test]
fn shots_that_are_cut_and_joined_change_nothing_that_is_heard() {
    let mut dice = Dice(8);
    for number in 0..200 {
        let rate = [[24, 1], [30000, 1001], [60, 1]][number % 3];
        let mut world = with_sounds(&mut dice, rate, 3, 6);
        let ends = number % 2 == 0;
        if ends {
            end_some(&mut world, &mut dice);
        }
        let film = film(&world);
        let (begin, before) = (world.project.to_files(), pieces(&world.project));
        let steps = world.steps().0;
        let frames = FilmFrames::of(&world.project, film).unwrap();
        let shot = &frames.shots[dice.below(3)];
        let cut = shot.first + 1 + dice.below(shot.frames as usize - 1) as i64;
        let new = ShotId::new(dice.next(), [7; 10]);
        let whole = world.project.rows.clone();
        let front = shot.shot;
        let loud = faded(&world.project);
        split(&mut world, new, frames.rate.start_of(cut).flicks()).unwrap();
        assert!(pieces(&world.project) == before, "{number}");
        assert!(is_as_loud(&world.project, &loud), "{number}");
        // Joined at once, every sound is what it was.
        join(&mut world, front, new).unwrap();
        assert!(world.project.rows == whole, "{number}");
        run(&mut world, "history.undo", "{}");
        // Now some of them go along with something else.
        let ids: Vec<_> = world.project.rows.keys().copied().collect();
        for id in ids {
            let args = format!(
                r#"{{"clip":"{id}","to":"{}"}}"#,
                ["film", "shot"][dice.below(2)]
            );
            // Those that begin before the film or after it go along with no shot.
            _ = world.run("audio.setClip", &args);
        }
        // One that ended with its shot goes on when it goes along with the film.
        let now = pieces(&world.project);
        assert!(ends || now == before, "{number}");
        let before = now;
        join(&mut world, front, new).unwrap();
        assert!(pieces(&world.project) == before, "{number}");
        while world.steps().0 > steps {
            run(&mut world, "history.undo", "{}");
        }
        assert!(world.project.to_files() == begin, "{number}");
    }
}

/// The shot is cut in the middle of a fade, and in what is left of it once more.
#[test]
fn a_fade_goes_on_where_its_sound_was_cut() {
    let mut dice = Dice(9);
    let mut world = with_sounds(&mut dice, [24, 1], 1, 1);
    let shot = *world.project.shots.keys().next().unwrap();
    let id = *world.project.rows.keys().next().unwrap();
    world.project.shots.get_mut(&shot).unwrap().1.length = Time::from_flicks(5 * SECOND);
    let second = |n: f64| (n * SECOND as f64) as i64;
    let args = format!(
        r#"{{"clip":"{id}","to":"shot","at":{},"fadeIn":{},"fadeOut":{},"onShotEnd":"cut"}}"#,
        second(1.0),
        second(2.0),
        second(3.0)
    );
    run(&mut world, "audio.setClip", &args);
    // It has as much as the shot, which ends before it would.
    for (_, row) in world.project.rows.values_mut() {
        if let kino_document::Row::Sound(sound) = row {
            sound.len = Some(Time::from_flicks(second(9.0)));
        }
    }
    let loud = faded(&world.project);
    let whole = world.project.rows.clone();
    let news = [2.5, 4.0].map(|at| {
        let new = ShotId::new(dice.next(), [7; 10]);
        split(&mut world, new, second(at)).unwrap();
        assert!(is_as_loud(&world.project, &loud), "{at}");
        new
    });
    let fades = |world: &World| -> Vec<_> {
        let mut all = all(&world.project);
        all.sort_by_key(|one| one.start());
        let its = all.iter().map(|one| {
            let sound = one.sound;
            let [a, b] = sound.faded;
            [sound.fade_in, a, sound.fade_out, b].map(Time::seconds)
        });
        its.collect()
    };
    let parts = [
        [2.0, 0.0, 3.0, 2.5],
        [2.0, 1.5, 3.0, 1.0],
        [0.0, 0.0, 3.0, 0.0],
    ];
    assert_eq!(fades(&world), parts);
    // Whoever gives one of them another length means what is heard of that one.
    let middle = all(&world.project)
        .iter()
        .find(|one| one.start().unwrap().flicks() == second(2.5))
        .unwrap()
        .sound
        .id;
    let args = format!(r#"{{"clip":"{middle}","fadeOut":{}}}"#, second(0.5));
    run(&mut world, "audio.setClip", &args);
    assert_eq!(fades(&world)[1], [2.0, 1.5, 0.5, 0.0]);
    run(&mut world, "history.undo", "{}");
    join(&mut world, news[0], news[1]).unwrap();
    join(&mut world, shot, news[0]).unwrap();
    assert!(world.project.rows == whole);
}

#[test]
fn what_is_left_of_a_trimmed_sound_stays_where_it_is() {
    let mut dice = Dice(5);
    let mut world = with_sounds(&mut dice, [24, 1], 3, 60);
    let ids: Vec<_> = world.project.rows.keys().copied().collect();
    let mut refused = 0;
    for _ in 0..500 {
        let at = dice.below(ids.len());
        let before = heard(&world.project)[at];
        let by = dice.below(2 * SECOND as usize) as i64 - SECOND;
        let len = (dice.below(2) == 0).then(|| dice.below(SECOND as usize));
        let more = len
            .map(|len| format!(r#","len":{len}"#))
            .unwrap_or_default();
        let args = format!(r#"{{"clip":"{}","start":{by}{more}}}"#, ids[at]);
        let is = &all(&world.project)[at];
        let [from, was] = [Some(is.sound.from), is.sound.len].map(|t| t.map(Time::flicks));
        let left = len.map(|len| len as i64).or(was.map(|len| len - by));
        // Nothing before the file is there, and there is always something left.
        if from.unwrap() + by < 0 || left.is_some_and(|left| left < LEAST) {
            let files = world.project.to_files();
            let why = world.run("audio.trimClip", &args).unwrap_err();
            assert_eq!(why.code.as_str(), "outOfRange", "{args}");
            assert!(world.project.to_files() == files);
            refused += 1;
            continue;
        }
        run(&mut world, "audio.trimClip", &args);
        let after = heard(&world.project)[at];
        let (is, sounds) = (after.1.unwrap().flicks(), all(&world.project));
        assert_eq!(after.0, before.0, "{args}");
        assert!(sounds[at].sound.from >= Time::default());
        assert!(
            after.2.is_none_or(|end| end.flicks() - is >= 705_600),
            "{args}"
        );
        if len.is_none() {
            assert_eq!(
                after.2,
                before.2.max(after.2.map(|_| before.2.unwrap())),
                "{args}"
            );
        }
        assert_eq!(sounds[at].sound.len.is_some(), after.2.is_some());
    }
    assert!((50..450).contains(&refused), "{refused}");
}

/// Everything that nobody can do says why, and changes nothing.
#[test]
fn what_cannot_be_is_said() {
    let mut dice = Dice(1);
    let mut world = with_sounds(&mut dice, [24, 1], 2, 1);
    let film = film(&world);
    let track = world.project.films[&film].audio.tracks[0].id;
    let sound = *world.project.rows.keys().next().unwrap();
    run(
        &mut world,
        "audio.setClip",
        &format!(r#"{{"clip":"{sound}","track":"{track}","to":"film","at":-5}}"#),
    );
    let clip = |more: &str| {
        format!(
            r#"{{"id":{},"film":"{film}","track":"{track}","at":0,{more}}}"#,
            r#""au_00000000000000000000000009""#
        )
    };
    let new =
        r#""newBus":"bu_00000000000000000000000001","newMaster":"bu_00000000000000000000000002""#;
    let lock = format!(r#"{{"film":"{film}","track":"{track}",{new},"locked":true}}"#);
    let there = world.project.to_files();
    for (name, args, why) in [
        (
            "audio.addClip",
            clip(r#""asset":"../../secret""#),
            "SHA-256",
        ),
        (
            "audio.addClip",
            clip(&format!(
                r#""asset":"{FILE}","shot":"sh_00000000000000000000000009""#
            )),
            "no shot",
        ),
        (
            "audio.setClip",
            format!(r#"{{"clip":"{sound}","to":"shot"}}"#),
            "no shot is seen",
        ),
        (
            "audio.setClip",
            format!(r#"{{"clip":"{sound}","to":"bar"}}"#),
            "\"to\" cannot be",
        ),
        (
            "audio.setClip",
            format!(r#"{{"clip":"{sound}","onShotEnd":"fade"}}"#),
            "\"onShotEnd\" cannot be",
        ),
        (
            "audio.setTrack",
            format!(r#"{{"film":"{film}","track":"{track}",{new},"bus":"master"}}"#),
            "\"bus\" cannot be",
        ),
        (
            "batch",
            format!(
                r#"{{"name":"Two","commands":[{{"name":"audio.setTrack","args":{lock}}},{{"name":"audio.setClip","args":{{"clip":"{sound}","gain":1}}}}]}}"#
            ),
            "-",
        ),
    ] {
        let said = world.run(name, &args);
        if why == "-" {
            // The lock was not there yet.
            assert!(said.is_ok(), "{said:?}");
            break;
        }
        assert!(
            said.as_ref().is_err_and(|is| is.say.contains(why)),
            "{name} {args}: {said:?}"
        );
        assert!(world.project.to_files() == there);
    }
    let change = format!(r#"{{"clip":"{sound}","gain":2}}"#);
    let said = world.run("audio.setClip", &change).unwrap_err();
    assert!(said.say.contains("is locked"), "{said:?}");
    run(&mut world, "audio.setTrack", &lock.replace("true", "false"));
    run(&mut world, "audio.setClip", &change);
    // A track takes its sounds with it, and brings them back.
    let there = world.project.to_files();
    run(
        &mut world,
        "audio.deleteTrack",
        &format!(r#"{{"film":"{film}","track":"{track}"}}"#),
    );
    assert!(world.project.rows.is_empty());
    run(&mut world, "history.undo", "{}");
    assert!(world.project.to_files() == there);
}
