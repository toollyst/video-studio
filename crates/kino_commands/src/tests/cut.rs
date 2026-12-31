//! Shots that are cut in two look the same, and put together again they are what they were.

use std::collections::BTreeMap;
use std::thread;

use kino_document::{ChangeId, Field, Order, Override, Place, Project, Shot, ShotId, Span, Speed};
use kino_evaluate::{FilmFrames, FilmMoment, evaluate_film, scene_time};
use kino_math::{FLICKS_PER_SECOND, FrameRate, Time};

use crate::tests::World;
use crate::tests::random::Dice;
use crate::tests::shot::row;
use crate::{Code, History, Refusal};

const FRAME: i64 = FLICKS_PER_SECOND / 24;

fn time(flicks: i64) -> Time {
    Time::from_flicks(flicks)
}

/// Fast, slow, backwards, standing, and changing from one to the other, also up to the end of
/// the shot without saying so.
fn any_map(dice: &mut Dice, length: i64) -> Vec<Span> {
    const SPEEDS: [(i32, u32); 6] = [(1, 1), (33, 100), (0, 1), (-1, 1), (1, 7), (2, 1)];
    let mut u = 0;
    let spans = (0..=dice.below(3)).map(|at| {
        let mut speed = || {
            let (above, below) = SPEEDS[dice.below(6)];
            Speed(above, below)
        };
        let (rate, to) = (speed(), speed());
        let mut some =
            |flicks: usize| (dice.below(2) == 0).then(|| time(dice.below(flicks) as i64));
        let t = if at == 0 {
            Some(Time::default())
        } else {
            some(1 << 34)
        };
        let (len, changes) = (some(length as usize), some(1).is_some());
        let span = Span {
            u: time(u),
            len: len.filter(|_| changes),
            rate,
            to: changes.then_some(to),
            t,
            ..Span::default()
        };
        u += 1 + dice.below(length as usize) as i64;
        span
    });
    spans.collect()
}

/// The film of the two shots with others in it, and this frame rate.
pub fn any_film(dice: &mut Dice, like: &Project, rate: [u32; 2], shots: usize) -> World {
    let mut project = like.clone();
    let film = project.films.values_mut().next().unwrap();
    film.fps = rate;
    let film = film.id;
    let (_, usual) = project.shots.values().next().unwrap().clone();
    project.shots.clear();
    let mut order = None;
    let frames = FrameRate::new(rate[0], rate[1]).unwrap();
    for at in 0..shots {
        let length = frames.start_of(8 + dice.below(3) as i64);
        order = Order::between(order.as_ref(), None);
        let mut shot = Shot {
            id: ShotId::new(at as u64, [0; 10]),
            order: order.clone().unwrap(),
            number: format!("001-00{}0", at + 1),
            length,
            time: any_map(dice, length.flicks()),
            skip: time([0, 7, FRAME * 5, FRAME * -5][dice.below(4)]),
            ..usual.clone()
        };
        shot.unknown.insert("newer".into(), true.write());
        project.shots.insert(shot.id, (film, shot));
    }
    let history = History::default();
    World { project, history }
}

