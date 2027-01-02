//! Time that is put into a scene and taken out of it again: everything that has a moment goes
//! along, and up to there nothing changes.

use kino_document::{Json, PlacementId, Project, Row, SceneId, ShotId, Value};
use kino_evaluate::{FilmFrames, Kept, differs, end_of, marks_of, scene_time, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};

use crate::others::TimeEffect;
use crate::tests::random::{Dice, some_command};
use crate::tests::rig::{RIDE, world};
use crate::tests::{World, after};
use crate::time_effect;

const SECOND: i64 = FLICKS_PER_SECOND;
const SEED: &str = r#""seed":"sd_00000000000000000000000007""#;

impl World {
    pub fn scene(&self) -> SceneId {
        *self.project.scenes.keys().next().unwrap()
    }

    /// So much more time from there on, both in flicks.
    fn insert(&mut self, t: i64, d: i64) -> Result<(), String> {
        let args = format!(r#"{{"scene":"{}","t":{t},"d":{d},{SEED}}}"#, self.scene());
        let done = self.run("scene.insertTime", &args);
        done.map(|_| ()).map_err(|why| why.say)
    }

    fn remove(&mut self, from: i64, to: i64, more: &str) -> Result<(), String> {
        let scene = self.scene();
        let args = format!(r#"{{"scene":"{scene}","from":{from},"to":{to},{SEED}{more}}}"#);
        let done = self.run("scene.removeTime", &args);
        done.map(|_| ()).map_err(|why| why.say)
    }

    fn lengths(&self) -> Vec<i64> {
        let film = *self.project.films.keys().next().unwrap();
        let frames = FilmFrames::of(&self.project, film).unwrap();
        frames.shots.iter().map(|shot| shot.frames).collect()
    }

    fn stands(&self, id: PlacementId, t: i64) -> [f64; 3] {
        whereabouts(&self.project, id, Time::from_flicks(t))
            .unwrap()
            .p
    }
}

fn same(a: [f64; 3], b: [f64; 3]) {
    assert!(length(subtract(a, b)) < 1e-4, "{a:?} {b:?}");
}

#[test]
fn what_comes_after_comes_later_and_the_shot_gets_longer() {
    let mut world = World::new();
    let before = world.project.to_files();
    let was = world.project.clone();
    let cube = world.called("Box");
    // The shots show 2.5 s and 1.5 s of the scene at 24 frames a second.
    assert_eq!(world.lengths(), [60, 36]);
    world.insert(SECOND, 2 * SECOND).unwrap();
    assert_eq!(world.lengths(), [108, 36]);
    let (_, second) = world.project.shots.values().next_back().unwrap();
    let begins = scene_time(second, Time::default());
    assert_eq!(begins, Time::from_flicks(9 * SECOND / 2));
    for t in 0..=24 {
        let t = t * SECOND / 24;
        let is = [&was, &world.project].map(|is| whereabouts(is, cube, Time::from_flicks(t)));
        let [a, b] = is.map(|is| is.unwrap().p);
        same(a, b);
    }
    // It comes to the next place two seconds later, and goes on from there as before.
    for t in 2 * SECOND..=4 * SECOND {
        if t % (SECOND / 24) == 0 {
            let old = whereabouts(&was, cube, Time::from_flicks(t)).unwrap().p;
            same(old, world.stands(cube, t + 2 * SECOND));
        }
    }
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == before);
}

#[test]
fn a_shot_that_shows_nothing_else_is_only_deleted_when_somebody_says_so() {
    let mut world = World::new();
    let before = world.project.to_files();
    let (from, to) = (5 * SECOND / 2, 4 * SECOND);
    let why = world.remove(from, to, "").unwrap_err();
    assert!(why.contains("shows nothing else"), "{why}");
    assert!(world.project.to_files() == before);
    world.remove(from, to, r#","shots":"delete""#).unwrap();
    assert_eq!(world.lengths(), [60]);
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == before);

    // The same as a part of the film, and one with frames of both shots.
    let scene = world.scene();
    let part = |world: &mut World, from: i64, to: i64| {
        let args = format!(r#"{{"scene":"{scene}","part":[{from},{to}],{SEED}}}"#);
        world.run("scene.removeTime", &args).map_err(|why| why.say)
    };
    part(&mut world, from, to).unwrap_err();
    part(&mut world, 2 * SECOND, 3 * SECOND).unwrap();
    assert_eq!(world.lengths(), [48, 24]);
    part(&mut world, SECOND, SECOND).unwrap_err();
    part(&mut world, SECOND, 99 * SECOND).unwrap_err();
}

#[test]
fn what_it_does_to_the_shots_can_be_asked_before() {
    let world = World::new();
    let ask = |args: &str| {
        let args = format!(r#"{{"scene":"{}",{args}}}"#, world.scene());
        let args = crate::Args::new(Json::read(&args, 1).unwrap()).unwrap();
        let said = time_effect(&world.project, TimeEffect::read(args).unwrap());
        let text = |is: Json| {
            let mut text = String::new();
            is.write_line(&mut text);
            text.trim_end().to_owned()
        };
        said.map_or_else(|why| why.say, text)
    };
    let (long, half) = (2 * SECOND, SECOND / 2);
    let said = ask(&format!(r#""t":{SECOND},"d":{long}"#));
    assert_eq!(said, r#"{"shots":2,"frames":48,"gone":[]}"#);
    let said = ask(&format!(r#""from":{half},"to":{SECOND}"#));
    assert_eq!(said, r#"{"shots":2,"frames":-12,"gone":[]}"#);
    let last = *world.project.shots.keys().next_back().unwrap();
    let part = format!(r#""part":[{},{}]"#, 5 * half, 8 * half);
    let said = ask(&part);
    assert_eq!(
        said,
        format!(r#"{{"shots":1,"frames":-36,"gone":["{last}"]}}"#)
    );
    // One that is not in the film changes too, but the film is as long as without it.
    let mut off = world.project.clone();
    let first = *world.project.shots.keys().next().unwrap();
    let args = format!(r#"{{"shot":"{first}","enabled":false}}"#);
    let run = crate::envelope::Envelope::read(&format!(
        r#"{{"name":"shot.setEnabled","args":{args},"by":"pe_me"}}"#
    ));
    crate::History::default()
        .run(&mut off, run.unwrap())
        .unwrap();
    let args = format!(r#"{{"scene":"{}","t":{SECOND},"d":{long}}}"#, world.scene());
    let args = crate::Args::new(Json::read(&args, 1).unwrap()).unwrap();
    let is = time_effect(&off, TimeEffect::read(args).unwrap()).unwrap();
    let mut text = String::new();
    is.write_line(&mut text);
    assert!(text.contains(r#""frames":0"#), "{text}");
    assert!(ask(&format!(r#""d":{long}"#)).contains("missing"));
    assert!(ask(r#""t":0"#).contains("missing"));
}

#[test]
fn numbers_that_make_no_sense_are_refused() {
    let mut world = World::new();
    let before = world.project.to_files();
    for (t, d) in [
        (0, 0),
        (0, -SECOND),
        (0, 1000),
        (0, i64::MAX),
        (i64::MAX, 9 * SECOND),
    ] {
        world.insert(t, d).unwrap_err();
    }
    for (from, to) in [(SECOND, SECOND), (SECOND, 0), (0, 1000)] {
        world.remove(from, to, "").unwrap_err();
    }
    world.insert(-SECOND, SECOND).unwrap();
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == before);
}

#[test]
fn a_camera_with_everything_goes_along() {
    let mut world = world(RIDE);
    let was = world.project.clone();
    world.insert(SECOND, 3 * SECOND).unwrap();
    let camera = world.wide();
    let is = world.rig();
    let begins: Vec<_> = is.base.iter().filter_map(|part| part.range).collect();
    assert_eq!(begins[0].from, Time::from_flicks(6 * SECOND));
    // What it shakes goes on with the time, so only the way it takes is compared.
    for t in [0, SECOND / 2, SECOND] {
        let old = whereabouts(&was, camera, Time::from_flicks(t)).unwrap().p;
        same(old, world.stands(camera, t));
    }
    world.remove(SECOND, 4 * SECOND, "").unwrap();
    let apart = differs(&was, &world.project);
    assert!(
        apart.far < 1e-4 && apart.turn < 1e-3 && !apart.lost,
        "{apart:?}"
    );
}

#[test]
fn a_time_of_its_own_gets_as_much_more_of_it() {
    // From which frame on everything is as it was before, only later: its next point.
    for (clock, holds, next) in [
        (r#""rate":[2,1]"#, 0, 48),
        (r#""rate":[1,2],"shift":-1411200000"#, 0, 48),
        (r#""rate":[-1,1],"shift":2822400000"#, 1, 24),
        (r#""rate":[0,1]"#, 0, 0),
        // It holds still when the time comes, and then only that is longer.
        (r#""hold":[{"at":352800000,"len":1411200000}]"#, 1, 24),
        (
            r#""step":[{"every":2,"fps":[24,1],"range":[0,1411200000]}]"#,
            0,
            48,
        ),
    ] {
        let mut world = World::new();
        let cube = world.called("Box");
        let set = format!(r#"{{"placement":"{cube}",{clock}}}"#);
        world
            .run("clock.set", &set)
            .unwrap_or_else(|why| panic!("{clock}: {why:?}"));
        let was = world.project.clone();
        world.insert(SECOND, 2 * SECOND).unwrap();
        for n in 0..=96 {
            let t = n * SECOND / 24;
            let old = whereabouts(&was, cube, Time::from_flicks(t)).unwrap().p;
            if t <= SECOND {
                same(old, world.stands(cube, t));
            } else if n >= next {
                same(old, world.stands(cube, t + 2 * SECOND));
            }
        }
        let (_, placed) = &world.project.placements[&cube];
        assert_eq!(placed.clock.hold.len(), holds, "{clock}");
        if !clock.contains("-1") {
            world.remove(SECOND, 3 * SECOND, "").unwrap();
            let apart = differs(&was, &world.project);
            assert!(apart.far < 1e-4 && !apart.lost, "{clock} {apart:?}");
        }
    }
}

#[test]
fn the_sky_goes_along_and_another_scene_does_not() {
    let mut world = World::new();
    let scene = world.scene();
    let run = |world: &mut World, name: &str, args: &str| {
        let args = format!(r#"{{"scene":"{scene}",{args}}}"#);
        world
            .run(name, &args)
            .unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
    };
    let other = "sc_70000000000000000000000009";
    world
        .run("scene.create", &format!(r#"{{"id":"{other}","name":"Other","locationName":"Far","newLocation":"lo_00000000000000000000000009"}}"#))
        .unwrap();
    for (t, time) in [(0, 3600), (2 * SECOND, 7200), (4 * SECOND, 9000)] {
        run(
            &mut world,
            "scene.setHour",
            &format!(r#""time":{time},"t":{t}"#),
        );
        run(
            &mut world,
            "scene.setFog",
            &format!(r#""sight":{time},"t":{t}"#),
        );
    }
    let others = |project: &Project| project.scenes.values().next_back().cloned();
    let was = world.project.clone();
    world.insert(SECOND, SECOND).unwrap();
    assert!(others(&was) == others(&world.project));
    let all = |value: &Value<f64>| -> Vec<(i64, f64)> {
        let Value::Keys(is) = value else {
            return vec![];
        };
        is.keys
            .iter()
            .map(|key| (key.t.flicks() * 10 / SECOND, key.v))
            .collect()
    };
    let is = &world.project.scenes[&scene];
    assert_eq!(
        all(&is.sky.time),
        [(0, 3600.0), (10, 5400.0), (30, 7200.0), (50, 9000.0)]
    );
    let fog = is.fog.as_ref().unwrap();
    let times: Vec<_> = all(&fog.density).iter().map(|(t, _)| *t).collect();
    assert_eq!(times, [0, 10, 30, 50]);
}

#[test]
fn markers_and_sounds_of_the_scene_go_along_and_those_of_the_film_stay() {
    let mut world = World::new();
    let film = *world.project.films.keys().next().unwrap();
    let first: ShotId = *world.project.shots.keys().next().unwrap();
    for (n, (to, t)) in [("scene", 2), ("film", 3), ("shot", 2), ("scene", 1)]
        .iter()
        .enumerate()
    {
        let t = i64::from(*t) * SECOND;
        let on = match *to {
            "scene" => format!(r#""of":"{}","at":{t}"#, world.scene()),
            "shot" => format!(r#""of":"{first}","at":{t}"#),
            _ => format!(r#""t":{t}"#),
        };
        let id = format!("mk_{n:026}");
        let args = format!(r#"{{"id":"{id}","film":"{film}","name":"M","to":"{to}",{on}}}"#);
        world
            .run("marker.add", &args)
            .unwrap_or_else(|why| panic!("{args}: {why:?}"));
    }
    let offsets = |world: &World| -> Vec<(String, i64)> {
        let rows = world.project.rows.values();
        let all = rows.filter_map(|(_, row)| match row {
            Row::Marker(is) => Some(&is.anchor),
            _ => None,
        });
        all.map(|is| (is.to.clone(), is.offset.flicks() / SECOND))
            .collect()
    };
    let was = offsets(&world);
    world.insert(SECOND, 2 * SECOND).unwrap();
    let is = offsets(&world);
    let later: Vec<_> = was
        .iter()
        .map(|(to, t)| {
            let by = if to != "film" && *t > 1 { 2 } else { 0 };
            (to.clone(), t + by)
        })
        .collect();
    assert_eq!(is, later);
}

/// Moments of everything that counts, in a scene where all moves that can.
#[test]
fn whatever_there_is_is_as_it_was_when_the_time_is_taken_out_again() {
    let mut dice = Dice(94);
    let (mut did, mut kept) = (0, 0);
    while did < 300 {
        let mut world = if dice.below(2) == 0 {
            World::new()
        } else {
            world(RIDE)
        };
        for _ in 0..dice.below(40) {
            if let Some((name, args)) = some_command(&world.project, &mut dice) {
                let _ = world.run(name, &args);
            }
        }
        let Some(scene) = dice.pick(&world.project.scenes.keys().copied().collect::<Vec<_>>())
        else {
            continue;
        };
        let was = world.project.clone();
        let (files, steps) = (was.to_files(), world.steps().0);
        let end = end_of(&was, scene).flicks().clamp(0, 20 * SECOND);
        let t = dice.below(end as usize + 1) as i64;
        let long = SECOND / 100 + dice.below(5 * SECOND as usize) as i64;
        // What is less than a millisecond away is at the same moment for everybody.
        let close = was.motions.iter().filter(|((at, _), _)| *at == scene);
        let close = close.flat_map(|((_, id), motion)| {
            let own = was.placements[id].1.clock.own_between(Time::from_flicks(t));
            let apart = move |at: Time| at.flicks().abs_diff(own.flicks());
            marks_of(motion).into_iter().map(move |(at, _)| apart(at))
        });
        if close
            .into_iter()
            .any(|far| far > 0 && far < 2 * SECOND.unsigned_abs() / 1000)
        {
            continue;
        }
        let args = format!(r#"{{"scene":"{scene}","t":{t},"d":{long},{SEED}}}"#);
        if world.run("scene.insertTime", &args).is_err() {
            continue;
        }
        did += 1;
        // Up to there nothing is different, but for one that follows something it sees coming.
        let mut all = files.values().map(|file| String::from_utf8_lossy(file));
        let early = all.any(|file| file.contains(r#""when":"early""#));
        let (mut a, mut b) = (Kept::default(), Kept::default());
        for (id, _) in was
            .placements
            .iter()
            .filter(|(_, (at, _))| *at == scene && !early)
        {
            for part in 0..=4 {
                let at = Time::from_flicks(t * part / 4);
                let one = a.whereabouts(&was, *id, at);
                let two = b.whereabouts(&world.project, *id, at);
                assert_eq!(one.is_ok(), two.is_ok(), "{id}");
                let (Ok(one), Ok(two)) = (one, two) else {
                    continue;
                };
                let far = length(subtract(one.p, two.p));
                let scale = length(one.p).max(1.0);
                assert!(far < 1e-4 * scale, "{id} is {far} m away at {at:?}: {args}");
            }
        }
        let args = format!(
            r#"{{"scene":"{scene}","from":{t},"to":{},{SEED},"shots":"delete"}}"#,
            t + long
        );
        world.run("scene.removeTime", &args).unwrap();
        let apart = differs(&was, &world.project);
        // Some of them go further than to the sun, and there a meter is nothing.
        let wide = apart.at.map_or(1e3, |at| {
            let all = (0..=50).map(|n| {
                let t = Time::from_flicks(end * n / 50);
                let is = a.whereabouts(&was, at.placement, t);
                is.map_or(0.0, |is| length(is.p))
            });
            all.fold(1e3, f64::max)
        });
        let back = was
            .placements
            .values()
            .any(|(at, one)| *at == scene && one.clock.runs_back());
        if !back {
            kept += 1;
            assert!(apart.far < 1e-6 * wide && !apart.lost, "{apart:?}: {args}");
        }
        while world.steps().0 > steps {
            world.run("history.undo", "{}").unwrap();
        }
        assert!(world.project.to_files() == files);
    }
    assert!(kept > 200, "{kept}");
}

/// Nobody has to say that there is a new moment in it.
#[test]
fn a_scene_with_nothing_in_it_gets_longer_too() {
    let project = after("more = scene.create {\"name\":\"Empty\",\"locationName\":\"Far\"}\n");
    let scene = *project.scenes.keys().next_back().unwrap();
    let mut world = World {
        project,
        history: crate::History::default(),
    };
    let args = format!(r#"{{"scene":"{scene}","t":0,"d":{SECOND},{SEED}}}"#);
    world.run("scene.insertTime", &args).unwrap();
}

/// What looks where it goes looks ahead on its way, and sees another one then. That is said.
#[test]
fn what_turns_otherwise_before_that_is_told() {
    let way = |world: &mut World| {
        let cube = world.called("Box");
        let scene = world.scene();
        let id = "pl_00000000000000000000000077";
        let entity = world.project.placements[&cube].1.entity;
        let drop = format!(r#"{{"id":"{id}","scene":"{scene}","entity":"{entity}"}}"#);
        world.run("placement.drop", &drop).unwrap();
        for (t, [x, z]) in [(0, [-3, 0]), (2, [0, 2]), (4, [3, 0]), (6, [1, -3])] {
            let args = format!(
                r#"{{"placement":"{id}","point":"pt_{t:026}","start":"pt_1{t:025}","layer":"ly_{t:026}","take":"tk_{t:026}","t":{},"p":[{x},0,{z}]}}"#,
                t * SECOND
            );
            world.run("motion.setPointAt", &args).unwrap();
        }
        PlacementId::parse(id).unwrap()
    };
    let told = |world: &mut World, id: PlacementId| {
        let left = world.history.take_left();
        let mut its = left.into_iter().filter(|one| one.placement == id);
        its.find(|one| one.what == "turn").map(|one| one.why)
    };
    let mut world = World::new();
    let id = way(&mut world);
    world.history.take_left();
    world.insert(SECOND, SECOND).unwrap();
    assert_eq!(told(&mut world, id), None);
    world.run("history.undo", "{}").unwrap();
    world.remove(SECOND * 3 / 2, SECOND * 7 / 2, "").unwrap();
    let why = told(&mut world, id).unwrap();
    assert!(why.contains('°'), "{why}");
    world.run("history.undo", "{}").unwrap();
    // The last of its way can be another one, and then it stands turned at the end of that.
    let facing = |world: &World, t: i64| {
        let mut kept = kino_evaluate::Kept::default();
        let is = kept.whereabouts(&world.project, id, Time::from_flicks(t));
        is.unwrap().facing
    };
    let after = |world: &World, from: i64| -> Vec<[f64; 3]> {
        let all = (1..80).map(|n| facing(world, from + n * SECOND / 20));
        all.collect()
    };
    let was = after(&world, SECOND * 9 / 2);
    world
        .remove(SECOND * 5 / 2, SECOND * 9 / 2, r#","shots":"delete""#)
        .unwrap();
    let why = told(&mut world, id).unwrap();
    let off = was.iter().zip(after(&world, SECOND * 5 / 2));
    let off = off.map(|(a, b)| {
        let cos = kino_math::dot(*a, b).clamp(-1.0, 1.0);
        kino_math::atan2(kino_math::sqrt(1.0 - cos * cos), cos).to_degrees()
    });
    let off = off.fold(0.0, f64::max);
    let (_, said) = why.rsplit_once("up to ").unwrap();
    let said = said.strip_suffix("° otherwise after that").unwrap();
    let far = (said.parse::<f64>().unwrap() - off).abs();
    assert!(off > 1.0 && far < 10.0, "{off}: {why}");
    world.run("history.undo", "{}").unwrap();
    // What comes after the end of its way does not turn it.
    world.remove(7 * SECOND, 8 * SECOND, "").unwrap();
    assert_eq!(told(&mut world, id), None);
}
