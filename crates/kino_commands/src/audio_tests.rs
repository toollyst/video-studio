//! Sounds begin where they were put, whatever happens to the shots around them.

use kino_document::{FilmId, Project, ShotId, Sound};
use kino_evaluate::{FilmFrames, FilmSound, heard_of, sounds_of};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::cut_tests::{any_film, join, split};
use crate::random::Dice;
use crate::tests::World;

const FILE: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";
const SECOND: i64 = FLICKS_PER_SECOND;

fn run(world: &mut World, name: &str, args: &str) {
    let done = world.run(name, args);
    done.unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
}

fn film(world: &World) -> FilmId {
    *world.project.films.keys().next().unwrap()
}

/// Two tracks, and the first shots of the film, which have so many sounds.
fn with_sounds(dice: &mut Dice, rate: [u32; 2], shots: usize, sounds: usize) -> World {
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
            _ => format!(r#","len":{}"#, dice.below(SECOND as usize)),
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
fn heard(project: &Project) -> Vec<(i64, Option<Time>, Option<Time>)> {
    let all = all(project);
    let all = all.iter().map(|one| {
        let start = one.start.unwrap().flicks();
        (one.sound.from.flicks() - start, one.start, one.end)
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
                (one.start, heard.start),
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

/// Lets some of them end with their shots.
fn end_some(world: &mut World, dice: &mut Dice) {
    let ids: Vec<_> = world.project.rows.keys().copied().collect();
    for id in ids {
        if dice.below(3) == 0 {
            let args = format!(r#"{{"clip":"{id}","onShotEnd":"cut","fadeOut":7}}"#);
            run(world, "audio.setClip", &args);
        }
    }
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
        split(&mut world, new, cut.flicks()).unwrap();
        assert!(pieces(&world.project) == before, "{number}");
        let after = all(&world.project);
        for one in &after {
            let which = one.shot.filter(|shot| [front, new].contains(shot));
            if let Some(which) = which {
                assert_eq!(which == new, one.start.unwrap() >= cut, "{number}");
                locked += i32::from(is_locked && which == new);
            }
        }
        // The first part goes away, and what belongs to the second one is as much earlier.
        let its = |project: &Project| -> Vec<_> {
            let all = all(project).into_iter().filter(|one| one.shot == Some(new));
            all.map(|one| (one.sound.id, one.start, one.end)).collect()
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
        split(&mut world, new, frames.rate.start_of(cut).flicks()).unwrap();
        assert!(pieces(&world.project) == before, "{number}");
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

#[test]
fn what_is_left_of_a_trimmed_sound_stays_where_it_is() {
    let mut dice = Dice(5);
    let mut world = with_sounds(&mut dice, [24, 1], 3, 60);
    let ids: Vec<_> = world.project.rows.keys().copied().collect();
    for _ in 0..500 {
        let at = dice.below(ids.len());
        let before = heard(&world.project)[at];
        let by = dice.below(2 * SECOND as usize) as i64 - SECOND;
        let len = (dice.below(2) == 0).then(|| dice.below(SECOND as usize));
        let more = len
            .map(|len| format!(r#","len":{len}"#))
            .unwrap_or_default();
        let args = format!(r#"{{"clip":"{}","start":{by}{more}}}"#, ids[at]);
        run(&mut world, "audio.trimClip", &args);
        let after = heard(&world.project)[at];
        let (is, sounds) = (after.1.unwrap().flicks(), all(&world.project));
        assert_eq!(after.0, before.0, "{args}");
        // Nothing before the file is there, and there is always something left.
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
            "cannot go along",
        ),
        (
            "audio.setClip",
            format!(r#"{{"clip":"{sound}","onShotEnd":"fade"}}"#),
            "nothing that can happen",
        ),
        (
            "audio.setTrack",
            format!(r#"{{"film":"{film}","track":"{track}",{new},"bus":"master"}}"#),
            "no bus",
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
