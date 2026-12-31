//! Shots are put in, moved, copied, cut in two, put together, switched off and taken out, and
//! every number stays.

use std::collections::{BTreeMap, BTreeSet};

use kino_document::{Field, FilmId, Order, Project, SceneId, ShotId};
use kino_evaluate::FilmFrames;

use crate::tests::random::Dice;
use crate::tests::{World, after};

const FIRST: &str = "sh_01kdvdna0pe00800000000000p";

/// The shots of a film as they are seen, with their numbers.
pub fn row(project: &Project, film: FilmId) -> Vec<(ShotId, String)> {
    let shots = project.shots.iter().filter(|(_, (of, _))| *of == film);
    let mut row: Vec<_> = shots
        .map(|(id, (_, shot))| (&shot.order, *id, shot.number.clone()))
        .collect();
    row.sort_unstable();
    row.into_iter()
        .map(|(_, id, number)| (id, number))
        .collect()
}

/// A command by its name and what it needs, without the { }.
fn does(world: &mut World, command: &str) {
    let (name, args) = command.split_once(' ').unwrap_or((command, ""));
    let done = world.run(name, &format!("{{{args}}}"));
    done.unwrap_or_else(|why| panic!("{command}: {why:?}"));
}

/// A thousand commands about shots in three scenes and two films, all of them taken back and
/// done again. A second list, kept by hand, says which shots should be seen in which order.
#[test]
fn a_number_never_changes_and_never_comes_twice() {
    for seed in 0..5 {
        let (mut world, mut dice) = (World::new(), Dice(seed));
        for _ in 0..2 {
            let (id, place) = (dice.id("sc"), dice.id("lo"));
            let scene = format!(r#"scene.create "id":{id},"name":"Again","newLocation":{place}"#);
            does(&mut world, &scene);
        }
        let film = format!(r#"film.create "id":{},"name":"Again""#, dice.id("fi"));
        does(&mut world, &film);
        let films: Vec<FilmId> = world.project.films.keys().copied().collect();
        let scenes: Vec<SceneId> = world.project.scenes.keys().copied().collect();
        let (from, begin) = (world.steps().0, world.project.to_files());

        let rows = films.iter().map(|film| (*film, row(&world.project, *film)));
        let mut rows: BTreeMap<FilmId, Vec<(ShotId, String)>> = rows.collect();
        let mut gone: BTreeSet<(FilmId, String)> = BTreeSet::new();
        let mut done: BTreeMap<usize, usize> = BTreeMap::new();
        for _ in 0..1000 {
            let film = dice.pick(&films).unwrap();
            let shots = rows.get_mut(&film).unwrap();
            let kind = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 5, 6, 7, 7, 7, 8, 8, 8][dice.below(19)];
            let kind = if shots.is_empty() { 0 } else { kind };
            let frames = FilmFrames::of(&world.project, film).unwrap();
            let kind = if kind == 7 && frames.frames == 0 {
                4
            } else {
                kind
            };
            let mut at = dice.below(shots.len().max(1));
            if kind == 8 {
                // Those that were cut in two and are still neighbors.
                let shot = |at: usize| &world.project.shots[&shots[at].0].1;
                let two = |at: &usize| {
                    let (a, b) = (shot(*at), shot(at + 1));
                    let end = a.skip.flicks() + a.length.flicks();
                    b.skip.flicks() == end && (a.scene, a.off) == (b.scene, b.off)
                };
                let all: Vec<usize> = (0..shots.len() - 1).filter(two).collect();
                let Some(one) = dice.pick(&all) else { continue };
                at = one;
            }
            let id = shots.get(at).map(|(id, _)| *id).unwrap_or_default();
            // After which one, or `null` at the very beginning.
            let to = dice.below(shots.len() + 1);
            let after = to.checked_sub(1).map(|at| format!("\"{}\"", shots[at].0));
            let after = after.unwrap_or("null".into());
            let new = dice.id("sh");
            let new_id = ShotId::parse(new.trim_matches('"')).unwrap();
            let (scene, n) = (dice.pick(&scenes).unwrap(), dice.below(4));
            let command = match kind {
                0 => {
                    let to = if n == 0 { shots.len() } else { to };
                    shots.insert(to, (new_id, String::new()));
                    let after = format!(r#","after":{after}"#);
                    let after = if n == 0 { "" } else { &after };
                    format!(
                        r#"add "id":{new},"film":"{film}","scene":"{scene}","length":300000000{after}"#
                    )
                }
                1 => {
                    let one = shots.remove(at);
                    shots.insert(to - usize::from(to > at), one);
                    format!(r#"reorder "shot":"{id}","after":{after}"#)
                }
                2 => {
                    shots.insert(at + 1, (new_id, String::new()));
                    format!(r#"duplicate "id":{new},"shot":"{id}""#)
                }
                3 => {
                    gone.insert((film, shots.remove(at).1.to_lowercase()));
                    format!(r#"delete "shot":"{id}""#)
                }
                4 => format!(r#"setEnabled "shot":"{id}","enabled":{}"#, n < 2),
                7 => {
                    let n = dice.below(frames.frames as usize) as i64;
                    let (shot, k) = frames.at(n).unwrap();
                    let at = shots.iter().position(|(id, _)| *id == shot.shot).unwrap();
                    if k > 0 {
                        shots.insert(at + 1, (new_id, String::new()));
                    }
                    let t = frames.rate.start_of(n).flicks();
                    format!(r#"split "id":{new},"film":"{film}","t":{t}"#)
                }
                8 => {
                    let (back, number) = shots.remove(at + 1);
                    gone.insert((film, number.to_lowercase()));
                    format!(r#"join "front":"{id}","back":"{back}""#)
                }
                5 => format!(r#"scene.setNumber "scene":"{scene}","number":"{n}""#),
                _ => {
                    let style = ["tens", "letters"][n / 2];
                    format!(r#"project.setShotNumbers "style":"{style}""#)
                }
            };
            let shot = if [5, 6].contains(&kind) { "" } else { "shot." };
            does(&mut world, &format!("{shot}{command}"));
            *done.entry(kind).or_default() += 1;
            for (film, shots) in &mut rows {
                let is = row(&world.project, *film);
                if let Some(at) = shots.iter().position(|(_, number)| number.is_empty()) {
                    shots[at].1.clone_from(&is[at].1);
                }
                assert_eq!(&is, shots, "{seed}: {command}");
                let numbers = is.iter().map(|(_, number)| number.to_lowercase());
                let all: BTreeSet<String> = numbers.collect();
                let again = all.iter().any(|one| gone.contains(&(*film, one.clone())));
                assert!(all.len() == is.len() && !again, "{seed}: {command}");
            }
        }
        assert!(
            done.len() == 9 && done.values().all(|n| *n > 20),
            "{done:?}"
        );

        let (end, steps) = (world.project.to_files(), world.steps().0 - from);
        for (way, there) in [("history.undo", begin), ("history.redo", end)] {
            (0..steps).for_each(|_| does(&mut world, way));
            assert!(world.project.to_files() == there, "{seed} {way}");
        }
    }
}

/// A line after the two shots and those before it, and the numbers of the film then.
const LINES: &str = r##"
new = shot.add {"film":"$film","scene":"$set","length":1,"after":null} | 001-0005 001-0010 001-0020
shot.add {"film":"$film","scene":"$set","length":1,"after":"sh_01kdvdna0pe00800000000000p"} | 001-0005 001-0010 001-0015 001-0020
copy = shot.duplicate {"shot":"$new","after":null} | 001-0002 001-0005 001-0010 001-0015 001-0020
other = shot.duplicate {"shot":"$new"} | 001-0002 001-0005 001-0007 001-0010 001-0015 001-0020
shot.reorder {"shot":"$copy","after":null} | nothing
shot.reorder {"shot":"$copy","after":"$copy"} | nothing
shot.reorder {"shot":"$other","after":"$new"} | nothing
shot.reorder {"shot":"sh_01kdvdna0qe00800000000000q","after":null} | 001-0020 001-0002 001-0005 001-0007 001-0010 001-0015
shot.setNumber {"shot":"sh_01kdvdna0qe00800000000000q","number":" Hero "} | Hero 001-0002 001-0005 001-0007 001-0010 001-0015
shot.setNumber {"shot":"sh_01kdvdna0qe00800000000000q","number":"HERO"} | HERO 001-0002 001-0005 001-0007 001-0010 001-0015
shot.delete {"shot":"$copy"} | HERO 001-0005 001-0007 001-0010 001-0015
scene.setNumber {"scene":"$set","number":" 12a "} | HERO 001-0005 001-0007 001-0010 001-0015
shot.add {"film":"$film","scene":"$set","length":1} | HERO 001-0005 001-0007 001-0010 001-0015 12a-0010
scene.setNumber {"scene":"$set","number":"5"} | HERO 001-0005 001-0007 001-0010 001-0015 12a-0010
project.setShotNumbers {"style":"letters"} | HERO 001-0005 001-0007 001-0010 001-0015 12a-0010
shot.add {"film":"$film","scene":"$set","length":1} | HERO 001-0005 001-0007 001-0010 001-0015 12a-0010 5
shot.add {"film":"$film","scene":"$set","length":1} | HERO 001-0005 001-0007 001-0010 001-0015 12a-0010 5 5A
"##;

#[test]
fn each_command_changes_what_it_says_and_nothing_else() {
    let (mut lines, mut before) = (String::new(), after(""));
    let film = *before.films.keys().next().unwrap();
    for line in LINES.trim().lines() {
        let (command, numbers) = line.split_once(" | ").unwrap();
        lines += &format!("{command}\n");
        let project = after(&lines);
        let all: Vec<String> = row(&project, film).into_iter().map(|one| one.1).collect();
        match numbers {
            "nothing" => assert!(project == before, "{command}"),
            _ => assert_eq!(all.join(" "), numbers, "{command}"),
        }
        before = project;
    }
    let gone: Vec<_> = before.films[&film].retired_numbers.iter().collect();
    assert_eq!(gone, ["001-0002", "001-0020"]);
    assert_eq!(before.scenes.values().next().unwrap().number, "005");

    // A copy has all of it, also what only a newer version knows. Without a scene its number
    // counts on from what the first one says.
    let (mut world, mut dice) = (World::new(), Dice(7));
    let id = ShotId::parse(FIRST).unwrap();
    let shot = &mut world.project.shots.get_mut(&id).unwrap().1;
    shot.unknown.insert("newer".into(), true.write());
    for (does_what, scene, number) in [
        (r#"rename "name":"Door""#, true, "001-0015"),
        (r#"setNote "note":"hold\na little""#, false, "001-0012"),
        (r#"setEnabled "enabled":false"#, false, "000-0010"),
    ] {
        does(&mut world, &format!(r#"shot.{does_what},"shot":"{FIRST}""#));
        let shot = &mut world.project.shots.get_mut(&id).unwrap().1;
        shot.scene = shot.scene.filter(|_| scene);
        if number.starts_with("000") {
            shot.number = "Hero".into();
        }
        let shot = shot.clone();
        let new = dice.id("sh");
        does(
            &mut world,
            &format!(r#"shot.duplicate "id":{new},"shot":"{FIRST}""#),
        );
        let (_, copy) = &world.project.shots[&ShotId::parse(new.trim_matches('"')).unwrap()];
        let origin = copy.origin.as_ref().unwrap();
        assert_eq!(
            (origin.shot, origin.at, copy.number.as_str()),
            (id, None, number)
        );
        let mut same = copy.clone();
        (same.id, same.number, same.order) = (id, shot.number.clone(), shot.order.clone());
        same.origin = None;
        assert_eq!(same, shot);
    }
    let first = &world.project.shots[&id].1;
    assert_eq!(
        (&*first.name, &*first.note, first.off),
        ("Door", "hold\na little", true)
    );
}

/// Taking back one step alone can leave shots with the same order.
#[test]
fn between_shots_of_the_same_order_there_is_room_too() {
    let add = r#"shot.add {"film":"$film","scene":"$set","length":1}"#;
    let mut same = after(&format!("{add}\n{add}\n{add}"));
    let (film, scene) = (same.films.keys().next(), same.scenes.keys().next());
    let (film, scene) = (*film.unwrap(), *scene.unwrap());
    for ((_, shot), order) in same.shots.values_mut().zip(["a1", "a5", "a5", "a5", "a6"]) {
        shot.order = Order::parse(order).unwrap();
    }
    let ids: Vec<ShotId> = same.shots.keys().copied().collect();
    let new = ShotId::default();
    let check = |command: &str, moved: ShotId, after: ShotId| {
        let mut world = World::new();
        world.project = same.clone();
        does(&mut world, command);
        let mut expected = ids.clone();
        if moved != after {
            expected.retain(|id| *id != moved);
            let at = expected.iter().position(|id| *id == after).unwrap();
            expected.insert(at + 1, moved);
        }
        let seen = row(&world.project, film).into_iter().map(|(id, _)| id);
        assert_eq!(seen.collect::<Vec<_>>(), expected, "{command}");
    };
    for after in &ids {
        let more = format!(r#""film":"{film}","scene":"{scene}","length":1,"after":"{after}""#);
        check(&format!(r#"shot.add "id":"{new}",{more}"#), new, *after);
        for shot in &ids {
            let command = format!(r#"shot.reorder "shot":"{shot}","after":"{after}""#);
            check(&command, *shot, *after);
        }
    }
}
