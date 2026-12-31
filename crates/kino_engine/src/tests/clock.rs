//! One thing holds still, or its time goes otherwise, while everything else goes on.

use kino_commands::run_file;
use kino_document::{Field, Files, Is, Json, PlacementId, Project};
use kino_evaluate::{FilmFrames, Kept, end_of, evaluate_film, evaluate_scene, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};

use crate::answer::line;
use crate::tests::here::random::some_command;
use crate::tests::here::{BOX, Dice, World};

const SECOND: i64 = FLICKS_PER_SECOND;
const FRAME: i64 = SECOND / 24;
const NEW: &str =
    r#""take":"tk_00000000000000000000000009","layer":"ly_00000000000000000000000009""#;

/// A box with a path, a size and a color that change, a camera that moves, and others.
fn world() -> World {
    let commands = concat!(
        include_str!("../../../../tests/commands/two-shots.txt"),
        include_str!("../../../../tests/commands/keys.txt"),
        r#"
motion.setValueKey {"of":"$moving","field":"at.s","t":0,"v":[1,1,1]}
motion.setValueKey {"of":"$moving","field":"at.s","t":2822400000,"v":[2,3,1]}
motion.setPointAt {"placement":"$wide","t":0,"p":[0,2.2,14]}
motion.setPointAt {"placement":"$wide","t":2822400000,"p":[4,3,9]}
"#
    );
    let mut world = World::new();
    let files = run_file(&Files::new(), commands).unwrap().files;
    world.project = Project::open(&files).unwrap().0;
    world
}

impl World {
    fn did(&mut self, name: &str, args: &str) {
        let said = self.run(name, args);
        assert!(
            said.get("refused").is_none(),
            "{name} {args}: {}",
            line(&said)
        );
    }

