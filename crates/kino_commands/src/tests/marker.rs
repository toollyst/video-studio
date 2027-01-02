//! A marker stays at its moment, whatever happens around it.

use kino_document::{FilmId, MarkerId, Project, ShotId};
use kino_evaluate::{Anchors, FilmFrames, Found, scene_time, seen_at};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::envelope::Code;
use crate::tests::World;
use crate::tests::cut::{any_film, join, split};
use crate::tests::random::Dice;

const SECOND: i64 = FLICKS_PER_SECOND;

fn run(world: &mut World, name: &str, args: &str) {
    let done = world.run(name, args);
    done.unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
}

fn film(project: &Project) -> FilmId {
    *project.films.keys().next().unwrap()
}

fn id(n: u64) -> MarkerId {
    MarkerId::new(n, [7; 10])
}

fn add(world: &mut World, n: u64, more: &str) {
    let film = film(&world.project);
    let args = format!(
        r#"{{"id":"{}","film":"{film}","name":"M{n}",{more}}}"#,
        id(n)
    );
    run(world, "marker.add", &args);
}

fn found(project: &Project, n: u64) -> Found {
    let film = film(project);
    let frames = FilmFrames::of(project, film).unwrap();
    Anchors::of(project, film, &frames).marker(id(n)).unwrap()
}

fn t(flicks: i64) -> Time {
    Time::from_flicks(flicks)
}

/// Which moment of its scene is seen where a marker on a shot is, if it is seen.
fn pictured(project: &Project, n: u64) -> Option<i64> {
    let found = found(project, n);
    let (shot, at) = (found.shot?, *found.film.first()?);
    let frames = FilmFrames::of(project, film(project)).unwrap();
    let is = frames.shots.iter().find(|is| is.shot == shot).unwrap();
    let in_shot = at.flicks() - frames.rate.start_of(is.first).flicks();
    Some(scene_time(&project.shots[&shot].1, t(in_shot)).flicks())
}