pub fn split(world: &mut World, new: ShotId, t: i64) -> Result<Vec<Place>, Refusal> {
    let film = world.project.films.keys().next().unwrap();
    let args = format!(r#"{{"id":"{new}","film":"{film}","t":{t}}}"#);
    world.run("shot.split", &args)
}

pub fn join(world: &mut World, front: ShotId, back: ShotId) -> Result<Vec<Place>, Refusal> {
    let args = format!(r#"{{"front":"{front}","back":"{back}"}}"#);
    world.run("shot.join", &args)
}

/// What is seen in every frame of the film, and at which moment of the scene.
fn pictures(project: &Project) -> Vec<FilmMoment> {
    let film = *project.films.keys().next().unwrap();
    let frames = FilmFrames::of(project, film).unwrap();
    let all = (0..frames.frames).map(|n| evaluate_film(project, &frames, n, 0.0).unwrap());
    let all = all.map(|is| FilmMoment {
        shot: ShotId::default(),
        k: 0,
        ..is
    });
    all.collect()
}

#[test]
fn a_cut_changes_no_picture_and_taking_it_away_leaves_no_trace() {
    let parts = (0..4).map(|part| thread::spawn(move || cut_and_join(2500, Dice(part))));
    let parts: Vec<_> = parts.collect();
    parts.into_iter().for_each(|part| part.join().unwrap());
}

fn cut_and_join(films: usize, mut dice: Dice) {
    let mut like = World::new().project;
    let keep = *like.placements.keys().nth(1).unwrap();
    let mut few = like.placements.clone();
    few.retain(|id, (_, placement)| {
        *id == keep || like.entities[&placement.entity].kind() == "camera"
    });
    like.placements = few;
    // A straight way is enough to see at which moment it is.
    let motion = &mut like.motions.values_mut().next().unwrap();
    let path = motion.takes[0].layers[0].position.as_mut().unwrap();
    path.path.as_mut().unwrap().points.truncate(2);
    let film = *like.films.keys().next().unwrap();
    for number in 0..films {
        let rate = [[24, 1], [30000, 1001], [60, 1]][number % 3];
        let shots = 1 + dice.below(4);
        let mut world = any_film(&mut dice, &like, rate, shots);
        let (begin, before) = (world.project.clone(), pictures(&world.project));
        let mut whole: BTreeMap<ShotId, ShotId> = begin.shots.keys().map(|id| (*id, *id)).collect();
        for _ in 0..=dice.below(3) {
            let frames = FilmFrames::of(&world.project, film).unwrap();
            let n = dice.below(before.len()) as i64;
            let (shot, k) = frames.at(n).unwrap();
            let (of, new) = (whole[&shot.shot], ShotId::new(dice.next(), [7; 10]));
            split(&mut world, new, frames.rate.start_of(n).flicks()).unwrap();
            if k > 0 {
                whole.insert(new, of);
            }
        }
        assert_eq!(world.project.shots.len(), whole.len());
        assert!(pictures(&world.project) == before, "{number}: {begin:?}");

        while world.project.shots.len() > begin.shots.len() {
            let row = row(&world.project, film);
            let two = row.windows(2).map(|two| (two[0].0, two[1].0));
            let two: Vec<_> = two.filter(|(a, b)| whole[a] == whole[b]).collect();
            let (front, back) = dice.pick(&two).unwrap();
            join(&mut world, front, back).unwrap();
        }
        // Only that some numbers are used up is still there.
        let end = world.project.clone();
        let film = world.project.films.get_mut(&film).unwrap();
        let gone = &mut film.retired_numbers;
        assert_eq!(gone.len(), world.history.done().len() / 2);
        gone.clear();
        assert!(world.project == begin, "{number}: {begin:?}");
        world.project = end.clone();
        let steps = world.steps().0;
        for (way, there) in [("history.undo", &begin), ("history.redo", &end)] {
            (0..steps).for_each(|_| drop(world.run(way, "{}").unwrap()));
            assert!(world.project == *there, "{number} {way}");
        }
        if number % 10 == 0 {
            (0..steps).for_each(|_| drop(world.run("history.undo", "{}").unwrap()));
            assert!(world.project.to_files() == begin.to_files(), "{number}");
        }
    }
}

/// Two shots, of which one goes on where the other ends, but not by the same map.
#[test]
fn shots_that_meet_become_one() {
    let (like, mut dice) = (World::new().project, Dice(2));
    let plain = |rate: (i32, u32)| Span {
        t: Some(Time::default()),
        rate: Speed(rate.0, rate.1),
        ..Span::default()
    };
    let (mut done, mut refused) = (0, 0);
    for number in 0..1600 {
        let mut world = any_film(&mut dice, &like, [24, 1], 2);
        let mut two = world.project.shots.values_mut();
        let [a, b] = [two.next().unwrap(), two.next().unwrap()].map(|(_, shot)| shot);
        let speeds = [(1, 1), (1, 1), (0, 1), (33, 100)];
        if number % 4 < 3 {
            a.time = vec![plain(speeds[number % 4])];
            b.time = vec![plain(speeds[(number + number / 4) % 4])];
        } else {
            // Nothing in the row says a moment of its own, so that all of it can be moved.
            b.time.iter_mut().skip(1).for_each(|span| span.t = None);
        }
        let from = scene_time(a, a.length).flicks() - scene_time(b, Time::default()).flicks();
        b.time[0].t = Some(time(from));
        let (front, back, first) = (a.id, b.id, a.length.flicks() / FRAME);
        // One that begins before its map keeps the piece with which that map begins.
        let once = number % 4 < 3 && a.time[0].rate == b.time[0].rate && b.skip >= Time::default();
        let before = (world.project.clone(), pictures(&world.project));
        if let Err(refusal) = join(&mut world, front, back) {
            assert_eq!(refusal.code, Code::NotContinuous);
            let why = "the speed of shot 001-0020 is changing where it begins";
            assert!(refusal.say == why && number % 4 == 3, "{refusal:?}");
            assert!(world.project == before.0);
            refused += 1;
            continue;
        }
        let after = pictures(&world.project);
        assert_eq!(after.len(), before.1.len());
        for (n, (is, was)) in after.iter().zip(&before.1).enumerate() {
            let most = if (n as i64) < first { 0 } else { 2 };
            let far = is.t.flicks().abs_diff(was.t.flicks());
            assert!(far <= most, "{number}, frame {n}: {far}");
        }
        let (_, joined) = &world.project.shots[&front];
        assert!(!once || joined.time.len() == 1, "{joined:?}");
        done += 1;
    }
    assert!(done > 1200 && refused > 50, "{done} {refused}");
}

/// A command on the two shots, and what the film is then: the number of each shot, its camera,
/// how many frames it has and how many it leaves out. Or why it is not done.
const LINES: &str = "
split 0 | nothing
split 60 | nothing
split 1 | 001-0010 a 1+0, 001-0015 a 59+1, 001-0020 b 36+0
split 24 | 001-0010 a 24+0, 001-0015 a 36+24, 001-0020 b 36+0
split 59 | 001-0010 a 59+0, 001-0015 a 1+59, 001-0020 b 36+0
split 95 | 001-0010 a 60+0, 001-0020 b 35+0, 001-0030 b 1+35
split -1 | outOfRange
split 96 | outOfRange
cutTo 0 a | nothing
cutTo 24 a | nothing
cutTo 59 a | nothing
cutTo 0 b | 001-0010 b 60+0, 001-0020 b 36+0
cutTo 60 a | 001-0010 a 60+0, 001-0020 a 36+0
cutTo 24 b | 001-0010 a 24+0, 001-0015 b 36+24, 001-0020 b 36+0
cutTo 95 a | 001-0010 a 60+0, 001-0020 b 35+0, 001-0030 a 1+35
cutTo -1 a | outOfRange
cutTo 96 a | outOfRange
cutTo 24 box | badValue
cutTo 24 elsewhere | badValue
cutTo 24 nobody | unknownId
join first second | 001-0010 a 96+0
join second first | badValue
join first first | badValue
join first none | unknownId";

const WORDS: [(&str, &str); 9] = [
    ("a", "pl_01kdvdna0ce00800000000000c"),
    ("b", "pl_01kdvdna0de00800000000000d"),
    ("box", "pl_01kdvdna0ae00800000000000a"),
    ("elsewhere", "pl_00000000000000000000000001"),
    ("nobody", "pl_00000000000000000000000002"),
    ("first", "sh_01kdvdna0pe00800000000000p"),
    ("second", "sh_01kdvdna0qe00800000000000q"),
    ("none", "sh_00000000000000000000000003"),
    ("new", "sh_00000000000000000000000004"),
];

#[test]
fn a_cut_is_one_step_and_changes_what_it_says() {
    let (mut world, mut dice) = (World::new(), Dice(3));
    let film = *world.project.films.keys().next().unwrap();
    let word = |word: &str| WORDS.iter().find(|(is, _)| *is == word).unwrap().1;
    let shot = |name: &str| ShotId::parse(word(name)).unwrap();
    let (scene, camera) = (dice.id("sc"), word("elsewhere"));
    let other = format!(
        r#"{{"id":{scene},"name":"Elsewhere","newLocation":{}}}"#,
        dice.id("lo")
    );
    world.run("scene.create", &other).unwrap();
    let entity = "en_01kdvdna07e008000000000007";
    let there = format!(r#"{{"id":"{camera}","scene":{scene},"entity":"{entity}"}}"#);
    world.run("placement.drop", &there).unwrap();
    let (_, first) = world.project.shots.get_mut(&shot("first")).unwrap();
    (first.name, first.note) = ("Door".into(), "hold\na little".into());
    first.unknown.insert("newer".into(), true.write());
    let first = first.clone();

    let (before, bytes) = (world.project.clone(), world.project.to_files());
    for line in LINES.trim().lines() {
        let (command, expected) = line.split_once(" | ").unwrap();
        let (name, rest) = command.split_once(' ').unwrap();
        let (one, other) = rest.split_once(' ').unwrap_or((rest, ""));
        let args = if name == "join" {
            format!(r#""front":"{}","back":"{}""#, word(one), word(other))
        } else {
            // Somewhere in the frame, and not only where it begins.
            let t = one.parse::<i64>().unwrap() * FRAME + dice.below(FRAME as usize) as i64;
            let camera = (name == "cutTo").then(|| format!(r#","camera":"{}""#, word(other)));
            let (new, camera) = (word("new"), camera.unwrap_or_default());
            format!(r#""id":"{new}","film":"{film}","t":{t}{camera}"#)
        };
        let steps = world.steps();
        let done = world.run(&format!("shot.{name}"), &format!("{{{args}}}"));
        if let Err(refusal) = &done {
            assert_eq!(refusal.code.as_str(), expected, "{command} {refusal:?}");
        }
        if done.is_err() || expected == "nothing" {
            assert!(world.project.to_files() == bytes, "{command}");
            assert_eq!(world.steps(), steps, "{command}");
            continue;
        }
        let shots = row(&world.project, film).into_iter().map(|(id, _)| {
            let shot = &world.project.shots[&id].1;
            let camera = shot.camera.unwrap().to_string();
            let (camera, _) = WORDS.iter().find(|(_, id)| *id == camera).unwrap();
            let [length, skip] = [shot.length, shot.skip].map(|time| time.flicks() / FRAME);
            format!("{} {camera} {length}+{skip}", shot.number)
        });
        assert_eq!(shots.collect::<Vec<_>>().join(", "), expected, "{command}");
        if one == "24" {
            // All that is not about the cut is a copy.
            let mut new = world.project.shots[&shot("new")].1.clone();
            let origin = new.origin.take().unwrap();
            assert_eq!((origin.shot, origin.at), (first.id, Some(time(24 * FRAME))));
            (new.id, new.order) = (first.id, first.order.clone());
            (new.number, new.camera) = (first.number.clone(), first.camera);
            (new.length, new.skip) = (first.length, first.skip);
            assert_eq!(new, first);
        }
        world.run("history.undo", "{}").unwrap();
        assert!(world.project == before, "{command}");
    }
}

#[test]
fn two_shots_with_something_in_between_say_so() {
    let mut world = World::new();
    let film = *world.project.films.keys().next().unwrap();
    let [middle, c, new] = [1, 2, 3].map(|n| ShotId::new(n, [0; 10]));
    // One shot of 60 frames becomes 12, 36 and 12.
    split(&mut world, middle, 12 * FRAME).unwrap();
    split(&mut world, c, 48 * FRAME).unwrap();
    let a = row(&world.project, film)[0].0;
    let says = |world: &mut World, back: ShotId, code: Code, say: &str| {
        let before = world.project.to_files();
        let refusal = join(world, a, back).unwrap_err();
        assert_eq!((refusal.code, &*refusal.say), (code, say));
        assert!(world.project.to_files() == before);
    };
    let there = "there is another shot between the two";
    says(&mut world, c, Code::BadValue, there);
    let off = format!(r#"{{"shot":"{middle}","enabled":false}}"#);
    world.run("shot.setEnabled", &off).unwrap();
    says(
        &mut world,
        middle,
        Code::BadValue,
        "one of the two shots is off",
    );
    let begin = world.project.clone();
    type Changes<'a> = [(fn(&mut Shot), &'a str); 5];
    let changes: Changes = [
        (|_| {}, "begins 1.500 s after"),
        (|c| c.skip = time(0), "begins 0.500 s before"),
        (
            |c| c.skip = time(12 * FRAME - 1),
            "begins less than 0.001 s before",
        ),
        (|c| c.kind = "blank".into(), ""),
        (|c| c.scene = None, ""),
    ];
    for (change, far) in changes {
        world.project = begin.clone();
        change(&mut world.project.shots.get_mut(&c).unwrap().1);
        let say = match far {
            "" => "shot 001-0017 shows something else than shot 001-0010".into(),
            far => format!("shot 001-0017 {far} the moment where shot 001-0010 ends"),
        };
        says(&mut world, c, Code::NotContinuous, &say);
    }
    // What is different in one of them alone would get lost, or into the other one.
    let id = ChangeId::new(1, [0; 10]);
    let line = Override {
        id,
        how: "layer".into(),
        ..Override::default()
    };
    for one in [a, c] {
        world.project = begin.clone();
        world.project.shots.get_mut(&one).unwrap().1.changes = vec![line.clone()];
        let say = "something is different in shot 001-0017 alone or in shot 001-0010 alone, and \
                   one would lose that";
        says(&mut world, c, Code::NotContinuous, say);
    }
    // Both parts of a shot have what was different in it, so they are one again.
    world.project = begin.clone();
    world.project.shots.get_mut(&a).unwrap().1.changes = vec![line];
    let was = world.project.shots.clone();
    split(&mut world, new, FRAME).unwrap();
    assert_eq!(world.project.shots[&new].1.changes.len(), 1);
    join(&mut world, a, new).unwrap();
    assert!(world.project.shots == was);

    // One that is off is not in the way, and stays.
    world.project = begin;
    world.project.shots.get_mut(&c).unwrap().1.skip = time(12 * FRAME);
    join(&mut world, a, c).unwrap();
    let row = row(&world.project, film);
    let numbers: Vec<_> = row.iter().map(|(_, number)| number.as_str()).collect();
    assert_eq!(numbers, ["001-0010", "001-0015", "001-0020"]);

    // A shot that shows no scene can be cut, but there is no camera to go to.
    let shot = &mut world.project.shots.get_mut(&a).unwrap().1;
    (shot.kind, shot.scene) = ("blank".into(), None);
    let (camera, bytes) = (WORDS[1].1, world.project.to_files());
    let args = format!(r#"{{"id":"{new}","film":"{film}","t":{FRAME},"camera":"{camera}"}}"#);
    let refusal = world.run("shot.cutTo", &args).unwrap_err();
    assert!(refusal.code == Code::BadValue && world.project.to_files() == bytes);
    split(&mut world, new, FRAME).unwrap();
    assert!(world.project.shots.contains_key(&new));

    // A film without any frame.
    world.project.shots.clear();
    let refusal = split(&mut world, new, 0).unwrap_err();
    assert_eq!(refusal.code, Code::OutOfRange);
}
