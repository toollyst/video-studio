//! What a sound goes along with, and when it is heard then.

use kino_document::{
    FilmId, Order, Project, Row, RowId, SceneId, Shot, ShotId, SoundId, Span, Speed,
};
use kino_evaluate::{FilmFrames, Ring, Shows, scene_of, seen_by, sounds_of};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::tests::World;
use crate::tests::audio::with_sounds;
use crate::tests::cut::{join, split};
use crate::tests::marker::edit;
use crate::tests::random::Dice;

const SECOND: i64 = FLICKS_PER_SECOND;
const FILE: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

fn run(world: &mut World, name: &str, args: &str) {
    let done = world.run(name, args);
    done.unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
}

fn film(project: &Project) -> FilmId {
    *project.films.keys().next().unwrap()
}

fn scene(n: u64) -> SceneId {
    SceneId::new(n, [3; 10])
}

fn shot(n: u64) -> ShotId {
    ShotId::new(n, [0; 10])
}

fn id(n: u64) -> SoundId {
    SoundId::new(n, [5; 10])
}

fn t(seconds: f64) -> i64 {
    (seconds * SECOND as f64).round() as i64
}

/// A film of these shots: which scene, from which second on, how many seconds, and how fast.
fn film_of(shots: &[(u64, f64, f64, Speed)]) -> World {
    let mut world = World::new();
    let project = &mut world.project;
    let (_, usual) = project.shots.values().next().unwrap().clone();
    let old = usual.scene.unwrap();
    for n in 0..2 {
        let mut is = project.scenes[&old].clone();
        is.id = scene(n);
        project.scenes.insert(scene(n), is);
    }
    let film = film(project);
    project.shots.clear();
    let mut order = None;
    for (n, (of, from, long, rate)) in (0..).zip(shots) {
        order = Order::between(order.as_ref(), None);
        let is = Shot {
            id: shot(n),
            order: order.clone().unwrap(),
            number: format!("001-00{}0", n + 1),
            scene: Some(scene(*of)),
            camera: None,
            length: Time::from_flicks(t(*long)),
            time: vec![Span {
                t: Some(Time::from_flicks(t(*from))),
                rate: *rate,
                ..Span::default()
            }],
            skip: Time::default(),
            ..usual.clone()
        };
        project.shots.insert(is.id, (film, is));
    }
    let bus = r#""name":"E","bus":"effects","newBus":"bu_01kdvdna0be008000000000001","newMaster":"bu_01kdvdna0be008000000000002""#;
    let args = format!(r#"{{"id":"tr_01kdvdna0be008000000000001","film":"{film}",{bus}}}"#);
    run(&mut world, "audio.addTrack", &args);
    world
}

/// A sound at the beginning of the film that is so many seconds long.
fn add(world: &mut World, n: u64, long: f64) {
    let film = film(&world.project);
    let sound = id(n);
    let args = format!(
        r#"{{"id":"{sound}","film":"{film}","track":"tr_01kdvdna0be008000000000001","asset":"{FILE}","at":0,"len":{}}}"#,
        t(long)
    );
    run(world, "audio.addClip", &args);
}

/// The same, and it goes along with this.
fn put(world: &mut World, n: u64, to: &str, of: &str, at: f64, long: f64) {
    add(world, n, long);
    let sound = id(n);
    let args = format!(
        r#"{{"clip":"{sound}","to":"{to}","of":"{of}","at":{}}}"#,
        t(at)
    );
    run(world, "audio.setClip", &args);
}

fn rings(project: &Project, n: u64) -> Vec<Ring> {
    let all = sounds_of(project, film(project), false).unwrap();
    let one = all.into_iter().find(|one| one.sound.id == id(n)).unwrap();
    assert_eq!(one.rings.is_empty(), !one.say.is_empty(), "{:?}", one.say);
    one.rings
}

/// When it is heard, in seconds: from when to when, and how much was over by then.
fn heard(project: &Project, n: u64) -> Vec<[f64; 3]> {
    let second = |t: Time| (t.flicks() as f64 / SECOND as f64 * 1000.0).round() / 1000.0;
    let all = rings(project, n).into_iter();
    all.map(|ring| [ring.start, ring.end.unwrap(), ring.late].map(second))
        .collect()
}

const USUAL: Speed = Speed(1, 1);

#[test]
fn what_two_shots_show_one_after_the_other_is_heard_once() {
    // The second one begins a bit earlier in the scene than the first one ends.
    let mut world = film_of(&[
        (0, 0.0, 4.0, USUAL),
        (0, 2.5, 3.0, USUAL),
        (1, 0.0, 2.0, USUAL),
    ]);
    let of = scene(0).to_string();
    put(&mut world, 1, "scene", &of, 3.0, 5.0);
    // It goes on when the scene is over.
    assert_eq!(heard(&world.project, 1), [[3.0, 8.0, 0.0]]);
    let end = |world: &mut World, how: &str| {
        let args = format!(r#"{{"clip":"{}","onShotEnd":"{how}"}}"#, id(1));
        run(world, "audio.setClip", &args);
        heard(&world.project, 1)
    };
    assert_eq!(end(&mut world, "cut"), [[3.0, 7.0, 0.0]]);
    assert!(rings(&world.project, 1)[0].soft[1]);
    // The next one goes on for longer than the sound does.
    assert_eq!(end(&mut world, "next"), [[3.0, 8.0, 0.0]]);
    assert!(!rings(&world.project, 1)[0].soft[1]);
}

#[test]
fn what_shots_far_from_each_other_show_is_heard_twice() {
    let shots = [
        (0, 0.0, 4.0, USUAL),
        (1, 0.0, 1.0, USUAL),
        (0, 2.0, 3.0, USUAL),
        (1, 9.0, 1.0, USUAL),
        (0, 3.5, 1.0, USUAL),
        (0, 20.0, 1.0, USUAL),
    ];
    let mut world = film_of(&shots);
    let of = scene(0).to_string();
    put(&mut world, 1, "scene", &of, 3.0, 1.2);
    // And its end is heard where the scene is only seen from there on.
    let all = [[3.0, 4.2, 0.0], [6.0, 7.2, 0.0], [9.0, 9.7, 0.5]];
    assert_eq!(heard(&world.project, 1), all);
    let soft: Vec<_> = rings(&world.project, 1).iter().map(|is| is.soft).collect();
    assert_eq!(soft, [[false; 2], [false; 2], [true, false]]);
    // A sound that is over all of the scene is heard wherever that is seen.
    put(&mut world, 2, "scene", &of, -10.0, 60.0);
    run(
        &mut world,
        "audio.setClip",
        &format!(r#"{{"clip":"{}","onShotEnd":"cut"}}"#, id(2)),
    );
    let all = [[0.0, 4.0, 10.0], [5.0, 8.0, 12.0], [9.0, 11.0, 13.5]];
    assert_eq!(heard(&world.project, 2), all);
    // No shot shows this.
    put(&mut world, 3, "scene", &of, 30.0, 1.0);
    let all = sounds_of(&world.project, film(&world.project), false).unwrap();
    let say = &all.iter().find(|one| one.sound.id == id(3)).unwrap().say;
    assert_eq!(say[..], ["no shot shows its moment of the scene"]);
}

#[test]
fn a_shot_that_is_slow_or_goes_back_changes_only_when_it_begins() {
    let shots = [
        (0, 0.0, 8.0, Speed(1, 2)),
        (1, 0.0, 1.0, USUAL),
        (0, 5.0, 4.0, Speed(-1, 1)),
    ];
    let mut world = film_of(&shots);
    put(&mut world, 1, "scene", &scene(0).to_string(), 3.0, 1.0);
    assert_eq!(
        heard(&world.project, 1),
        [[6.0, 7.0, 0.0], [11.0, 12.0, 0.0]]
    );
    // One that is in the middle there begins again when its moment is seen.
    put(&mut world, 2, "scene", &scene(0).to_string(), 3.0, 4.0);
    let all = [[6.0, 10.0, 0.0], [10.0, 11.0, 2.0], [11.0, 15.0, 0.0]];
    assert_eq!(heard(&world.project, 2)[..1], all[..1]);
    assert_eq!(heard(&world.project, 2)[1..], all[2..]);
    // Going back to where it begins, the middle of it is not heard before. What began long
    // before all that is seen is.
    let mut back = film_of(&[(1, 0.0, 2.0, USUAL), (0, 5.0, 3.0, Speed(-1, 1))]);
    put(&mut back, 1, "scene", &scene(0).to_string(), 3.0, 4.0);
    assert_eq!(heard(&back.project, 1), [[4.0, 8.0, 0.0]]);
    put(&mut back, 2, "scene", &scene(0).to_string(), -10.0, 60.0);
    assert_eq!(heard(&back.project, 2), [[2.0, 47.0, 15.0]]);
    // Moved in the slow one it is under the hand all the same.
    let args = format!(r#"{{"clip":"{}","t":{}}}"#, id(1), t(5.0));
    run(&mut world, "audio.setClip", &args);
    assert_eq!(heard(&world.project, 1)[0], [5.0, 6.0, 0.0]);
    // Begun later in its file, the rest is heard when it was.
    let args = format!(r#"{{"clip":"{}","start":{}}}"#, id(1), t(0.25));
    run(&mut world, "audio.trimClip", &args);
    assert_eq!(heard(&world.project, 1)[0], [5.25, 6.0, 0.0]);
}

#[test]
fn it_begins_when_it_did_when_it_goes_along_with_something_else() {
    let shots = [
        (0, 1.0, 4.0, USUAL),
        (1, 0.0, 3.0, USUAL),
        (0, 9.0, 2.0, USUAL),
    ];
    let mut world = film_of(&shots);
    let film = film(&world.project);
    let marker = "mk_01kdvdna0be008000000000001";
    let args = format!(
        r#"{{"id":"{marker}","film":"{film}","to":"scene","t":{}}}"#,
        t(1.0)
    );
    run(&mut world, "marker.add", &args);
    let of = scene(0).to_string();
    put(&mut world, 1, "scene", &of, 3.0, 1.0);
    let begin = heard(&world.project, 1);
    assert_eq!(begin, [[2.0, 3.0, 0.0]]);
    let to = |world: &mut World, args: &str| {
        let args = format!(r#"{{"clip":"{}",{args}}}"#, id(1));
        run(world, "audio.setClip", &args);
        heard(&world.project, 1)
    };
    let with_marker = format!(r#""to":"marker","of":"{marker}""#);
    for next in [
        &with_marker,
        r#""to":"shot""#,
        r#""to":"scene""#,
        r#""to":"film""#,
        &with_marker,
    ] {
        assert_eq!(to(&mut world, next), begin, "{next}");
    }
    // It moves with its marker, and stays when that is gone.
    let args = format!(r#"{{"marker":"{marker}","t":{}}}"#, t(1.5));
    run(&mut world, "marker.set", &args);
    assert_eq!(heard(&world.project, 1), [[2.5, 3.5, 0.0]]);
    assert_eq!(
        to(&mut world, &format!(r#""t":{}"#, t(3.0))),
        [[3.0, 4.0, 0.0]]
    );
    run(
        &mut world,
        "marker.delete",
        &format!(r#"{{"marker":"{marker}"}}"#),
    );
    assert_eq!(heard(&world.project, 1), [[3.0, 4.0, 0.0]]);
    // What is heard from its middle on is only that afterwards.
    put(&mut world, 2, "scene", &of, 0.0, 9.5);
    assert_eq!(heard(&world.project, 2), [[0.0, 8.5, 1.0]]);
    run(
        &mut world,
        "audio.setClip",
        &format!(r#"{{"clip":"{}","to":"film"}}"#, id(2)),
    );
    assert_eq!(heard(&world.project, 2), [[0.0, 8.5, 0.0]]);
    let Some((_, Row::Sound(sound))) = world.project.rows.get(&RowId::Sound(id(2))) else {
        panic!()
    };
    assert_eq!(sound.from.flicks(), SECOND);
}

/// A sound that ends with the next shot, or with the one of its marker, is heard for as long as
/// before when these are cut and put together again.
#[test]
fn cuts_change_no_end() {
    let shots = [0.0, 3.0, 6.0, 9.0].map(|from| (0, from, 3.0, USUAL));
    let mut world = film_of(&shots);
    let film = film(&world.project);
    let marker = "mk_01kdvdna0be008000000000001";
    let args = format!(
        r#"{{"id":"{marker}","film":"{film}","to":"shot","t":{}}}"#,
        t(4.0)
    );
    run(&mut world, "marker.add", &args);
    put(&mut world, 1, "shot", &shot(0).to_string(), 1.0, 20.0);
    put(&mut world, 2, "shot", &shot(1).to_string(), 1.0, 20.0);
    put(&mut world, 3, "marker", marker, 0.0, 20.0);
    for (n, end) in [(1, "next"), (2, "next"), (3, "cut")] {
        let args = format!(r#"{{"clip":"{}","onShotEnd":"{end}"}}"#, id(n));
        run(&mut world, "audio.setClip", &args);
    }
    let all = |world: &World| [1, 2, 3].map(|n| heard(&world.project, n)[0]);
    let was = [[1.0, 6.0, 0.0], [4.0, 9.0, 0.0], [4.0, 6.0, 0.0]];
    assert_eq!(all(&world), was);
    split(&mut world, shot(77), t(5.0)).unwrap();
    assert_eq!(all(&world), was);
    run(&mut world, "history.undo", "{}");
    join(&mut world, shot(1), shot(2)).unwrap();
    assert_eq!(all(&world), was);
}

#[test]
fn the_sounds_of_a_shot_that_goes_away() {
    let mut world = film_of(&[(0, 0.0, 3.0, USUAL); 3]);
    put(&mut world, 1, "shot", &shot(1).to_string(), 1.0, 9.0);
    run(
        &mut world,
        "audio.setClip",
        &format!(r#"{{"clip":"{}","onShotEnd":"cut"}}"#, id(1)),
    );
    let before = world.project.to_files();
    let delete = |world: &mut World, n: u64, how: &str| {
        let args = format!(r#"{{"shot":"{}"{how}}}"#, shot(n));
        world.run("shot.delete", &args).map(|_| ())
    };
    // It waits for another place, and is back when the shot is.
    delete(&mut world, 1, "").unwrap();
    assert!(rings(&world.project, 1).is_empty());
    run(&mut world, "history.undo", "{}");
    assert!(world.project.to_files() == before);
    assert_eq!(heard(&world.project, 1), [[4.0, 6.0, 0.0]]);
    delete(&mut world, 1, r#","sounds":"before""#).unwrap();
    assert_eq!(heard(&world.project, 1), [[4.0, 6.0, 0.0]]);
    run(&mut world, "history.undo", "{}");
    delete(&mut world, 1, r#","sounds":"delete""#).unwrap();
    assert!(!world.project.rows.contains_key(&RowId::Sound(id(1))));
    run(&mut world, "history.undo", "{}");
    delete(&mut world, 0, r#","sounds":"before""#).unwrap_err();
    assert!(world.project.to_files() == before);
}

/// Every sound of a scene begins where its moment is seen, whatever happened to the shots, and
/// wherever that is seen it is heard.
#[test]
fn one_that_lost_its_place_goes_along_with_what_is_there_now() {
    for (to, of) in [
        ("shot", shot(1).to_string()),
        ("scene", scene(1).to_string()),
    ] {
        let mut world = film_of(&[(0, 0.0, 2.0, USUAL), (1, 0.0, 3.0, USUAL)]);
        put(&mut world, 1, to, &of, 1.0, 1.0);
        assert_eq!(heard(&world.project, 1), [[3.0, 4.0, 0.0]]);
        run(
            &mut world,
            "shot.delete",
            &format!(r#"{{"shot":"{}"}}"#, shot(1)),
        );
        assert!(heard(&world.project, 1).is_empty());
        let args = format!(r#"{{"clip":"{}","to":"{to}","t":{}}}"#, id(1), t(0.5));
        run(&mut world, "audio.setClip", &args);
        assert_eq!(heard(&world.project, 1), [[0.5, 1.5, 0.0]], "{to}");
    }
}

#[test]
fn it_stays_at_its_picture_whatever_happens_to_the_shots() {
    let mut dice = Dice(91);
    let mut seen = [0; 4];
    for round in 0..8 {
        let rate = [[24, 1], [30000, 1001], [60, 1]][round % 3];
        let mut world = with_sounds(&mut dice, rate, 6, 0);
        // Two scenes, one shot after the other.
        let two = world.project.scenes.values().next().unwrap().clone();
        world.project.scenes.insert(
            scene(9),
            kino_document::Scene {
                id: scene(9),
                ..two
            },
        );
        for (n, (_, shot)) in world.project.shots.values_mut().enumerate() {
            if n % 3 == 2 {
                (shot.scene, shot.camera) = (Some(scene(9)), None);
            }
        }
        let track = world.project.films.values().next().unwrap().audio.tracks[0].id;
        let film = film(&world.project);
        let whole = FilmFrames::of(&world.project, film)
            .unwrap()
            .length
            .flicks();
        let mut wanted = Vec::new();
        for n in 0..12 {
            let sound = id(n);
            let at = dice.below(whole as usize) as i64;
            let len = SECOND / 1000 + dice.below(SECOND as usize / 2) as i64;
            let args = format!(
                r#"{{"id":"{sound}","film":"{film}","track":"{track}","asset":"{FILE}","at":{at},"len":{len}}}"#
            );
            run(&mut world, "audio.addClip", &args);
            let to = ["shot", "scene", "marker", "film"][n as usize % 4];
            let mut of = String::new();
            if to == "marker" {
                let marker = kino_document::MarkerId::new(n, [7; 10]);
                let args = format!(r#"{{"id":"{marker}","film":"{film}","to":"scene","t":{at}}}"#);
                run(&mut world, "marker.add", &args);
                of = format!(r#","of":"{marker}""#);
            }
            let args = format!(r#"{{"clip":"{sound}","to":"{to}"{of}}}"#);
            run(&mut world, "audio.setClip", &args);
            let ring = rings(&world.project, n)
                .into_iter()
                .find(|ring| ring.start.flicks() == at);
            let frames = FilmFrames::of(&world.project, film).unwrap();
            // Where the scene stands still its moment is seen before that too.
            assert!(
                ring.is_some() || matches!(to, "scene" | "marker"),
                "{to} {at}"
            );
            let picture = |shot| seen_by(&world.project, &frames, shot, Time::from_flicks(at));
            let shot = frames
                .at(frames.rate.frame_at(Time::from_flicks(at)))
                .unwrap()
                .0
                .shot;
            wanted.push((to, picture(shot).unwrap(), at, len));
        }
        for new in 0..500 {
            edit(&mut world, &mut dice, new);
            let project = &world.project;
            let frames = FilmFrames::of(project, film).unwrap();
            let all = sounds_of(project, film, false).unwrap();
            for one in all {
                let n = (0..12).find(|n| id(*n) == one.sound.id).unwrap();
                let (to, picture, at, len) = wanted[n as usize];
                if to == "film" {
                    assert_eq!(one.start().map(Time::flicks), Some(at));
                    continue;
                }
                let says = |ring: &Ring| {
                    seen_by(project, &frames, ring.shot.unwrap(), ring.start).unwrap()
                };
                if to == "shot" {
                    // A shot without the picture, because that was cut off, shows another there.
                    let inside = one.rings.first().filter(|ring| {
                        let is = frames.shots.iter().find(|is| Some(is.shot) == ring.shot);
                        let is = is.unwrap();
                        let k = frames.rate.frame_at(ring.start);
                        (is.first..is.first + is.frames).contains(&k)
                    });
                    if let Some(ring) = inside {
                        assert_eq!(says(ring), picture, "round {round}, edit {new}, {n}");
                        seen[0] += 1;
                    }
                    continue;
                }
                for ring in &one.rings {
                    let late = says(ring).flicks() - picture.flicks();
                    assert!(
                        (late - ring.late.flicks()).abs() <= 1,
                        "{n} {ring:?} {late}"
                    );
                    assert!(ring.late.flicks() < len);
                    seen[1 + usize::from(late > 1)] += 1;
                }
                // The other way around: wherever that is seen something of it is heard.
                let root = project.root(&one.sound.anchor).unwrap();
                let its = SceneId::parse(root.of.as_deref().unwrap()).unwrap();
                for shown in Shows::of(project, &frames, its).at(picture) {
                    let is_heard = one.rings.iter().any(|ring| {
                        let ends = ring.end.unwrap().max(ring.start);
                        (ring.start..=ends).contains(&shown.from)
                    });
                    assert!(is_heard, "round {round}, edit {new}, {n}: {shown:?}");
                    seen[3] += 1;
                }
                let shows = |ring: &Ring| {
                    let (_, shot) = &project.shots[&ring.shot.unwrap()];
                    scene_of(project, shot) == Some(its)
                };
                assert!(one.rings.iter().all(shows));
            }
        }
    }
    assert!(seen.iter().all(|count| *count > 500), "{seen:?}");
}

#[test]
fn a_shot_that_gets_shorter_takes_its_sounds_along() {
    let mut world = film_of(&[(0, 0.0, 3.0, USUAL); 8]);
    for n in 0..60 {
        let of = shot(n % 8).to_string();
        put(&mut world, n, "shot", &of, n as f64 / 7.0 - 1.0, 0.7);
    }
    add(&mut world, 99, 24.0);
    let after = |project: &Project| -> Vec<i64> {
        let frames = FilmFrames::of(project, film(project)).unwrap();
        let first = |n: u64| {
            let is = frames
                .shots
                .iter()
                .find(|is| is.shot == shot(n % 8))
                .unwrap();
            frames.rate.start_of(is.first).flicks()
        };
        let start = |n| rings(project, n)[0].start.flicks();
        (0..60).map(|n| start(n) - first(n)).collect()
    };
    let (was, music) = (after(&world.project), rings(&world.project, 99));
    let args = format!(r#"{{"shot":"{}","edge":"end","by":{}}}"#, shot(4), t(-1.0));
    run(&mut world, "shot.trim", &args);
    assert_eq!(after(&world.project), was);
    assert_eq!(rings(&world.project, 99), music);
}
