//! The lines of the timeline, held against what things really are at every moment.

use kino_document::{Clock, Is, Json, Pace, PlacementId, ShotId, Span, Speed};
use kino_evaluate::{FilmFrames, legs_of, scene_time};
use kino_math::{FLICKS_PER_SECOND, Time};

use crate::answer::line;
use crate::tests::here::{BALL, BOX, CAMERA, Dice, World, points_of};

const SECOND: i64 = FLICKS_PER_SECOND;
const RADIUS: &str = "body.params.radius";

fn get<'a>(json: &'a Json, name: &str) -> &'a Json {
    let there = json.get(name);
    there.unwrap_or_else(|| panic!("no {name} in {}", line(json)))
}

fn list<'a>(json: &'a Json, name: &str) -> &'a [Json] {
    match &get(json, name).is {
        Is::List(all) => all,
        _ => panic!("{name} in {}", line(json)),
    }
}

fn number(json: &Json, name: &str) -> f64 {
    get(json, name).clone().to().unwrap()
}

fn whole(json: &Json, name: &str) -> i64 {
    get(json, name).clone().to().unwrap()
}

fn numbers(json: &Json, name: &str) -> Vec<f64> {
    get(json, name).clone().to().unwrap()
}

/// The lines of the film from the one to the other second, or of a scene alone.
fn curves(world: &mut World, more: &str, [from, to]: [f64; 2], columns: i64) -> Json {
    let film = world.project.films.keys().next().unwrap();
    let [from, to] = [from, to].map(|t| (t * SECOND as f64).round() as i64);
    let args = format!(r#"{{"film":"{film}",{more}"from":{from},"to":{to},"columns":{columns}}}"#);
    world.ask("timeline.curves", &args)
}

fn field(lane: &Json) -> &str {
    get(lane, "field").is.text().unwrap_or("speed")
}

/// Two shots of the scene: the first one half as fast, and the second one back from 5 seconds.
fn shots(world: &mut World) -> [ShotId; 2] {
    let ids: Vec<_> = world.project.shots.keys().copied().collect();
    let all = [(0, Speed(1, 2)), (5, Speed(-1, 1))];
    for (id, (from, rate)) in ids.iter().zip(all) {
        let shot = &mut world.project.shots.get_mut(id).unwrap().1;
        shot.time = vec![Span {
            t: Some(Time::from_flicks(from * SECOND)),
            rate,
            ..Span::default()
        }];
        shot.skip = Time::default();
        shot.length = Time::from_flicks(3 * SECOND);
    }
    [ids[0], ids[1]]
}

fn key(world: &mut World, of: PlacementId, field: &str, t: i64, v: &str) {
    let ids = r#""take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001""#;
    let t = t * SECOND / 10;
    let args = format!(r#"{{"of":"{of}","field":"{field}","t":{t},"v":{v},{ids}}}"#);
    let said = world.run("motion.setValueKey", &args);
    assert!(said.get("refused").is_none(), "{}", line(&said));
}

/// A lane as high as anybody makes it, in points.
const HIGH: f64 = 200.0;

/// Each number of every line is what the value is then, up to a point of a lane that is `HIGH`.
fn holds(world: &World, said: &Json) -> usize {
    let mut count = 0;
    let film = world.project.films.keys().next().unwrap();
    let frames = FilmFrames::of(&world.project, *film).unwrap();
    for lane in list(said, "lanes")
        .iter()
        .filter(|lane| field(lane) != "speed")
    {
        let lines = list(lane, "lines");
        let all: Vec<f64> = lines.iter().flat_map(|line| numbers(line, "v")).collect();
        let [low, high] = [
            all.iter().copied().fold(f64::MAX, f64::min),
            all.iter().copied().fold(f64::MIN, f64::max),
        ];
        for one in lines {
            let id = PlacementId::parse(get(one, "placement").is.text().unwrap()).unwrap();
            let [from, to] = ["from", "to"].map(|name| whole(one, name));
            let (each, v) = (whole(one, "each") as usize, numbers(one, "v"));
            let steps = (v.len() / each - 1) as i128;
            let clock = &world.project.placements[&id].1.clock;
            for (i, is) in v.chunks(each).enumerate() {
                let at = from + (i128::from(to - from) * i as i128 / steps) as i64;
                let t = get(one, "shot").is.text().map_or(at, |shot| {
                    let shot = ShotId::parse(shot).unwrap();
                    let its = frames.shots.iter().find(|is| is.shot == shot).unwrap();
                    let start = frames.rate.start_of(its.first).flicks();
                    let shot = &world.project.shots[&shot].1;
                    scene_time(shot, Time::from_flicks(at - start)).flicks()
                });
                let own = clock.own(Time::from_flicks(t));
                let now = kino_evaluate::said(&world.project, id, field(lane), own, None, true);
                let now = now.unwrap().its.unwrap();
                let now: Vec<f64> = match &now.is {
                    Is::Number(_) => vec![now.clone().to().unwrap()],
                    Is::Bool(on) => vec![f64::from(u8::from(*on))],
                    _ => now.clone().to().unwrap(),
                };
                for (x, now) in is.iter().zip(now) {
                    let off = (x - now).abs() * HIGH;
                    assert!(off <= high - low + 1e-9, "{x} {now} {}", line(lane));
                    count += 1;
                }
            }
        }
    }
    count
}

#[test]
fn a_line_is_what_the_value_is_at_every_point() {
    let mut world = World::new();
    let (ball, mut dice) = (world.id(BALL), Dice(89));
    let shapes = ["auto", "line", "step", "jump", "free"];
    for (at, shape) in shapes.into_iter().chain(["auto"; 3]).enumerate() {
        let (t, x) = (at as i64 * 7 + dice.below(5) as i64, dice.below(90));
        key(&mut world, ball, RADIUS, t, &format!("{}", x as f64 / 9.0));
        key(&mut world, ball, "at.s", t, &format!("[1,{x},0.5]"));
        key(&mut world, ball, "turn.y", t, &format!("{}", x * 30));
        key(
            &mut world,
            ball,
            "show.picture",
            t,
            ["true", "false"][at % 2],
        );
        let t = t * SECOND / 10;
        let args = format!(r#"{{"of":"{ball}","field":"{RADIUS}","t":{t},"shape":"{shape}"}}"#);
        world.run("motion.setKeyShape", &args);
    }
    shots(&mut world);
    let placement = format!(r#""placement":"{ball}","#);
    let scene = *world.project.scenes.keys().next().unwrap();
    let alone = format!(r#""scene":"{scene}",{placement}"#);
    for clock in [
        Clock::default(),
        Clock {
            rate: Speed(-3, 2),
            shift: Time::from_flicks(9 * SECOND),
            ..Clock::default()
        },
    ] {
        world.project.placements.get_mut(&ball).unwrap().1.clock = clock;
        for (more, whole) in [(&placement, 6.0), (&alone, 7.0)] {
            for part in [[0.0, whole], [1.234, 1.3], [2.9, 3.4]] {
                let said = curves(&mut world, more, part, 500);
                let fields: Vec<_> = list(&said, "lanes").iter().map(field).collect();
                assert_eq!(fields, ["turn.y", RADIUS, "at.s", "show.picture"]);
                assert!(holds(&world, &said) > 2500, "{}", line(&said));
            }
        }
    }
}

#[test]
fn what_is_below_the_line_of_the_speed_is_the_way() {
    let mut world = World::new();
    let mut dice = Dice(5);
    let scene = *world.project.scenes.keys().next().unwrap();
    let more = format!(r#""scene":"{scene}","placement":"{}","#, world.id(BOX));
    for _ in 0..50 {
        let mut t = 0;
        let points = (0..4).map(|_| {
            let is = (Some(t), [(); 3].map(|()| dice.below(50) as f64));
            t += SECOND + dice.below(2 * SECOND as usize) as i64;
            is
        });
        let points: Vec<_> = points.collect();
        world.path(BOX, &points);
        for point in points_of(&mut world.project) {
            for pace in [&mut point.arrive, &mut point.leave] {
                let speed = Pace::Speed(dice.below(30) as f64);
                *pace = [speed, Pace::Word("slow".into()), Pace::default()][dice.below(3)].clone();
            }
        }
        let end = points[3].0.unwrap() as f64 / SECOND as f64;
        let said = curves(&mut world, &more, [0.0, end], 2000);
        let lane = &list(&said, "lanes")[0];
        assert_eq!(field(lane), "speed");
        let line = &list(lane, "lines")[0];
        let (v, step) = (numbers(line, "v"), end / 2000.0);
        let area: f64 = v.windows(2).map(|two| (two[0] + two[1]) / 2.0 * step).sum();
        let legs = legs_of(&world.project.settings.calc, &world.points(BOX)).legs;
        let meters: f64 = legs.iter().map(|leg| leg.meters).sum();
        assert!((area - meters).abs() <= meters * 1e-3, "{area} {meters}");
        // Its keys lie on it, and none is faster than it can be.
        let keys = list(lane, "keys");
        assert_eq!(keys.len(), 6);
        for key in keys {
            let is = numbers(key, "v")[0];
            assert!(is <= number(key, "most") + 1e-9);
            // At a point it can jump, and then the key is one of its two sides.
            let at = (whole(key, "at") as f64 / SECOND as f64 / step).round() as usize;
            let most = number(key, "most");
            let mut near = v[at.saturating_sub(2)..v.len().min(at + 3)].iter();
            let is_there = near.any(|x| (x - is).abs() < most * 0.02 + 0.01);
            assert!(is_there, "{is} {at}");
        }
    }
}

#[test]
fn whoever_drags_the_speed_changes_nothing_of_the_way() {
    let mut world = World::new();
    let points = [(0, 0.0), (2, 4.0), (5, 9.0)];
    let points = points.map(|(t, x)| (Some(t * SECOND), [x, x * x / 9.0, 0.0]));
    world.path(BOX, &points);
    let id = world.id(BOX);
    let bare = |world: &World| {
        let points = world.points(BOX).into_iter();
        let bare = points.map(|mut point| {
            (point.arrive, point.leave) = (Pace::default(), Pace::default());
            point
        });
        bare.collect::<Vec<_>>()
    };
    let (was, mut dice) = (bare(&world), Dice(4));
    for _ in 0..1000 {
        let name = ["motion.setArrive", "motion.setLeave"][dice.below(2)];
        let point = was[dice.below(3)].id;
        let to = dice.below(2000) as f64 / 100.0;
        let args = format!(r#"{{"placement":"{id}","point":"{point}","to":{to}}}"#);
        world.run(name, &args);
        assert_eq!(bare(&world), was);
    }
}

#[test]
fn keys_are_where_the_film_shows_them() {
    let mut world = World::new();
    let ball = world.id(BALL);
    for (t, v) in [(0, 1), (10, 2), (30, 3), (90, 4)] {
        key(&mut world, ball, RADIUS, t, &v.to_string());
    }
    let ids = shots(&mut world).map(|id| id.to_string());
    let more = format!(r#""placement":"{ball}","#);
    let said = curves(&mut world, &more, [0.0, 6.0], 100);
    let [lane] = list(&said, "lanes") else {
        panic!("{}", line(&said));
    };
    let keys = list(lane, "keys").iter().map(|key| {
        // Half of a flick is none.
        let seconds = (whole(key, "at") as f64 / SECOND as f64 * 1e6).round() / 1e6;
        let shot = get(key, "shot").is.text().unwrap();
        let shot = ids.iter().position(|id| id == shot).unwrap();
        (seconds, shot, numbers(key, "v")[0], number(key, "slow"))
    });
    // Half as fast it takes twice as long, and the second shot goes back from 5 seconds to 2.
    let is = [(0.0, 0, 1.0, 2.0), (2.0, 0, 2.0, 2.0), (5.0, 1, 3.0, -1.0)];
    assert_eq!(keys.collect::<Vec<_>>(), is);
    assert_eq!(whole(lane, "of"), 3);
    let grips = |at: usize| ["in", "out"].map(|name| get(&list(lane, "keys")[at], name).clone());
    assert_eq!(grips(0)[0].is, Is::Nothing);
    assert_eq!(whole(&grips(0)[1], "t"), SECOND / 3);
    assert_eq!(whole(&grips(1)[0], "t"), -SECOND / 3);
    // Only what is asked for.
    let said = curves(&mut world, &more, [1.5, 2.5], 100);
    let lane = &list(&said, "lanes")[0];
    assert_eq!(list(lane, "keys").len(), 1);
    let line = &list(lane, "lines")[0];
    assert_eq!(
        ["from", "to"].map(|name| whole(line, name)),
        [SECOND * 3 / 2, SECOND * 5 / 2]
    );
}

#[test]
fn the_cameras_of_all_shots_have_one_lane_for_each_value() {
    let mut world = World::new();
    let camera = world.id(CAMERA);
    key(&mut world, camera, "body.lens", 0, "35");
    key(&mut world, camera, "body.lens", 20, "50");
    let through: Vec<_> = world
        .project
        .shots
        .values()
        .map(|(_, is)| is.camera)
        .collect();
    let said = curves(&mut world, "", [0.0, 4.0], 100);
    let lanes = list(&said, "lanes");
    let its: Vec<_> = lanes
        .iter()
        .filter(|lane| field(lane) == "body.lens")
        .collect();
    assert_eq!(its.len(), 1);
    assert_eq!(get(its[0], "unit").is.text(), Some("mm"));
    let count = through.iter().filter(|is| **is == Some(camera)).count();
    assert_eq!(list(its[0], "lines").len(), count);
    assert!(count > 0 && holds(&world, &said) > 0);
}

#[test]
fn what_nobody_can_answer_is_refused() {
    let mut world = World::new();
    let ball = world.id(BALL);
    let scene = *world.project.scenes.keys().next().unwrap();
    let ask = |world: &mut World, more: &str, part, columns| {
        let said = curves(world, more, part, columns);
        let refused = said.get("refused").map(|is| line(get(is, "code")));
        refused.unwrap_or_default()
    };
    let its = format!(r#""placement":"{ball}","#);
    assert_eq!(ask(&mut world, &its, [0.0, 1.0], 100), "");
    for (more, part, columns, code) in [
        (its.clone(), [1.0, 1.0], 10, "outOfRange"),
        (its.clone(), [0.0, 1.0], 0, "outOfRange"),
        (its.clone(), [0.0, 1.0], 1 << 40, "outOfRange"),
        (format!(r#""scene":"{scene}","#), [0.0, 1.0], 10, "badValue"),
        (
            r#""placement":"pl_00000000000000000000000009","#.into(),
            [0.0, 1.0],
            10,
            "unknownId",
        ),
    ] {
        let said = ask(&mut world, &more, part, columns);
        assert_eq!(said.trim(), format!("\"{code}\""), "{more} {part:?}");
    }
}
