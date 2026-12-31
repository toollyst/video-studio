//! Ways that are drawn place after place.

use kino_document::{PlacementId, Point, ShotId, Span, Speed};
use kino_evaluate::{FilmFrames, curves_of, handles_of, scene_time, time_in_shot, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};

use crate::tests::World;
use crate::tests::path::{Moving, Three, some_path, way};
use crate::tests::random::Dice;
use crate::{Envelope, Refusal};

const SECOND: i64 = FLICKS_PER_SECOND;
const FRAME: i64 = SECOND / 24;

/// Which one has no path in `World`.
fn still(world: &World) -> PlacementId {
    let moves = |id| world.project.motions.keys().any(|(_, one)| *one == id);
    let mut all = world.project.placements.values();
    let is = all.find(|(_, one)| {
        let entity = &world.project.entities[&one.entity];
        entity.kind() == "shape" && !moves(one.id)
    });
    is.unwrap().1.id
}

fn draw(
    world: &mut World,
    id: PlacementId,
    (places, more): (&[(Three, Option<Three>)], &str),
    shot: Option<ShotId>,
) -> Result<(), Refusal> {
    let places = places.iter().map(|(p, bend)| match bend {
        Some(bend) => format!(r#"{{"p":{p:?},"bend":{bend:?}}}"#),
        None => format!(r#"{{"p":{p:?}}}"#),
    });
    let places = places.collect::<Vec<_>>().join(",");
    let seed = Dice(world.history.done().len() as u64).id("sd");
    let shot = shot.map_or(String::new(), |shot| format!(r#","seenShot":"{shot}""#));
    let text = format!(
        r#"{{"name":"motion.drawPath","by":"pe_me","args":{{"placement":"{id}","points":[{places}],"seed":{seed}{more}}}{shot}}}"#
    );
    let envelope = Envelope::read(&text)?;
    world.history.run(&mut world.project, envelope).map(|_| ())
}

fn points(world: &World, id: PlacementId) -> Vec<Point> {
    let scene = world.project.placements[&id].0;
    let motion = &world.project.motions[&(scene, id)];
    let position = motion.layers()[0].position.as_ref().unwrap();
    position.path.as_ref().unwrap().points.clone()
}

fn at(world: &World, id: PlacementId, t: i64) -> Three {
    whereabouts(&world.project, id, Time::from_flicks(t))
        .unwrap()
        .p
}

fn far(a: Three, b: Three) -> f64 {
    length(subtract(a, b))
}

/// How long the curve is that comes to each point but the first.
fn ways(points: &[Point]) -> Vec<f64> {
    let curves = curves_of(points, &handles_of(points)).into_iter();
    let long = |curve| {
        let at = |n: i32| {
            let [a, _] = kino_math::split(curve, f64::from(n) / 4096.0);
            a[3]
        };
        (0..4096).map(|n| far(at(n), at(n + 1))).sum()
    };
    curves.map(long).collect()
}

#[test]
fn five_places_are_one_step_and_as_far_apart_in_time_as_it_is_fast() {
    let mut world = World::new();
    let id = still(&world);
    let from = at(&world, id, 0);
    let before = world.project.to_files();
    let places = [
        [1.0, 0.5, 2.0],
        [3.0, 0.5, 2.5],
        [3.0, 2.0, -1.0],
        [0.0, 2.0, 0.0],
        [5.0, 0.0, 1.0],
    ];
    let all = places.map(|p| (p, None));
    let steps = world.steps().0;
    draw(&mut world, id, (&all, &format!(r#","t":{SECOND}"#)), None).unwrap();
    assert_eq!(world.steps().0, steps + 1);
    let is = points(&world, id);
    assert_eq!(is.len(), 6);
    assert_eq!((is[0].p, is[0].t.unwrap().flicks()), (from, SECOND));
    let mut late = 1.0;
    for ((point, p), way) in is[1..].iter().zip(places).zip(ways(&is)) {
        assert_eq!(point.p, p);
        late += way;
        let t = point.t.unwrap();
        assert_eq!(t.flicks() % FRAME, 0);
        assert!(
            (t.seconds() - late).abs() <= 1.0 / 48.0 + 1e-3,
            "{t:?} {late}"
        );
        assert!(far(at(&world, id, t.flicks()), p) < 1e-6);
    }
    // It stands still until then, and begins and ends gently.
    assert_eq!(at(&world, id, SECOND), from);
    world.run("history.undo", "{}").unwrap();
    assert_eq!(world.project.to_files(), before);
}

#[test]
fn people_and_vehicles_have_their_own_speed() {
    let mut world = World::new();
    let id = still(&world);
    let entity = world.project.placements[&id].1.entity;
    let [x, y, z] = at(&world, id, 0);
    let mut takes = |set: Option<&str>| {
        if let Some((name, args)) = set.and_then(|set| set.split_once(' ')) {
            let args = format!(r#"{{"entity":"{entity}"{args}}}"#);
            world.run(name, &args).unwrap();
        }
        draw(
            &mut world,
            id,
            (&[([x + 139.0, y, z], None)], r#","t":0"#),
            None,
        )
        .unwrap();
        let last = points(&world, id).pop().unwrap().t.unwrap();
        world.run("history.undo", "{}").unwrap();
        last.flicks()
    };
    assert_eq!(takes(None), 139 * SECOND);
    assert_eq!(
        takes(Some(r#"entity.setCategory ,"category":"vehicle""#)),
        10 * SECOND
    );
    let walks = takes(Some(r#"entity.setCategory ,"category":"person""#));
    assert!((walks as f64 / SECOND as f64 - 139.0 / 1.4).abs() < 1.0 / 48.0);
    assert_eq!(takes(Some(r#"entity.setCruise ,"speed":27.8"#)), 5 * SECOND);
    assert_eq!(takes(Some("entity.setCruise ")), walks);
    for bad in ["0", "-1"] {
        let args = format!(r#"{{"entity":"{entity}","speed":{bad}}}"#);
        world.run("entity.setCruise", &args).unwrap_err();
    }
}

#[test]
fn the_middle_of_a_way_is_where_it_is_bent_to() {
    let mut world = World::new();
    let id = still(&world);
    let [x, y, z] = at(&world, id, 0);
    let one = ([x + 4.0, y, z], Some([0.0, 3.0, 1.0]));
    draw(&mut world, id, (&[one], r#","t":0"#), None).unwrap();
    let is = points(&world, id);
    let last = is[1].t.unwrap().flicks();
    assert!(far(at(&world, id, last / 2), [x + 2.0, y + 3.0, z + 1.0]) < 1e-5);
    assert!((last as f64 / SECOND as f64 - ways(&is)[0]).abs() < 1.0 / 48.0);
    world.run("history.undo", "{}").unwrap();
    // The next one goes on in the same direction.
    let two = [
        one,
        ([x + 8.0, y, z], None),
        ([x + 8.0, y, z + 5.0], Some([1.0, 0.0, 0.0])),
    ];
    draw(&mut world, id, (&two, r#","t":0"#), None).unwrap();
    for (_, pair) in handles_of(&points(&world, id))
        .iter()
        .enumerate()
        .filter(|(n, _)| [1, 2].contains(n))
    {
        let [came, goes] = pair.map(|way| kino_math::unit(way).unwrap());
        assert!(far(came.map(|x| -x), goes) < 1e-5, "{pair:?}");
    }
}

/// Whatever path there is, it stays as it was up to its end, to the last bit.
#[test]
fn it_goes_on_from_the_end_and_changes_nothing_before() {
    for seed in 0..400 {
        let mut dice = Dice(seed);
        let mut moving = Moving::new();
        moving.put(&some_path(&mut dice));
        let id = moving.id;
        let was = moving.points();
        let last = was.last().unwrap();
        let (end, p) = (last.leaves().unwrap().flicks(), last.p);
        let look = |world: &World| {
            let frames = -5..=end.div_euclid(FRAME);
            let all = frames.map(|n| n * FRAME).chain([end]);
            all.map(|t| {
                format!(
                    "{:?}",
                    whereabouts(&world.project, id, Time::from_flicks(t))
                )
            })
            .collect::<Vec<_>>()
        };
        let before = look(&moving.world);
        let late = (seed % 3 == 0).then(|| (end.div_euclid(FRAME) + 30) * FRAME);
        let more = match (seed % 3, late) {
            (_, Some(t)) => format!(r#","t":{t}"#),
            (1, _) => String::new(),
            _ => r#","t":0"#.into(),
        };
        let places = [0; 3].map(|_| (way(&mut dice).map(|x| x * 9.0), None));
        draw(&mut moving.world, id, (&places, &more), None).unwrap();
        assert_eq!(look(&moving.world), before, "{seed}");
        let is = moving.points();
        assert_eq!(is.len(), was.len() + 4);
        let [leaves, there @ ..] = &is[was.len()..] else {
            panic!()
        };
        assert_eq!(leaves.p, p);
        let leaves = leaves.t.unwrap().flicks();
        match late {
            Some(late) => assert_eq!(leaves, late),
            None => assert!(leaves > end && leaves - end <= FRAME + FRAME / 2, "{seed}"),
        }
        for (point, (p, _)) in there.iter().zip(places) {
            let t = point.t.unwrap().flicks();
            assert_eq!((point.p, t % FRAME), (tidy(p), 0));
        }
    }
}

fn tidy(p: Three) -> Three {
    p.map(|x| (x * 1e6).round() / 1e6 + 0.0)
}

/// Shots that run slowly, begin anywhere, stand still or run back, and things with a time of their
/// own, with keys, on something that moves.
#[test]
fn it_comes_there_when_a_frame_begins_that_the_shot_has() {
    let (mut on_frames, mut all) = (0, 0);
    for seed in 0..600 {
        let mut dice = Dice(seed);
        let mut world = World::new();
        let id = match dice.below(3) {
            0 => still(&world),
            _ => Moving::new().id,
        };
        let shot = *world.project.shots.keys().nth(dice.below(2)).unwrap();
        let speed = [(1, 2), (2, 1), (1, 1), (3, 7), (0, 1), (-1, 1)][dice.below(6)];
        world.project.shots.get_mut(&shot).unwrap().1.time = vec![Span {
            rate: Speed(speed.0, speed.1),
            ..Span::default()
        }];
        if dice.below(3) == 0 {
            let rate = ["[1,2]", "[2,1]", "[-1,1]", "[3,7]"][dice.below(4)];
            let set = format!(
                r#"{{"placement":"{id}","rate":{rate},"shift":{}}}"#,
                dice.below(5) as i64 * SECOND / 7
            );
            world.run("clock.set", &set).unwrap();
        }
        let keys = dice.below(5) == 0
            && world
                .run("motion.toAxes", &format!(r#"{{"placement":"{id}"}}"#))
                .is_ok();
        let places: Vec<_> = (0..1 + dice.below(5))
            .map(|_| {
                (
                    way(&mut dice).map(|x| x * 9.0),
                    (dice.below(3) == 0).then(|| way(&mut dice)),
                )
            })
            .collect();
        let (film, is) = &world.project.shots[&shot];
        let (film, is) = (*film, is.clone());
        let frames = FilmFrames::of(&world.project, film).unwrap();
        let first = frames
            .shots
            .iter()
            .find(|one| one.shot == shot)
            .unwrap()
            .first;
        let t = frames.rate.start_of(first + dice.below(30) as i64).flicks();
        let clock = world.project.placements[&id].1.clock.clone();
        draw(
            &mut world,
            id,
            (&places, &format!(r#","T":{t}"#)),
            Some(shot),
        )
        .unwrap_or_else(|why| panic!("{seed}: {why:?}"));
        // Wherever it was told to go it is, in this order.
        if keys {
            continue;
        }
        let points = points(&world, id);
        assert!(
            points
                .windows(2)
                .all(|two| two[0].t.unwrap() < two[1].t.unwrap()),
            "{seed}"
        );
        let mut last = i64::MIN;
        let its: Vec<_> = places.iter().map(|(p, _)| tidy(*p)).collect();
        for p in its {
            let point = points.iter().find(|point| point.p == p).unwrap();
            let own = point.t.unwrap();
            let Some(t) = clock.seen_at(own) else {
                continue;
            };
            assert!(t.flicks() > last, "{seed}");
            last = t.flicks();
            all += 1;
            let of = |k| match speed.0 {
                // The shot never comes there, so it is a frame of the scene.
                ..=0 => k * FRAME,
                _ => scene_time(&is, time_in_shot(frames.rate, k, 0.0)).flicks(),
            };
            let is_frame = (-10_000..20_000).any(|k| (of(k) - t.flicks()).abs() <= 3);
            if !is_frame && std::env::var("KINO_SAY").is_ok() {
                println!("{seed} {speed:?} {clock:?} {t:?}");
            }
            on_frames += usize::from(is_frame);
        }
    }
    assert!(on_frames * 100 >= all * 99, "{on_frames} of {all}");
}
