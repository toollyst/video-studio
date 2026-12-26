//! Following something, and what every other command makes of that.

use kino_document::{Follow, Layer, PlacementId, Project};
use kino_evaluate::Kept;
use kino_math::{FLICKS_PER_SECOND, Time, add, cos, dot, length, subtract};

use crate::commands::follow::all_of;
use crate::envelope::Code;
use crate::random::{Dice, some_args};
use crate::rig_tests::{TIMES, near, world};
use crate::tests::World;
use crate::{about, set_of};

const SECOND: i64 = FLICKS_PER_SECOND;
const BOX: usize = 1;
const BALL: usize = 2;

/// The ball and the camera move too.
const ALL_MOVE: &str = r#"
motion.setPointAt {"placement":"$wide","t":0,"p":[0,2.2,14]}
motion.setPointAt {"placement":"$wide","t":2822400000,"p":[3,2.5,9]}
"#;

impl World {
    fn follow(&mut self, args: &str) -> Result<(), crate::Refusal> {
        let n = self.steps().0;
        let new = format!(r#""take":"tk_{n:026}","layer":"ly_{n:026}""#);
        let args = format!(r#"{{"placement":"{}",{args},{new}}}"#, self.wide());
        self.run("camera.follow", &args).map(|_| ())
    }

    fn camera(&mut self, name: &str, args: &str) {
        let args = format!(r#"{{"placement":"{}",{args}}}"#, self.wide());
        self.run(name, &args)
            .unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
    }

    fn layer(&self) -> &Layer {
        let (scene, _) = self.project.placements[&self.wide()];
        &self.project.motions[&(scene, self.wide())].layers()[0]
    }

    fn followed(&self) -> Vec<Follow> {
        all_of(&mut self.layer().clone())
            .map(|one| one.clone())
            .collect()
    }

    /// Why the camera is not where somebody said, if so.
    fn left_out(&self, t: i64) -> Vec<String> {
        let scene = self.project.placements[&self.wide()].0;
        let mut kept = Kept::default();
        let through = kino_evaluate::Through::Camera(Some(self.wide()));
        let is = kept.evaluate_scene(&self.project, scene, through, Time::from_flicks(t));
        let all = is.left_out.into_iter();
        all.filter(|(id, _)| *id == self.wide())
            .map(|(_, why)| why)
            .collect()
    }
}

#[test]
fn whatever_it_follows_next_it_stays_where_it_is() {
    let mut dice = Dice(6);
    for round in 0..300 {
        let mut world = world(ALL_MOVE);
        for t in [0, 1, 3] {
            let args = format!(
                r#"{{"placement":"{}","t":{},"p":{},"point":{},"start":{},"take":{},"layer":{}}}"#,
                world.number(BALL),
                t * SECOND,
                dice.point(),
                dice.id("pt"),
                dice.id("pt"),
                dice.id("tk"),
                dice.id("ly"),
            );
            world.run("motion.setPointAt", &args).unwrap();
        }
        let (a, b) = (world.number(BOX), world.number(BALL));
        let t = SECOND / 4 + dice.below(80) as i64 * SECOND / 24;
        if round % 2 == 0 {
            world.camera(
                "motion.setFacing",
                &format!(r#""kind":"at","target":"{a}""#),
            );
        }
        let when = ["late", "exact", "early"].get(round % 4);
        if let Some(when) = when {
            let side = ["back", "left", "right", "front", ""][dice.below(5)];
            let soft = dice.below(30) as f64 / 10.0;
            let limit = ["null", "0.4", "2"][dice.below(3)];
            let args = format!(
                r#""target":"{a}","side":"{side}","distance":{},"offset":[0.5,1.5,1],"soft":{soft},"when":"{when}","limit":{limit}"#,
                2 + dice.below(9)
            );
            world.follow(&args).unwrap();
        }
        let next = match round % 3 {
            0 => r#""kind":"world""#.into(),
            other => format!(
                r#""target":"{b}","soft":{},"when":"{}"{}"#,
                dice.below(3),
                ["late", "exact", "early"][dice.below(3)],
                [r#","part":"door""#, ""][other - 1]
            ),
        };
        // So far a part is where the whole of it is, and that is said.
        let said = match round % 3 {
            1 => vec!["it follows the whole of it, and not the part yet".to_string()],
            _ => Vec::new(),
        };
        let was = world.eye(t);
        let before = [t - 1, t / 2].map(|t| world.eye(t));
        let args = format!(r#""fromHere":true,"t":{t},{next}"#);
        let text = format!("{round}: {args}");
        world
            .follow(&args)
            .unwrap_or_else(|why| panic!("{text}: {why:?}"));
        assert_eq!(world.left_out(t), said, "{text}");
        assert!(before == [t - 1, t / 2].map(|t| world.eye(t)), "{text}");
        let is = world.eye(t);
        near(is[0], was[0], 1e-4);
        assert!(dot(is[1], was[1]) > cos(0.05_f64.to_radians()), "{text}");
        // When it is not to stay there, it goes there from where it was.
        world.run("history.undo", "{}").unwrap();
        let args = match round % 3 {
            0 => format!(r#"{args},"offset":[9,9,9]"#),
            _ => format!(r#"{args},"side":"left","distance":3"#),
        };
        world.follow(&args).unwrap();
        for t in [t, t + 1] {
            near(world.eye(t)[0], was[0], 1e-4);
        }
        assert!(length(subtract(world.eye(t + SECOND)[0], was[0])) > 1e-3);
    }
}

#[test]
fn a_camera_that_follows_turns_where_it_is() {
    let mut world = world("");
    let target = world.number(BOX);
    for how in [r#""side":"back","distance":6"#, ""] {
        let comma = if how.is_empty() { "" } else { "," };
        world
            .follow(&format!(r#""target":"{target}"{comma}{how}"#))
            .unwrap();
        world
            .follow(&format!(
                r#""kind":"world","fromHere":true,"t":{}"#,
                3 * SECOND
            ))
            .unwrap();
        let was = TIMES.map(|t| world.eye(t));
        world.camera("placement.rotate", r#""e":[0,-40,0]"#);
        for (t, [p, facing]) in TIMES.into_iter().zip(was) {
            let is = world.eye(t);
            assert_eq!(is[0], p);
            assert!((dot(is[1], facing) - cos(40_f64.to_radians())).abs() < 1e-9);
        }
        world.undo_all();
    }
}

#[test]
fn whoever_has_another_time_also_stays_where_it_is() {
    let late = r#""shift":352800000,"rate":[3,2]"#;
    let waits = r#""hold":[{"at":705600000,"len":705600000}],"step":[{"every":3}]"#;
    for clock in [late, waits] {
        let mut world = world(ALL_MOVE);
        let (a, b) = (world.number(BOX), world.number(BALL));
        world.camera("clock.set", clock);
        let args = format!(r#""target":"{a}","side":"back","distance":6,"soft":1"#);
        world.follow(&args).unwrap();
        let t = 2 * SECOND + SECOND / 7;
        let (was, before) = (world.eye(t)[0], world.eye(SECOND));
        let args = format!(r#""target":"{b}","fromHere":true,"t":{t}"#);
        world.follow(&args).unwrap();
        near(world.eye(t)[0], was, 1e-4);
        assert_eq!(world.eye(SECOND), before);
        let last = world.eye(9 * SECOND)[0];
        world.camera("motion.setPointAt", &format!(r#""t":{t},"p":[1,2,3]"#));
        near(world.eye(t)[0], [1.0, 2.0, 3.0], 1e-5);
        world.run("history.undo", "{}").unwrap();
        // What it followed first stops being that where the other one begins.
        let begins = world.layer().position.as_ref().unwrap().spans[0].range.from;
        let clock = &world.project.placements[&world.wide()].1.clock;
        let [begins, _] = clock.during([begins, Time::from_flicks(i64::MAX)]);
        let end = world.eye(begins - 1)[0];
        world
            .run(
                "placement.delete",
                &format!(r#"{{"placement":"{b}","t":0}}"#),
            )
            .unwrap();
        near(world.eye(9 * SECOND)[0], last, 1e-5);
        world
            .run(
                "placement.delete",
                &format!(r#"{{"placement":"{a}","t":0}}"#),
            )
            .unwrap();
        near(world.eye(SECOND)[0], end, 1e-5);
        assert!(world.left_out(SECOND).is_empty());
    }
    for (clock, why) in [("[-1,1]", "runs back"), ("[0,1]", "stands still")] {
        let mut world = world(ALL_MOVE);
        world.camera("clock.set", &format!(r#""rate":{clock}"#));
        let args = format!(r#""target":"{}","t":{SECOND}"#, world.number(BOX));
        let was = world.eye(SECOND)[0];
        world.follow(&args).unwrap();
        near(world.eye(SECOND)[0], was, 1e-4);
        let refused = world
            .follow(&format!(r#"{args},"fromHere":true"#))
            .unwrap_err();
        assert!(refused.say.contains(why), "{refused:?}");
    }
}

#[test]
fn what_begins_while_it_holds_still_changes_nothing_before() {
    let frame = SECOND / 24;
    let long = r#""hold":[{"at":705600000,"len":1411200000}]"#;
    let short = r#""hold":[{"at":705600000,"len":117600000}]"#;
    let slow = r#""rate":[2,3],"hold":[{"at":470400000,"len":117600000}]"#;
    let step = r#""step":[{"every":3}]"#;
    let both = r#""step":[{"every":3}],"hold":[{"at":735000000,"len":235200000}]"#;
    // The frame where it is said, and the last one that is as it was.
    for (clock, at, last) in [
        (long, 48, 72),
        (short, 24, 24),
        (short, 26, 28),
        (short, 28, 28),
        (slow, 24, 24),
        (slow, 27, 28),
        (step, 48, 48),
        (step, 50, 51),
        (both, 27, 27),
        (both, 28, 36),
    ] {
        for to_ball in [false, true] {
            let mut world = world(ALL_MOVE);
            let (a, b) = (world.number(BOX), world.number(BALL));
            world.camera("clock.set", clock);
            let args = format!(r#""target":"{a}","side":"back","distance":6,"soft":1"#);
            world.follow(&args).unwrap();
            let row = |world: &World| {
                (0..last + 2)
                    .map(|n| world.eye(n * frame))
                    .collect::<Vec<_>>()
            };
            let was = row(&world);
            let next = match to_ball {
                true => format!(r#""target":"{b}""#),
                false => r#""kind":"world""#.into(),
            };
            let from_here = |at: i64| format!(r#"{next},"fromHere":true,"t":{}"#, at * frame);
            world.follow(&from_here(at)).unwrap();
            let (is, text) = (row(&world), format!("{clock} at {at}, {next}"));
            assert!(is[..at as usize] == was[..at as usize], "{text}");
            for n in at..=last {
                near(is[n as usize][0], was[n as usize][0], 1e-4);
            }
            let after = last as usize + 1;
            assert!(
                length(subtract(is[after][0], was[after][0])) > 1e-3,
                "{text}"
            );
            for t in [-1, 1] {
                near(world.eye(last * frame + t)[0], was[last as usize][0], 1e-4);
            }
        }
    }
    // The same place again is the same one, but not where it begins to hold still.
    let mut world = world(ALL_MOVE);
    world.camera("clock.set", long);
    for (at, count) in [(48, 1), (72, 1), (24, 2), (30, 2), (24, 2)] {
        let target = world.number([BOX, BALL][at / 2 % 2]);
        let args = format!(
            r#""target":"{target}","fromHere":true,"t":{}"#,
            at as i64 * frame
        );
        world.follow(&args).unwrap();
        assert_eq!(world.followed().len(), count, "{at}");
    }
}

#[test]
fn every_change_of_what_is_followed_can_be_taken_back() {
    let (mut world, mut dice) = (world(ALL_MOVE), Dice(9));
    let first = world.project.to_files();
    let path = world.layer().clone();
    let one = about().find(|one| one.name == "camera.follow").unwrap();
    let (mut done, mut refused) = (0, 0);
    let mut codes = Vec::new();
    while done < 1000 {
        let args = some_args(one, &world.project, &mut dice, 0).unwrap();
        let at = args.find("\"pl_").unwrap() + 1;
        let args = format!("{}{}{}", &args[..at], world.wide(), &args[at + 29..]);
        let before = world.project.clone();
        match world.run("camera.follow", &args) {
            Ok(_) => done += 1,
            Err(why) => {
                assert!(world.project == before && !why.say.is_empty(), "{args}");
                codes.push(why.code);
                refused += 1;
            }
        }
        if dice.below(50) == 0 {
            let files = world.project.to_files();
            assert!(Project::open(&files).unwrap().0.to_files() == files);
        }
        // As many as there are, it follows nothing in the end, and its path is as it was.
        if dice.below(100) == 0 {
            let steps = world.steps().0;
            while !world.followed().is_empty() {
                let left = world.layer().position.as_ref().unwrap().spans.len();
                let span = left.checked_sub(1).map(|n| format!(r#","span":{n}"#));
                let args = format!(r#""kind":"off"{}"#, span.unwrap_or_default());
                world.follow(&args).unwrap();
            }
            assert!(*world.layer() == path);
            while world.steps().0 > steps {
                world.run("history.undo", "{}").unwrap();
            }
        }
    }
    let known = [
        Code::BadValue,
        Code::UnknownId,
        Code::OutOfRange,
        Code::Cycle,
    ];
    assert!(refused > 100 && codes.iter().all(|code| known.contains(code)));
    world.undo_all();
    assert!(world.project.to_files() == first);
}

/// A command, the code, and what is said. `$` is the camera, `$box` the box, and `$none` nothing.
const REFUSED: &str = r##"
"target":"$" | BadValue | itself
"target":"$none" | UnknownId | no placement
"soft":1 | BadValue | "target" is missing
"kind":"drag","target":"$box" | BadValue | drag
"target":"$box","side":"above" | BadValue | the side "above"
"target":"$box","when":"soon" | BadValue | the when "soon"
"target":"$box","soft":-1 | OutOfRange | soft
"target":"$box","limit":-1 | OutOfRange | limit
"target":"$box","distance":-1 | OutOfRange | distance
"target":"$box","fromHere":true | BadValue | t
"target":"$box","fromHere":true,"t":0,"blend":-1 | OutOfRange | blend
"target":"$box","blend":5 | BadValue | change over
"target":"$box","span":0 | UnknownId | span
"target":"$box","span":0,"fromHere":true,"t":0 | BadValue | not both
"kind":"world" | BadValue | from a moment on
"kind":"world","target":"$box","fromHere":true,"t":0 | BadValue | no "target"
"kind":"off" | UnknownId | does not follow
"##;

#[test]
fn what_cannot_be_followed_is_refused() {
    let mut world = world(ALL_MOVE);
    let ids = [world.number(BOX), world.wide(), PlacementId::default()];
    for line in REFUSED.trim().lines() {
        let [args, code, say] = line.split(" | ").collect::<Vec<_>>()[..] else {
            panic!("{line}")
        };
        let args = args.replace("$box", &ids[0].to_string());
        let args = args.replace("$none", &ids[2].to_string());
        let args = args.replace("\"$\"", &format!("\"{}\"", ids[1]));
        let why = world.follow(&args).unwrap_err();
        let is = (format!("{:?}", why.code), why.say.contains(say));
        assert_eq!(is, (code.to_string(), true), "{line}: {why:?}");
    }
}

#[test]
fn other_commands_know_that_it_follows_something() {
    let mut world = world(ALL_MOVE);
    let target = world.number(BOX);
    let args = format!(r#""target":"{target}","side":"back","distance":6,"soft":1,"limit":0.5"#);
    world.follow(&args).unwrap();
    world
        .follow(&format!(
            r#""kind":"world","fromHere":true,"t":{}"#,
            3 * SECOND
        ))
        .unwrap();
    let file = world.project.to_files();

    // A hand puts it somewhere: it follows from there, and gets no point that nobody sees.
    let mut dice = Dice(3);
    for _ in 0..50 {
        let (p, t) = (dice.point(), dice.below(96) as i64 * SECOND / 24);
        let args = format!(r#""t":{t},"p":{p},"point":{}"#, dice.id("pt"));
        world.camera("motion.setPointAt", &args);
        let p: Vec<f64> = p
            .trim_matches(['[', ']'])
            .split(',')
            .map(|x| x.parse().unwrap())
            .collect();
        near(world.eye(t)[0], [p[0], p[1], p[2]], 1e-5);
        let path = world
            .layer()
            .position
            .as_ref()
            .unwrap()
            .path
            .as_ref()
            .unwrap();
        assert_eq!(path.points.len(), 2);
        world.run("history.undo", "{}").unwrap();
    }
    assert!(world.project.to_files() == file);

    // Where it stays in the world goes along with the rest of it, and what is beside another
    // stays there.
    let was = TIMES.map(|t| world.eye(t)[0]);
    let from = *world.project.placements[&world.wide()]
        .1
        .at
        .p
        .fixed()
        .unwrap();
    let to = add(from, [4.0, 1.0, -2.0]);
    world.camera("placement.move", &format!(r#""p":{to:?}"#));
    near(
        world.eye(4 * SECOND)[0],
        add(was[4], [4.0, 1.0, -2.0]),
        1e-5,
    );
    near(world.eye(SECOND)[0], was[2], 1e-5);
    world.run("history.undo", "{}").unwrap();
    let half = 0.5_f64.sqrt();
    world.camera("placement.rotate", &format!(r#""q":[0,{half},0,{half}]"#));
    let [x, y, z] = subtract(was[4], from);
    near(world.eye(4 * SECOND)[0], add(from, [z, y, -x]), 1e-5);
    world.run("history.undo", "{}").unwrap();

    // Into something that is turned and twice as large, and out again.
    let ball = world.number(BALL);
    let set = format!(r#"{{"placement":"{ball}","q":[0,0.6,0,0.8]}}"#);
    world.run("placement.rotate", &set).unwrap();
    let set = format!(r#"{{"placement":"{ball}","s":[2,2,2]}}"#);
    world.run("placement.scale", &set).unwrap();
    for side in ["back", ""] {
        world
            .follow(&format!(r#""side":"{side}","offset":[0.5,1,6]"#))
            .unwrap();
        let was = TIMES.map(|t| world.eye(t)[0]);
        for parent in [format!("\"{ball}\""), "null".into()] {
            world.camera(
                "placement.setParent",
                &format!(r#""parent":{parent},"t":{SECOND}"#),
            );
            near(world.eye(4 * SECOND)[0], was[4], 1e-5);
            if side.is_empty() {
                near(world.eye(SECOND)[0], was[2], 1e-5);
            }
        }
    }
}

#[test]
fn whoever_followed_what_is_gone_stands_where_it_was_last() {
    let mut world = world(ALL_MOVE);
    let (a, b) = (world.number(BOX), world.number(BALL));
    let args = format!(r#""target":"{a}","side":"back","distance":6,"soft":1,"limit":0.5"#);
    world.follow(&args).unwrap();
    let args = format!(r#""target":"{b}","fromHere":true,"t":{}"#, 2 * SECOND);
    world.follow(&args).unwrap();
    let args = format!(
        r#""target":"{a}","fromHere":true,"t":{},"side":"left","distance":2"#,
        3 * SECOND
    );
    world.follow(&args).unwrap();
    let files = world.project.to_files();
    let (between, end) = (world.eye(5 * SECOND / 2), world.eye(9 * SECOND));
    let last = world.eye(2 * SECOND - 1)[0];
    let args = format!(r#"{{"placement":"{a}","t":0}}"#);
    world.run("placement.delete", &args).unwrap();
    assert!(world.project.broken().is_empty());
    let all = world.followed();
    assert!(
        all.iter()
            .filter(|one| one.target.placement.is_none())
            .count()
            == 2
    );
    assert!(all.iter().all(|one| one.side.is_empty()) && all[0].soft == 1.0);
    near(world.eye(SECOND)[0], last, 1e-5);
    near(world.eye(5 * SECOND / 2)[0], between[0], 1e-9);
    near(world.eye(9 * SECOND)[0], end[0], 1e-5);
    assert!(world.left_out(SECOND).is_empty());
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == files);
}

#[test]
fn a_set_brings_its_own_to_be_followed() {
    let mut from = world(ALL_MOVE);
    let args = format!(
        r#""target":"{}","side":"back","distance":6"#,
        from.number(BOX)
    );
    from.follow(&args).unwrap();
    let scene = *from.project.scenes.keys().next().unwrap();
    let set = set_of(&from.project, scene).unwrap();
    let mut world = World::new();
    let args = format!(
        r#"{{"scene":"{scene}","set":{},"seed":"sd_01kdvdna01e008000000000001"}}"#,
        set.text
    );
    world.run("scene.applySet", &args).unwrap();
    let mut motions = world.project.motions.values();
    let follows =
        |motion: &&kino_document::Motion| motion.layers().iter().any(kino_evaluate::follows);
    let motion = motions.find(follows).unwrap();
    let mut layer = motion.layers()[0].clone();
    let target = all_of(&mut layer).next().unwrap().target.placement.unwrap();
    assert!(target != from.number(BOX));
    let at = &world.project.placements[&target].1;
    assert_eq!(world.project.entities[&at.entity].name, "Box");
    let time = Time::from_flicks(SECOND);
    let is = Kept::default().whereabouts(&world.project, motion.placement, time);
    near(is.unwrap().p, from.eye(SECOND)[0], 1e-9);
}

#[test]
fn who_waits_for_whom_is_seen_before_it_is_so() {
    let mut world = world("");
    let (car, camera) = (world.number(BOX), world.wide());
    let look = format!(r#"{{"placement":"{car}","kind":"at","target":"{camera}"}}"#);
    let go = |world: &mut World, more: &str| world.follow(&format!(r#""target":"{car}"{more}"#));
    // Behind a car that looks at it: nobody could say where that is.
    go(&mut world, r#","side":"back","distance":5"#).unwrap();
    let why = world.run("motion.setFacing", &look).unwrap_err();
    assert_eq!(why.code, Code::Cycle, "{why:?}");
    world.follow(r#""side":"""#).unwrap();
    world.run("motion.setFacing", &look).unwrap();
    assert!(world.left_out(SECOND).is_empty());
    assert_eq!(
        world.follow(r#""side":"left""#).unwrap_err().code,
        Code::Cycle
    );
    // Each other, and also when that is at other times.
    for more in ["", r#","fromHere":true,"t":70560000000"#] {
        let args = format!(r#"{{"placement":"{car}","target":"{camera}","side":""{more}}}"#);
        let why = world.run("camera.follow", &args).unwrap_err();
        assert_eq!(why.code, Code::Cycle, "{why:?}");
    }
}
