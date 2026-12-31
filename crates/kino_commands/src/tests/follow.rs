//! Following something, and what every other command makes of that.

use kino_document::{Files, Follow, Layer, PlacementId, Project};
use kino_evaluate::{Kept, apply, undone};
use kino_math::{FLICKS_PER_SECOND, Time, add, cos, dot, length, pow, subtract};

use crate::commands::follow::all_of;
use crate::envelope::Code;
use crate::tests::World;
use crate::tests::random::{Dice, some_args};
use crate::tests::rig::{TIMES, near, world};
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
"target":"$box","side":"above" | BadValue | "side" cannot be "above"
"target":"$box","when":"soon" | BadValue | "when" cannot be "soon"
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

/// Nobody sees a hundredth of a millimeter.
const SEEN: f64 = 1e-5;
const FLOOR: usize = 0;
const TURNED: [f64; 4] = [0.3, 0.5, -0.2, 0.7];

/// The floor and the ball move, lean and are stretched, and the camera comes late after the box.
fn late(lines: &str, size: [f64; 3]) -> (World, [PlacementId; 3]) {
    let mut world = world(&format!("{ALL_MOVE}{lines}\n"));
    let all = [FLOOR, BOX, BALL].map(|n| world.number(n));
    world.leans(all[0], TURNED, size);
    world.leans(all[2], TURNED, size);
    let args = format!(r#""target":"{}","soft":1"#, all[1]);
    world.follow(&args).unwrap();
    (world, all)
}

impl World {
    fn leans(&mut self, one: PlacementId, q: [f64; 4], s: [f64; 3]) {
        for (t, p) in [(1, [4.0, 1.0, -3.0]), (3, [-5.0, 2.5, 6.0])] {
            let (n, new, t) = (self.steps().0, self.new_ids(), t * SECOND);
            let new = format!(r#"{new},"point":"pt_{n:025}1","start":"pt_{n:025}2""#);
            let args = format!(r#"{{"placement":"{one}","t":{t},"p":{p:?}{new}}}"#);
            self.run("motion.setPointAt", &args).unwrap();
        }
        let q = format!(r#"{{"placement":"{one}","q":{q:?}}}"#);
        self.run("placement.rotate", &q).unwrap();
        let s = format!(r#"{{"placement":"{one}","s":{s:?}}}"#);
        self.run("placement.scale", &s).unwrap();
    }

    fn spot(&self, one: PlacementId, t: i64) -> [f64; 3] {
        let is = Kept::default().whereabouts(&self.project, one, Time::from_flicks(t));
        is.unwrap().p
    }

    /// How far all of these are at `t` from where they were, once that is done there.
    fn pushed(&mut self, all: &[PlacementId], t: i64, name: &str, args: &str) -> f64 {
        let was: Vec<_> = all.iter().map(|one| self.spot(*one, t)).collect();
        let args = format!(r#"{{"t":{t},"placement":{args}}}"#);
        self.run(name, &args).unwrap();
        let far = |(one, was): (&_, _)| length(subtract(self.spot(*one, t), was));
        all.iter().zip(was).map(far).fold(0.0, f64::max)
    }

    /// A path that is added to where the camera is. Between two of its points something uneven is
    /// not as far on its way.
    fn adds(&mut self) {
        let layer = r#""ly_00000000000000000000000088""#;
        self.camera("layer.add", &format!(r#""layer":{layer},"mode":"add""#));
        for (n, p) in [[0.0; 3], [1.0, 1.0, -1.0], [-1.0, 0.0, 0.0]]
            .iter()
            .enumerate()
        {
            let t = n as i64 * 3 * SECOND / 2;
            let args = format!(r#""t":{t},"p":{p:?},"point":"pt_{n:026}","into":{layer}"#);
            self.camera("motion.setPointAt", &args);
        }
    }

    /// The same when the camera goes along with that, or by itself.
    fn joined(&mut self, to: Option<PlacementId>, t: i64) -> f64 {
        let (to, wide) = (to.map(|to| format!(r#""{to}""#)), self.wide());
        let args = format!(r#""{wide}","parent":{}"#, to.unwrap_or("null".into()));
        self.pushed(&[wide], t, "placement.setParent", &args)
    }

    fn is_one_step(&mut self, before: &Files) {
        let after = self.project.to_files();
        self.run("history.undo", "{}").unwrap();
        assert!(self.project.to_files() == *before);
        self.run("history.redo", "{}").unwrap();
        assert!(self.project.to_files() == after);
    }
}

#[test]
fn whoever_comes_late_stays_where_it_is_when_it_goes_along_with_that() {
    for t in [SECOND, 0] {
        let (mut world, [_, target, _]) = late("", [1.0; 3]);
        let (was, before) = (world.followed(), world.project.to_files());
        let far = world.joined(Some(target), t);
        assert!(far < SEEN, "{far} at {t}");
        world.is_one_step(&before);
        // Only from where it follows is said anew. In there it is not late any more.
        let mut is = world.followed();
        is[0].offset = was[0].offset;
        assert_eq!(is, was);
        let away = |t| length(subtract(world.eye(t)[0], world.spot(target, t)));
        assert!((away(t) - away(2 * SECOND)).abs() < SEEN, "{t}");
    }
}

#[test]
fn whoever_comes_late_stays_where_it_is_when_it_is_let_go() {
    for is_deleted in [false, true] {
        let (mut world, [floor, ..]) = late("", [2.0, 0.5, 3.0]);
        world.joined(Some(floor), 0);
        let before = world.project.to_files();
        let (wide, gone) = (world.wide(), format!(r#""{floor}""#));
        let far = match is_deleted {
            true => world.pushed(&[wide], SECOND, "placement.delete", &gone),
            false => world.joined(None, SECOND),
        };
        assert!(far < SEEN, "{far}, deleted: {is_deleted}");
        assert!(world.project.broken().is_empty());
        world.is_one_step(&before);
    }
}

#[test]
fn who_follow_each_other_stay_when_what_they_go_along_with_is_gone() {
    // Each follows the next one. Who follows is before or after that, or goes along with it. With
    // three of them the first can only be right once the one in the middle is.
    let rows: [(&[usize], _); 4] = [
        (&[3, BOX], FLOOR),
        (&[BOX, 3], FLOOR),
        (&[3, BOX], BOX),
        (&[BALL, 3, BOX], FLOOR),
    ];
    // Also when the first one does so in a layer that is switched off by then.
    for (n, (row, with)) in rows.into_iter().chain(rows).enumerate() {
        let mut world = world(ALL_MOVE);
        let with = world.number(with);
        let row: Vec<_> = row.iter().map(|n| world.number(*n)).collect();
        let all: Vec<_> = row.iter().copied().filter(|id| *id != with).collect();
        if all.len() > 1 {
            world.leans(with, TURNED, [2.0, 0.5, 3.0]);
        }
        for two in row.windows(2) {
            let (one, other, new) = (two[0], two[1], world.new_ids());
            let args = format!(r#"{{"placement":"{one}","target":"{other}","soft":1{new}}}"#);
            world.run("camera.follow", &args).unwrap();
        }
        for one in &all {
            let args = format!(r#"{{"placement":"{one}","parent":"{with}"}}"#);
            world.run("placement.setParent", &args).unwrap();
        }
        let (scene, first) = (world.project.placements[&with].0, row[0]);
        let layer = world.project.motions[&(scene, first)].layers()[0].id;
        let turn = |world: &mut World, on: bool| {
            let args = format!(r#"{{"placement":"{first}","layer":"{layer}","on":{on}}}"#);
            world.run("layer.set", &args).unwrap();
        };
        let was = world.spot(first, SECOND);
        turn(&mut world, n < rows.len());
        let far = world.pushed(&all, SECOND, "placement.delete", &format!(r#""{with}""#));
        turn(&mut world, true);
        let far = far.max(length(subtract(world.spot(first, SECOND), was)));
        assert!(far < SEEN, "{far} in {n}: {row:?} {with}");
    }
}

#[test]
fn whoever_comes_late_after_it_or_along_with_it_also_stays() {
    // The camera goes along with the ball or by itself, and comes late after the box or the ball.
    for (along, after) in [(true, BOX), (false, BALL)] {
        for how in ["join", "leave", "delete"] {
            let mut world = world(ALL_MOVE);
            let [floor, target, ball] = [FLOOR, BOX, BALL].map(|n| world.number(n));
            world.leans(floor, TURNED, [2.0, 0.5, 3.0]);
            let args = format!(r#""target":"{}","soft":1"#, world.number(after));
            world.follow(&args).unwrap();
            if along {
                world.joined(Some(ball), 0);
            }
            let goes = |with: PlacementId| format!(r#""{ball}","parent":"{with}""#);
            if how != "join" {
                world.pushed(&[], 0, "placement.setParent", &goes(floor));
            }
            let before = world.project.to_files();
            let all = [ball, world.wide()];
            let far = match how {
                "join" => world.pushed(&all, SECOND, "placement.setParent", &goes(target)),
                "leave" => {
                    let args = format!(r#""{ball}","parent":null"#);
                    world.pushed(&all, SECOND, "placement.setParent", &args)
                }
                _ => world.pushed(&all, SECOND, "placement.delete", &format!(r#""{floor}""#)),
            };
            assert!(far < SEEN, "{far}: {how}, along: {along}");
            world.is_one_step(&before);
        }
    }
}

#[test]
fn what_is_added_to_where_it_follows_does_not_push_it() {
    for frame in [0, 17, 36, 47, 59, 72] {
        let mut world = world("");
        let [floor, target] = [FLOOR, BOX].map(|n| world.number(n));
        world.leans(floor, TURNED, [1.0, 3.0, 1.0]);
        let args = format!(r#""target":"{target}","when":"exact","offset":[0,0.5,3]"#);
        world.follow(&args).unwrap();
        world.adds();
        let far = world.joined(Some(floor), frame * SECOND / 24);
        assert!(far < SEEN, "{far} at {frame}");
    }
}

#[test]
fn all_that_wait_for_it_stay_too() {
    let (mut dice, mut count) = (Dice(45), [0; 3]);
    for round in 0..120 {
        // Each goes along with one before it in this row, and follows and looks at others there.
        let mut world = world("");
        let mut row = [0, 1, 2, 3, 4].map(|n| world.number(n));
        for n in (1..row.len()).rev() {
            row.swap(n, dice.below(n + 1));
        }
        let mut needed = Vec::new();
        for (n, one) in row.into_iter().enumerate() {
            // Stretched to one side only, a camera and what looks at something cannot be as before
            // for what goes along with them. How it is turned along its path is not promised.
            let size = pow(10.0, dice.number() / 40.0);
            world.leans(one, [0; 4].map(|_: i32| dice.number()), [size; 3]);
            let turn = match dice.pick(&row[..n]).filter(|_| dice.below(3) == 0) {
                Some(at) => {
                    needed.push(at);
                    format!(r#""at","target":"{at}""#)
                }
                None => r#""stand""#.into(),
            };
            let args = format!(r#"{{"placement":"{one}","kind":{turn}}}"#);
            world.run("motion.setFacing", &args).unwrap();
            if let Some(with) = dice.pick(&row[..n]).filter(|_| dice.below(2) == 0) {
                let args = format!(r#""{one}","parent":"{with}""#);
                world.pushed(&[], 0, "placement.setParent", &args);
            }
            if let Some(after) = dice.pick(&row[..n]).filter(|_| dice.below(4) > 0) {
                let args = format!(
                    r#"{{"placement":"{one}","target":"{after}","when":"{}","side":"{}","distance":{},"soft":{}{}}}"#,
                    ["late", "early", "exact"][dice.below(3)],
                    ["", "back", "front", "left", "right"][dice.below(5)],
                    2 + dice.below(9),
                    dice.below(31) as f64 / 10.0,
                    world.new_ids(),
                );
                world.run("camera.follow", &args).unwrap();
                needed.push(after);
            }
        }
        let (t, before) = (
            dice.below(97) as i64 * SECOND / 24,
            world.project.to_files(),
        );
        let parent = |id| world.project.placements[id].1.parent.clone();
        let goes: Vec<_> = row.iter().filter(|id| parent(id).is_some()).collect();
        let free = row[..4].iter().filter(|id| !needed.contains(*id));
        let free: Vec<_> = free.collect();
        let how = dice.below(3);
        let (name, args, gone) = match (how, dice.pick(&goes), dice.pick(&free)) {
            (0, Some(id), _) => (
                "placement.setParent",
                format!(r#""{id}","parent":null"#),
                None,
            ),
            // Nobody follows it or looks at it, but others can go along with it.
            (1, _, Some(id)) => ("placement.delete", format!(r#""{id}""#), Some(id)),
            _ => {
                let n = 1 + dice.below(4);
                let (id, with) = (row[n], row[dice.below(n)]);
                let args = format!(r#""{id}","parent":"{with}""#);
                ("placement.setParent", args, None)
            }
        };
        count[how] += 1;
        let all = row.iter().copied().filter(|id| Some(id) != gone);
        let far = world.pushed(&all.collect::<Vec<_>>(), t, name, &args);
        assert!(far < SEEN, "{far} in {round} at {t}: {name} {args}");
        // It can go along with that already.
        if world.project.to_files() != before {
            world.is_one_step(&before);
        }
    }
    assert!(count.iter().all(|n| *n > 20), "{count:?}");
}

#[test]
fn a_locked_layer_that_would_have_to_follow_anew_says_so() {
    for (after, is_free) in [(BALL, false), (BOX, true)] {
        let mut world = world(ALL_MOVE);
        let [floor, ball, after] = [FLOOR, BALL, after].map(|n| world.number(n));
        world.leans(floor, TURNED, [2.0, 0.5, 3.0]);
        let args = format!(r#""target":"{after}","soft":1"#);
        world.follow(&args).unwrap();
        let args = format!(r#""layer":"{}","locked":true"#, world.layer().id);
        world.camera("layer.set", &args);
        let before = world.project.to_files();
        let args = format!(r#"{{"placement":"{ball}","parent":"{floor}","t":{SECOND}}}"#);
        let done = world.run("placement.setParent", &args);
        let code = done.err().map(|why| why.code);
        assert_eq!(code, (!is_free).then_some(Code::Locked));
        assert_eq!(world.project.to_files() == before, !is_free);
    }
}

#[test]
fn whatever_follows_in_any_way_stays_where_it_is() {
    let (mut dice, mut count) = (Dice(44), [0; 3]);
    for round in 0..240 {
        let mut world = world(ALL_MOVE);
        let [floor, target] = [FLOOR, BOX].map(|n| world.number(n));
        for one in [floor, target] {
            let q = [0; 4].map(|_: i32| dice.number());
            let s = [0; 3].map(|_: i32| pow(10.0, dice.number() / 20.0));
            world.leans(one, q, s);
        }
        let when = dice.below(3);
        count[when] += 1;
        let args = format!(
            r#""target":"{target}","when":"{}","side":"{}","distance":{},"offset":[0.5,1.5,1],"soft":{},"limit":{}"#,
            ["late", "early", "exact"][when],
            ["", "back", "front", "left", "right"][dice.below(5)],
            2 + dice.below(9),
            dice.below(31) as f64 / 10.0,
            ["null", "0.4", "2"][dice.below(3)],
        );
        world.follow(&args).unwrap();
        if round % 4 == 0 {
            world.adds();
        }
        let (t, wide) = (dice.below(97) as i64 * SECOND / 24, world.wide());
        if round % 5 > 1 {
            world.joined(Some(floor), 0);
        }
        let was = world.left_out(t);
        let far = match round % 5 {
            0 | 2 => world.joined(Some(target), t),
            1 => world.joined(Some(floor), t),
            3 => world.joined(None, t),
            _ => {
                let args = format!(r#""{wide}","parent":"{floor}","inheritScale":false"#);
                world.pushed(&[wide], t, "placement.setParent", &args)
            }
        };
        assert!(far < SEEN, "{far} in {round} at {t}: {args}");
        assert_eq!(world.left_out(t), was);
    }
    assert!(count[0] >= 50 && count[1] >= 50, "{count:?}");
}

#[test]
fn while_it_changes_over_it_stays_where_it_is() {
    // How much of the second one has come in, and whether that follows something.
    for (part, goes) in [(1.5, true), (0.5, true), (0.01, true), (1.5, false)] {
        let (mut world, [floor, _, ball]) = late("", [2.0, 0.5, 3.0]);
        let to = goes.then(|| format!(r#""target":"{ball}""#));
        let next = to.unwrap_or(r#""kind":"world""#.into());
        let args = format!(r#"{next},"soft":1,"fromHere":true,"t":{SECOND},"blend":{SECOND}"#);
        world.follow(&args).unwrap();
        let t = SECOND + (part * SECOND as f64) as i64;
        let was = world.followed()[0].offset.unwrap();
        let frame = Kept::default().frame_at(&world.project, floor, Time::from_flicks(t));
        let far = world.joined(Some(floor), t);
        assert!(far < SEEN, "{far} at {part}");
        // What is not heard then is only turned and stretched.
        let only = apply(&undone(&frame.unwrap().axes()).unwrap(), was);
        let far = length(subtract(world.followed()[0].offset.unwrap(), only));
        assert_eq!(far < 1e-12, part > 1.0, "{far} at {part}");
    }
}

#[test]
fn whatever_a_camera_stands_on_it_stays_where_it_is() {
    // Only where the path below bends is it moved by something else than the arm is.
    let bend = r#"
motion.setPointAt {"placement":"$wide","t":1411200000,"p":[9,5,2]}"#;
    let arm = r#"
camera.setRig {"placement":"$wide","level":"arm","values":{"length":2,"raise":30,"swing":20}}"#;
    let stay = r#""level":"base","t":352800000,"blend":705600000,"kind":"stay","p":[1,3,10]"#;
    let half = r#"
layer.add {"placement":"$wide","layer":"ly_00000000000000000000000077","mode":"over"}
layer.set {"placement":"$wide","layer":"ly_00000000000000000000000077","weight":0.5}
camera.setRig {"placement":"$wide","level":"base","on":false,"into":"ly_00000000000000000000000077"}
camera.setRig {"placement":"$wide","level":"arm","values":{"length":3},"into":"ly_00000000000000000000000077"}"#;
    for n in 0..6 {
        let on = if n % 3 == 2 { half } else { "" };
        let (mut world, [floor, ..]) = late(&format!("{bend}{arm}{on}"), [1.0, 1.0, 4.0]);
        if n > 2 {
            world.adds();
        }
        if n % 3 == 1 {
            world.film("camera.addSpan", stay);
        }
        let far = world.joined(Some(floor), SECOND);
        assert!(far < SEEN, "{far} in {n}");
    }
}