    /// The clock of one of them.
    fn clock(&mut self, id: PlacementId, what: &str) {
        self.did("clock.set", &format!(r#"{{"placement":"{id}",{what}}}"#));
    }

    fn undo(&mut self) {
        self.did("history.undo", "{}");
    }

    /// What a list says about the size of one of them.
    fn sizes(&mut self, id: PlacementId, t: i64) -> Json {
        let said = self.ask("value.overTime", &format!(r#"{{"of":"{id}","t":{t}}}"#));
        let mut all = list(&said, "all").into_iter();
        all.find(|one| one.get("field").and_then(|is| is.is.text()) == Some("at.s"))
            .unwrap()
    }
}

fn at(frame: i64) -> Time {
    Time::from_flicks(frame * FRAME)
}

/// All of one thing in a frame of the scene, and all of what else there is.
fn seen(project: &Project, id: PlacementId, frame: i64) -> [String; 2] {
    let scene = project.placements[&id].0;
    let camera = *project.placements.keys().nth(3).unwrap();
    let is = evaluate_scene(project, scene, Some(camera), at(frame));
    let shapes: Vec<_> = is.all_shapes().collect();
    let (own, others): (Vec<_>, Vec<_>) = is
        .moment
        .all()
        .partition(|one| is.numbers[one.number as usize] == id);
    let own: Vec<_> = own
        .into_iter()
        .map(|one| {
            let shape = shapes.iter().find(|(key, _)| **key == one.mesh);
            (one.place, one.surface, shape)
        })
        .collect();
    assert_eq!(own.len(), 1);
    [
        format!("{own:?}"),
        format!("{others:?} {:?} {:?}", is.moment.camera, is.moment.lights),
    ]
}

/// The first 48 frames.
fn frames(project: &Project, id: PlacementId) -> Vec<[String; 2]> {
    (0..48).map(|frame| seen(project, id, frame)).collect()
}

#[test]
fn it_holds_still_and_goes_on_from_there_while_all_else_goes_on() {
    let mut world = world();
    let id = world.id(BOX);
    let (first, was) = (world.project.to_files(), frames(&world.project, id));
    let hold = format!(
        r#"{{"placement":"{id}","t":{},"len":{}}}"#,
        10 * FRAME,
        4 * FRAME
    );
    world.did("clock.hold", &hold);
    for (n, [own, others]) in frames(&world.project, id).iter().enumerate() {
        let then = if n < 10 { n } else { 10.max(n - 4) };
        assert!(*own == was[then][0], "{n}: {own} {}", was[then][0]);
        assert!(*others == was[n][1], "{n}");
        assert!(n == 0 || (was[n][0] != was[n - 1][0] && was[n][1] != was[n - 1][1]));
        let speed = whereabouts(&world.project, id, at(n as i64)).unwrap().speed;
        assert_eq!(
            speed == 0.0,
            n == 0 || (10..14).contains(&n),
            "{n}: {speed}"
        );
    }
    let held = world.project.to_files();
    world.undo();
    assert!(world.project.to_files() == first && frames(&world.project, id) == was);
    world.did("clock.hold", &hold);
    assert!(world.project.to_files() == held);
    world.clock(id, r#""hold":[]"#);
    assert!(world.project.to_files() == first && frames(&world.project, id) == was);
}

#[test]
fn it_moves_only_every_so_many_frames() {
    let mut world = world();
    let id = world.id(BOX);
    let was = frames(&world.project, id);
    for (step, every, range) in [
        (r#"[{"every":2}]"#.to_string(), 2, 0..48),
        (r#"[{"every":3}]"#.into(), 3, 0..48),
        (
            format!(r#"[{{"every":2,"range":[{SECOND},{}]}}]"#, 2 * SECOND),
            2,
            24..48,
        ),
        (
            format!(r#"[{{"every":3,"range":[{},{}]}}]"#, 7 * FRAME, 16 * FRAME),
            3,
            7..16,
        ),
    ] {
        world.clock(id, &format!(r#""step":{step}"#));
        for (n, [own, others]) in frames(&world.project, id).iter().enumerate() {
            let then = match range.contains(&n) {
                true => n - (n - range.start) % every,
                false => n,
            };
            assert!(*own == was[then][0] && *others == was[n][1], "{step} {n}");
        }
    }
    // It moves as often in a film with more frames.
    world.clock(id, r#""step":[{"every":2}]"#);
    let film = *world.project.films.keys().next().unwrap();
    world.did(
        "film.setFormat",
        &format!(r#"{{"film":"{film}","fps":[60,1]}}"#),
    );
    let all = FilmFrames::of(&world.project, film).unwrap();
    let mut own = Vec::new();
    let mut cameras = Vec::new();
    for n in 0..60 {
        let is = evaluate_film(&world.project, &all, n, 0.0).unwrap().at;
        let mut things = is.moment.all();
        let one = things
            .find(|one| is.numbers[one.number as usize] == id)
            .unwrap();
        own.push(format!("{:?}", one.place));
        cameras.push(format!("{:?}", is.moment.camera));
    }
    own.dedup();
    cameras.dedup();
    assert_eq!((own.len(), cameras.len()), (12, 60));
}

/// One entity and one path ten times, each three frames later than the one before.
#[test]
fn many_do_the_same_one_after_another() {
    let mut world = world();
    let (scene, is) = world.project.placements[&world.id(BOX)].clone();
    let ids: Vec<String> = (0..10).map(|n| format!("pl_{n:025}z")).collect();
    for (n, id) in ids.iter().enumerate() {
        let drop = format!(
            r#"{{"id":"{id}","scene":"{scene}","entity":"{}","p":[0,0,0]}}"#,
            is.entity
        );
        world.did("placement.drop", &drop);
        for (at, p) in ["[0,0,0]", "[5,1,2]", "[9,0,-3]"].iter().enumerate() {
            let t = at as i64 * SECOND;
            let point = format!(
                r#"{{"placement":"{id}","t":{t},"p":{p},"point":"pt_{n:024}{at}a","start":"pt_{n:024}{at}b",{NEW}}}"#
            );
            world.did("motion.setPointAt", &point);
        }
        let id = PlacementId::parse(id).unwrap();
        world.clock(id, &format!(r#""shift":{}"#, 3 * FRAME * n as i64));
    }
    let ids: Vec<PlacementId> = ids
        .iter()
        .map(|id| PlacementId::parse(id).unwrap())
        .collect();
    let first: Vec<_> = (-27..48)
        .map(|n| seen(&world.project, ids[0], n)[0].clone())
        .collect();
    assert!(first[27] != first[30]);
    for (n, id) in ids.iter().enumerate() {
        for frame in 0..48 {
            let own = &seen(&world.project, *id, frame as i64)[0];
            assert!(*own == first[27 + frame - 3 * n], "{n} {frame}");
        }
    }
}

/// Its angles, and where a camera is sharp.
#[test]
fn it_turns_and_focuses_in_its_own_time() {
    let mut world = world();
    let id = world.id(BOX);
    world.did("motion.clear", &format!(r#"{{"placement":"{id}"}}"#));
    for (t, v) in [(0, 0), (SECOND, 90), (2 * SECOND, -30)] {
        let args = format!(r#"{{"of":"{id}","field":"turn.x","t":{t},"v":{v},{NEW}}}"#);
        world.did("motion.setValueKey", &args);
    }
    let camera = *world.project.placements.keys().nth(3).unwrap();
    let scene = world.project.placements[&id].0;
    let motion = world.project.motions.get_mut(&(scene, camera)).unwrap();
    let focus =
        r#"[{"range":[0,2822400000],"distance":{"keys":[{"t":0,"v":2},{"t":2822400000,"v":9}]}}]"#;
    motion.takes[0].layers[0].focus = Json::read(focus, 1).unwrap().to().unwrap();
    let angle = |world: &mut World, t: i64| {
        let said = world.ask(
            "motion.gimbal",
            &format!(r#"{{"placement":"{id}","t":{t}}}"#),
        );
        (said.get("now").cloned(), whole(&said, "worstAt"))
    };
    let was = frames(&world.project, id);
    let (now, worst) = angle(&mut world, SECOND / 2);
    world.clock(id, &format!(r#""shift":{}"#, 5 * FRAME));
    assert_eq!(
        angle(&mut world, SECOND / 2 + 5 * FRAME),
        (now, worst + 5 * FRAME)
    );
    for (n, [own, _]) in frames(&world.project, id).iter().enumerate().skip(5) {
        assert!(*own == was[n - 5][0] && *own != was[n - 4][0], "{n}");
    }
    world.clock(camera, &format!(r#""shift":{}"#, 5 * FRAME));
    let sharp = |world: &World, frame| {
        let is = evaluate_scene(&world.project, scene, Some(camera), at(frame));
        format!("{:?}", is.moment.camera)
    };
    let late = sharp(&world, 25);
    world.undo();
    assert!(late == sharp(&world, 20) && late != sharp(&world, 25));
}

fn list(json: &Json, name: &str) -> Vec<Json> {
    match json.get(name).map(|all| &all.is) {
        Some(Is::List(all)) => all.clone(),
        _ => panic!("{name}: {}", line(json)),
    }
}

fn text(json: &Json, name: &str) -> String {
    json.get(name).unwrap().is.text().unwrap().into()
}

fn whole(json: &Json, name: &str) -> i64 {
    let mut number = 0;
    number
        .read(json.get(name).unwrap().clone(), &mut Vec::new())
        .unwrap();
    number
}

/// The moments in the lists are those of the scene, and those in the files its own.
#[test]
fn a_moment_from_a_list_leads_to_where_it_is() {
    let mut world = world();
    let (id, wide) = (world.id(BOX), world.id(3));
    let rig = format!(
        r#"{{"placement":"{wide}","level":"base","kind":"stay","t":{SECOND},"len":{SECOND},"p":[1,2,3],{NEW}}}"#
    );
    world.did("camera.addSpan", &rig);
    let hold = format!(r#""hold":[{{"at":{},"len":{SECOND}}}]"#, SECOND / 2);
    for (clock, whole_time) in [
        (format!(r#""shift":{SECOND},{hold}"#), true),
        (
            format!(r#""shift":{SECOND},{hold},"step":[{{"every":5}}]"#),
            true,
        ),
        (format!(r#""rate":[1,2],{hold},"step":[]"#), false),
    ] {
        world.clock(id, &clock);
        world.clock(wide, &clock);
        let files = world.project.to_files();
        let of = format!(r#""placement":"{id}""#);
        let points = list(&world.ask("motion.legs", &format!("{{{of}}}")), "points");
        let paths = list(
            &world.ask("motion.path", &format!(r#"{{"placements":["{id}"]}}"#)),
            "paths",
        );
        assert_eq!(points.len(), 3);
        for (point, on_path) in points.iter().zip(list(&paths[0], "points")) {
            let (t, own) = (whole(point, "t"), whole(point, "own"));
            assert_eq!([whole(&on_path, "t"), whole(&on_path, "own")], [t, own]);
            let name = point.get("id").unwrap().is.text().unwrap();
            if !clock.contains("every") {
                let there: [f64; 3] = on_path.get("p").unwrap().clone().to().unwrap();
                let is = whereabouts(&world.project, id, Time::from_flicks(t))
                    .unwrap()
                    .p;
                assert!(
                    length(subtract(is, there)) < 1e-6,
                    "{clock}: {is:?} {there:?}"
                );
            }
            let when = [format!(r#""own":{own}"#), format!(r#""t":{t}"#)];
            for when in &when[..1 + usize::from(whole_time)] {
                let args = format!(r#"{{{of},"point":"{name}",{when}}}"#);
                world.did("motion.setPointTime", &args);
                assert!(world.project.to_files() == files, "{clock}: {args}");
            }
        }

        let keys = list(&world.sizes(id, 0), "keys");
        assert_eq!(keys.len(), 2);
        for key in &keys {
            let t = whole(key, "t");
            if !clock.contains("every") {
                let now = world.sizes(id, t);
                assert_eq!(line(now.get("value").unwrap()), line(key.get("v").unwrap()));
            }
        }

        let args = format!(r#"{{"placement":"{wide}","t":{SECOND}}}"#);
        let said = world.ask("camera.explain", &args);
        let base = list(&said, "levels")
            .into_iter()
            .find(|level| level.get("level").and_then(|is| is.is.text()) == Some("base"));
        let spans = list(&base.unwrap(), "spans");
        let stay = spans
            .iter()
            .find(|one| one.get("kind").and_then(|is| is.is.text()) == Some("stay"));
        let (stay, mut from) = (stay.unwrap(), 0_i64);
        from.read(list(stay, "range")[0].clone(), &mut Vec::new())
            .unwrap();
        let span = whole(stay, "span");
        let args = format!(r#"{{"placement":"{wide}","level":"base","span":{span},"own":{from}}}"#);
        world.did("camera.setRig", &args);
        assert!(world.project.to_files() == files, "{clock}: {args}");
    }
    let t = 5 * SECOND;
    let said = world.ask("clock.of", &format!(r#"{{"placement":"{id}","t":{t}}}"#));
    let hold = &list(&said, "hold")[0];
    // At half the speed, a second later. Half a flick is a whole one already.
    assert_eq!(whole(hold, "t"), 2 * SECOND - 1);
    assert_eq!(whole(&said, "own"), 3 * SECOND / 2);
}

/// Whether it says the moment of the scene or that of its own time: the key that
/// a list has there is the one that changes, also when another one is seen then.
#[test]
fn a_key_from_a_list_is_the_one_that_changes() {
    let [twos, fours] = [2, 4].map(|every| format!(r#""step":[{{"every":{every}}}]"#));
    let back = format!(r#""rate":[-1,1],"shift":{},{fours}"#, 2 * SECOND);
    let hold = format!(r#""hold":[{{"at":{},"len":{SECOND}}}]"#, 3 * FRAME);
    let held = format!(r#""rate":[1,2],{hold},{fours}"#);
    for (clock, frames) in [
        (&fours[..], &[0, 3, 20][..]),
        (&fours, &[0, 3, 48]),
        (&twos, &[10, 11, 12]),
        (&twos, &[0, 1]),
        (r#""rate":[0,1]"#, &[0, 24]),
        (r#""rate":[2,1]"#, &[19, 20]),
        (&back, &[0, 1, 5, 20]),
        (&held, &[2, 3, 4]),
    ] {
        let mut world = world();
        let id = world.id(BOX);
        let args = |more: &str| format!(r#"{{"of":"{id}","field":"at.s",{more}}}"#);
        let shapes = |world: &mut World| -> Vec<(i64, String)> {
            let keys = list(&world.sizes(id, 0), "keys").into_iter();
            keys.map(|key| (whole(&key, "own") / FRAME, text(&key, "shape")))
                .collect()
        };
        world.did("motion.deleteKeys", &args(r#""t":0,"all":true"#));
        for n in frames {
            let key = format!(r#""t":{},"v":[1,{n},1],{NEW}"#, n * FRAME);
            world.did("motion.setValueKey", &args(&key));
        }
        world.clock(id, clock);
        let was = shapes(&mut world);
        assert_eq!(was.iter().map(|key| key.0).collect::<Vec<_>>(), frames);
        for (n, key) in list(&world.sizes(id, 0), "keys").iter().enumerate() {
            for name in ["t", "own"] {
                let when = format!(r#""{name}":{}"#, whole(key, name));
                let shape = format!(r#"{when},"shape":"step""#);
                let mut now = was.clone();
                now[n].1 = "step".into();
                world.did("motion.setKeyShape", &args(&shape));
                assert_eq!(shapes(&mut world), now, "{clock} {when}");
                world.undo();
                now.remove(n);
                world.did("motion.deleteKeys", &args(&when));
                assert_eq!(shapes(&mut world), now, "{clock} {when}");
                world.undo();
            }
        }
        // Two moments are one too many. Where a list has no key it is the one that is seen.
        for (name, more) in [("setKeyShape", r#","shape":"step""#), ("deleteKeys", "")] {
            let both = args(&format!(r#""t":0,"own":0{more}"#));
            let said = line(&world.run(&format!("motion.{name}"), &both));
            assert!(said.contains("only one of them"), "{said}");
        }
        if clock == fours {
            world.did("motion.deleteKeys", &args(&format!(r#""t":{}"#, 2 * FRAME)));
            assert_eq!(shapes(&mut world), was[1..]);
        }
    }
}

#[test]
fn a_scene_ends_when_the_last_one_has_come() {
    let mut world = world();
    let (id, ball) = (world.id(BOX), world.id(2));
    let scene = world.project.placements[&id].0;
    let moving: Vec<PlacementId> = world.project.motions.keys().map(|(_, one)| *one).collect();
    for other in moving.into_iter().filter(|one| *one != id) {
        world.project.motions.remove(&(scene, other));
    }
    let was = end_of(&world.project, scene).flicks();
    assert_eq!(was, 4 * SECOND);
    world.clock(id, &format!(r#""shift":{}"#, 2 * SECOND));
    assert_eq!(end_of(&world.project, scene).flicks(), was + 2 * SECOND);

    let look = format!(r#"{{"placement":"{ball}","kind":"at","target":"{id}",{NEW}}}"#);
    world.did("motion.setFacing", &look);
    let way = |world: &World| {
        whereabouts(&world.project, ball, at(24 * 7))
            .unwrap()
            .facing
    };
    let last = way(&world);
    world.did("placement.delete", &format!(r#"{{"placement":"{id}"}}"#));
    assert!(
        length(subtract(way(&world), last)) < 1e-9,
        "{:?} {last:?}",
        way(&world)
    );
}

/// Every number to its last bit, with what is kept and with nothing.
#[test]
fn what_is_kept_is_what_a_clock_shows_anew() {
    let (mut world, mut dice, mut kept) = (world(), Dice(501), Kept::default());
    let (scene, mut clocks) = (world.project.placements[&world.id(BOX)].0, 0);
    let same = |world: &World, kept: &mut Kept, t: i64| {
        let (t, camera) = (
            Time::from_flicks(t),
            world.project.placements.keys().nth(3).copied(),
        );
        let is = kept.evaluate_scene(&world.project, scene, camera, t);
        let new = evaluate_scene(&world.project, scene, camera, t);
        assert_eq!(format!("{is:?}"), format!("{new:?}"));
        format!("{is:?}")
    };
    for _ in 0..500 {
        let mut time = |far: i64| dice.below((far * SECOND) as usize) as i64;
        let (shift, t, len, now) = (time(4) - 2 * SECOND, time(4), 1 + time(1), time(5));
        let all: Vec<PlacementId> = world.project.placements.keys().copied().collect();
        let Some(id) = dice.pick(&all) else { break };
        let rate = dice.pick(&["[1,2]", "[1,1]", "[-1,1]", "[0,1]"]).unwrap();
        let step = dice.pick(&["[]", r#"[{"every":2}]"#]).unwrap();
        let (name, args) = match dice.below(3) {
            0 => (
                "clock.set",
                format!(r#"{{"placement":"{id}","shift":{shift},"rate":{rate},"step":{step}}}"#),
            ),
            1 => (
                "clock.hold",
                format!(r#"{{"placement":"{id}","t":{t},"len":{len}}}"#),
            ),
            _ => match some_command(&world.project, &mut dice) {
                Some((name, args)) if !name.contains("delete") => (name, args),
                _ => continue,
            },
        };
        let done = world.run(name, &args).get("changed").is_some();
        clocks += usize::from(done && name.starts_with("clock"));
        if world.project.scenes.contains_key(&scene) {
            same(&world, &mut kept, now);
        }
    }
    assert!(clocks > 200, "{clocks}");
}

#[test]
fn the_same_moment_is_the_same_whatever_was_asked_before() {
    let mut world = world();
    let (id, floor) = (world.id(BOX), world.id(0));
    let more = r#""rate":[3,7],"hold":[{"at":352800000,"len":705600000}],"step":[{"every":2}]"#;
    world.clock(id, more);
    // One that only has a clock stands still like any other.
    world.clock(floor, more);
    let scene = world.project.placements[&id].0;
    let mut kept = Kept::default();
    let mut ask = |n: usize| {
        let is = kept.evaluate_scene(&world.project, scene, None, at(n as i64));
        let is_floor = |number: u32| is.numbers[number as usize] == floor;
        assert!(is.moment.still.iter().any(|one| is_floor(one.number)));
        assert!(!is.moment.things.iter().any(|one| is_floor(one.number)));
        format!("{is:?}")
    };
    let all: Vec<String> = (0..240).map(&mut ask).collect();
    for n in 0..240 {
        // 77 and 240 have no factor in common, so every one of them comes.
        let n = n * 77 % 240;
        assert!(ask(n) == all[n], "{n}");
    }
}