/// Something that somebody does to the shots. It may be refused.
pub(super) fn edit(world: &mut World, dice: &mut Dice, new: u64) {
    let film = film(&world.project);
    let frames = FilmFrames::of(&world.project, film).unwrap();
    let mut row: Vec<_> = world.project.shots.values().map(|(_, shot)| shot).collect();
    row.sort_by(|a, b| a.order.cmp(&b.order));
    let row: Vec<ShotId> = row.iter().map(|shot| shot.id).collect();
    let at = dice.below(row.len());
    let shot = row[at];
    let next = row.get(at + 1).copied().unwrap_or(shot);
    let by = (dice.below(9) as i64 - 4) * SECOND / 24;
    let _ = match dice.below(10) {
        0..=2 => {
            let edge = ["start", "end"][dice.below(2)];
            let args = format!(r#"{{"shot":"{shot}","edge":"{edge}","by":{by}}}"#);
            world.run("shot.trim", &args)
        }
        3 => {
            let args = format!(r#"{{"front":"{shot}","back":"{next}","by":{by}}}"#);
            world.run("shot.roll", &args)
        }
        4 | 5 => {
            let all = frames.length.flicks().max(1) as usize;
            split(
                world,
                ShotId::new(1000 + new, [0; 10]),
                dice.below(all) as i64,
            )
        }
        6 => join(world, shot, next),
        7 => {
            let after = dice.pick(&row).filter(|after| *after != shot);
            let after = after.map_or("null".into(), |after| format!("\"{after}\""));
            let args = format!(r#"{{"shot":"{shot}","after":{after}}}"#);
            world.run("shot.reorder", &args)
        }
        8 => {
            let args = format!(r#"{{"shot":"{shot}","on":{}}}"#, dice.below(3) > 0);
            world.run("shot.setEnabled", &args)
        }
        _ if row.len() > 3 => world.run("shot.delete", &format!(r#"{{"shot":"{shot}"}}"#)),
        _ => return,
    };
}

#[test]
fn it_stays_at_its_picture_whatever_happens_to_the_shots() {
    let mut dice = Dice(90);
    let mut seen = [0; 3];
    for round in 0..12 {
        let rate = [[24, 1], [30000, 1001], [60, 1]][round % 3];
        let mut world = any_film(&mut dice, &World::new().project, rate, 6);
        let mut pictures = Vec::new();
        let whole = |world: &World| {
            let frames = FilmFrames::of(&world.project, film(&world.project)).unwrap();
            frames.length.flicks()
        };
        let long = whole(&world);
        for n in 0..12 {
            let to = ["shot", "scene", "film"][n as usize % 3];
            let at = dice.below(long as usize) as i64;
            add(&mut world, n, &format!(r#""to":"{to}","t":{at}"#));
            let found = found(&world.project, n);
            // A scene that runs slowly is at the same moment for a while.
            let frames = FilmFrames::of(&world.project, film(&world.project)).unwrap();
            let is = seen_at(&world.project, &frames, t(at)).unwrap().2;
            let there = found
                .scene
                .map_or(found.film.contains(&t(at)), |(_, t)| t == is);
            assert!(there, "{to} {at} {found:?}");
            pictures.push((to, pictured(&world.project, n), at, found.scene));
        }
        // One that goes along with each of the others.
        for n in 0..12 {
            add(
                &mut world,
                100 + n,
                &format!(r#""to":"marker","of":"{}","at":70560"#, id(n)),
            );
        }
        for new in 0..500 {
            edit(&mut world, &mut dice, new);
            for n in 0..12 {
                let is = found(&world.project, n);
                let (to, picture, at, scene) = pictures[n as usize];
                match to {
                    // One that was cut off comes back with its picture.
                    "shot" => {
                        if let Some(now) = pictured(&world.project, n) {
                            assert_eq!(Some(now), picture, "round {round}, edit {new}, {n}");
                            seen[0] += 1;
                        }
                    }
                    "film" => assert_eq!(is.film, [t(at)]),
                    _ => {
                        assert_eq!(is.scene, scene);
                        seen[1] += usize::from(!is.film.is_empty());
                    }
                }
                let other = found(&world.project, 100 + n);
                assert_eq!(is.lost, other.lost);
                if let (Some((_, a)), Some((_, b))) = (is.scene, other.scene) {
                    assert_eq!(b.flicks() - a.flicks(), 70560);
                }
                seen[2] += usize::from(is.lost);
            }
        }
    }
    assert!(seen.iter().all(|count| *count > 500), "{seen:?}");
}

#[test]
fn one_whose_shot_is_gone_waits_for_it() {
    let mut world = World::new();
    let shot = *world.project.shots.keys().next().unwrap();
    add(&mut world, 1, r#""to":"shot","t":705600000"#);
    let before = world.project.to_files();
    assert_eq!(found(&world.project, 1).film, [t(SECOND)]);
    run(
        &mut world,
        "shot.delete",
        &format!(r#"{{"shot":"{shot}"}}"#),
    );
    let is = found(&world.project, 1);
    assert!(is.lost && is.film.is_empty(), "{is:?}");
    assert!(is.say.unwrap().contains("not there any more"));
    // It can go along with something else then.
    let marker = id(1);
    let why = world.run(
        "marker.set",
        &format!(r#"{{"marker":"{marker}","to":"film"}}"#),
    );
    assert_eq!(why.unwrap_err().code, Code::BadValue);
    let args = format!(r#"{{"marker":"{marker}","to":"film","t":70560}}"#);
    run(&mut world, "marker.set", &args);
    assert_eq!(found(&world.project, 1).film, [t(70560)]);
    for _ in 0..2 {
        run(&mut world, "history.undo", "{}");
    }
    assert!(world.project.to_files() == before);
}

#[test]
fn it_stays_at_its_moment_when_it_goes_along_with_something_else() {
    let mut dice = Dice(5);
    for _ in 0..40 {
        let mut world = any_film(&mut dice, &World::new().project, [24, 1], 5);
        let frames = FilmFrames::of(&world.project, film(&world.project)).unwrap();
        let at = t(dice.below(frames.length.flicks() as usize) as i64);
        add(&mut world, 1, &format!(r#""t":{}"#, at.flicks()));
        add(
            &mut world,
            2,
            &format!(r#""to":"scene","t":{}"#, at.flicks() / 2),
        );
        for _ in 0..8 {
            let to = ["film", "shot", "scene"][dice.below(3)];
            run(
                &mut world,
                "marker.set",
                &format!(r#"{{"marker":"{}","to":"{to}"}}"#, id(1)),
            );
            let is = found(&world.project, 1).film;
            // A shot that runs back shows the same moment once more.
            let near = |is: &Time| is.flicks().abs_diff(at.flicks()) <= 8;
            assert!(to == "scene" || is.iter().any(near), "{to} {at:?} {is:?}");
            if to == "scene" && !is.first().is_some_and(near) {
                break;
            }
        }
    }
}

#[test]
fn no_way_leads_back_to_where_it_began() {
    let mut world = World::new();
    add(&mut world, 0, r#""t":0"#);
    for n in 1..101 {
        add(
            &mut world,
            n,
            &format!(r#""to":"marker","of":"{}","at":1"#, id(n - 1)),
        );
    }
    assert_eq!(found(&world.project, 100).film, [t(100)]);
    let before = world.project.to_files();
    for n in 0..101 {
        for (n, of) in [(0, n), (n / 2, n)] {
            let args = format!(
                r#"{{"marker":"{}","to":"marker","of":"{}","at":0}}"#,
                id(n),
                id(of)
            );
            let why = world.run("marker.set", &args).unwrap_err();
            assert_eq!(why.code, Code::AnchorCycle, "{why:?}");
        }
    }
    assert!(world.project.to_files() == before);
}

/// The points of the box, and with a key for each second a value of the ball.
fn moving() -> (World, [String; 2]) {
    let mut world = World::new();
    let [moves, ball] = ["Box", "Ball"].map(|name| world.called(name));
    for (n, v) in [(1, "1"), (2, "2"), (3, "0.5")] {
        let args = format!(
            r#"{{"of":"{ball}","field":"body.params.radius","t":{},"v":{v},"take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001"}}"#,
            n * SECOND
        );
        run(&mut world, "motion.setValueKey", &args);
    }
    (world, [moves.to_string(), ball.to_string()])
}

fn moments(world: &World) -> Vec<(i64, Option<i64>)> {
    let motions = world.project.motions.values();
    let all = motions.flat_map(|motion| motion.bound());
    let all = all.map(|one| {
        let base = world.project.marker_in_scene(id(1));
        let there = base.map(|(_, base)| base.flicks() + one.anchor.offset.flicks());
        (one.t.flicks(), there)
    });
    all.collect()
}

#[test]
fn points_and_keys_go_along_with_a_marker_of_their_scene() {
    let (mut world, [moves, ball]) = moving();
    let points = world.project.motions.values().flat_map(|motion| {
        let layer = &motion.takes[0].layers[0];
        let path = layer.position.iter().filter_map(|is| is.path.as_ref());
        path.flat_map(|path| path.points.iter().map(|point| point.id.to_string()))
    });
    let points: Vec<_> = points.collect();
    add(&mut world, 1, &format!(r#""t":{SECOND}"#));
    let some = format!(
        r#"{{"of":"{moves}","points":["{}"],"marker":"{}"}}"#,
        points[1],
        id(1)
    );
    let why = world.run("motion.goWith", &some).unwrap_err();
    assert!(
        why.say.contains("only a marker of its own scene"),
        "{why:?}"
    );
    let to = |to: &str| format!(r#"{{"marker":"{}",{to}}}"#, id(1));
    run(&mut world, "marker.set", &to(r#""to":"scene""#));
    let still = moments(&world);
    assert!(still.is_empty());
    run(&mut world, "motion.goWith", &some);
    let keys = format!(
        r#"{{"of":"{ball}","keys":[{{"field":"body.params.radius","at":[{SECOND},{},{}]}}],"marker":"{}"}}"#,
        2 * SECOND,
        3 * SECOND,
        id(1)
    );
    run(&mut world, "motion.goWith", &keys);
    let was = moments(&world);
    assert_eq!(was.len(), 4);
    assert!(was.iter().all(|(t, there)| Some(*t) == *there));
    // All of them by as much, and back.
    let by = SECOND * 13 / 10;
    let before = world.project.to_files();
    run(
        &mut world,
        "marker.set",
        &to(&format!(r#""at":{}"#, SECOND + by)),
    );
    let now = moments(&world);
    for (was, now) in was.iter().zip(&now) {
        assert_eq!((now.0 - was.0, now.1), (by, Some(now.0)));
    }
    // What a hand moves is that much further away from the marker from then on.
    let args = format!(
        r#"{{"of":"{ball}","keys":[{{"field":"body.params.radius","at":[{}]}}],"by":-70560000}}"#,
        2 * SECOND + by
    );
    run(&mut world, "motion.moveKeys", &args);
    assert!(moments(&world).iter().all(|(t, there)| Some(*t) == *there));
    run(&mut world, "history.undo", "{}");
    run(&mut world, "history.undo", "{}");
    assert!(world.project.to_files() == before);
    // Who makes one of them with others hears that the marker is in another scene then.
    _ = world.history.take_left();
    let group = format!(r#"{{"placements":["{moves}"],"name":"One"{}}}"#, {
        let id = |kind: &str| format!("{kind}_00000000000000000000000077");
        format!(
            r#","id":"{}","inside":"{}","placement":"{}""#,
            id("en"),
            id("sc"),
            id("pl")
        )
    });
    run(&mut world, "entity.groupFrom", &group);
    let left = world.history.take_left();
    assert!(
        left.iter()
            .any(|one| one.placement.to_string() == moves && one.what == "marker"),
        "{left:?}"
    );
    assert_eq!(moments(&world).len(), 3);
    run(&mut world, "history.undo", "{}");
    assert!(world.project.to_files() == before);
    // None of them goes past one that stays.
    let why = world.run("marker.set", &to(&format!(r#""at":{}"#, 90 * SECOND)));
    assert_eq!(why.unwrap_err().code, Code::TimeOrder);
    assert!(world.project.to_files() == before);
    // Or all of them as far as they can, which is the same from wherever it was pulled.
    let far = |at: i64| format!(r#"{},"nearest":true"#, format_args!(r#""at":{at}"#));
    run(&mut world, "marker.set", &to(&far(90 * SECOND)));
    let once = moments(&world);
    assert!(once[0].0 > now[0].0 && once.iter().all(|(t, there)| Some(*t) == *there));
    run(&mut world, "marker.set", &to(&far(80 * SECOND)));
    let again = moments(&world);
    assert!((again[0].0 - once[0].0).abs() <= SECOND / 1000);
    run(&mut world, "history.undo", "{}");
    run(&mut world, "history.undo", "{}");
    assert!(world.project.to_files() == before);
    // Another clock.
    let clock = format!(r#"{{"placement":"{ball}","rate":[2,1],"shift":{SECOND}}}"#);
    run(&mut world, "clock.set", &clock);
    run(
        &mut world,
        "marker.set",
        &to(&format!(r#""at":{}"#, 2 * SECOND)),
    );
    let motion = world
        .project
        .motions
        .values()
        .flat_map(|motion| motion.bound());
    let own: Vec<_> = motion.map(|one| one.t.flicks()).collect();
    assert!(
        own.contains(&(3 * SECOND)) && own.contains(&(5 * SECOND)),
        "{own:?}"
    );
    // A marker that is gone holds nothing, and one that leaves the scene lets go.
    run(&mut world, "marker.set", &to(r#""to":"film","t":0"#));
    assert!(moments(&world).is_empty());
    assert_eq!(world.history.take_left().len(), 2);
    run(&mut world, "history.undo", "{}");
    run(
        &mut world,
        "marker.delete",
        &format!(r#"{{"marker":"{}"}}"#, id(1)),
    );
    let after: Vec<_> = world
        .project
        .motions
        .values()
        .flat_map(|motion| motion.bound())
        .collect();
    assert_eq!(
        after.iter().map(|one| one.t.flicks()).collect::<Vec<_>>(),
        own
    );
    run(&mut world, "history.undo", "{}");
    let none = keys.replace(&format!(r#""{}""#, id(1)), "null").replace(
        &format!("[{SECOND},{},{}]", 2 * SECOND, 3 * SECOND),
        &format!("[{}]", 3 * SECOND),
    );
    run(&mut world, "motion.goWith", &none);
    assert_eq!(moments(&world).len(), 3);
}

/// Two films show one scene: what a hand does in one of them is about that one.
#[test]
fn a_moment_is_one_of_the_film_that_somebody_says() {
    let mut world = World::new();
    add(&mut world, 1, &format!(r#""t":{SECOND},"to":"scene""#));
    let own = film(&world.project);
    let at = found(&world.project, 1).scene.unwrap();
    let other = FilmId::new(77, [7; 10]);
    let mut again = world.project.films[&own].clone();
    again.id = other;
    world.project.films.insert(other, again);
    // It shows the scene from the beginning on, after three seconds of it.
    let shot = world.project.shots.values().next().unwrap().1.clone();
    for n in 0..2 {
        let mut is = shot.clone();
        is.id = ShotId::new(700 + n, [7; 10]);
        is.time = Vec::new();
        is.length = t([3, 6][n as usize] * SECOND);
        is.order = kino_document::Order::between(None, None).unwrap();
        if n == 1 {
            is.order = kino_document::Order::between(Some(&is.order), None).unwrap();
        }
        world.project.shots.insert(is.id, (other, is));
    }
    let to = |more: &str| format!(r#"{{"marker":"{}","film":"{other}",{more}}}"#, id(1));
    run(
        &mut world,
        "marker.set",
        &to(&format!(r#""t":{}"#, 5 * SECOND)),
    );
    let now = found(&world.project, 1).scene.unwrap();
    assert_eq!(now, (at.0, t(2 * SECOND)));
    let why = world.run("marker.set", &to(r#""to":"film","t":0"#));
    assert!(why.unwrap_err().say.contains("another film"));
}
