//! What a camera stands on, and what every other command makes of that.

use kino_document::{During, Field, PlacementId, Project, Rig, RigPart, Value};
use kino_evaluate::Kept;
use kino_math::{FLICKS_PER_SECOND, Time, add, length, subtract};

use crate::envelope::Code;
use crate::tests::random::{Dice, some_args};
use crate::tests::{World, after};
use crate::{History, about, set_of};

const SECOND: i64 = FLICKS_PER_SECOND;
const OURS: [&str; 4] = [
    "camera.setRig",
    "camera.addSpan",
    "camera.deleteSpan",
    "camera.setShake",
];

/// A box that moves, a ball, and a camera that has every level.
pub const RIDE: &str = r#"
motion.setPointAt {"placement":"$wide","t":0,"p":[0,2.2,14]}
motion.setPointAt {"placement":"$wide","t":1411200000,"p":[2,2,12]}
motion.setPointAt {"placement":"$wide","t":2822400000,"p":[3,2.5,9]}
camera.addSpan {"placement":"$wide","level":"base","t":2116800000,"blend":705600000,"kind":"stay","p":[1,3,10]}
camera.setRig {"placement":"$wide","level":"arm","values":{"length":2,"raise":30,"swing":20}}
camera.setRig {"placement":"$wide","level":"head","target":"$moving"}
camera.setShake {"placement":"$wide","seed":3}
camera.setRig {"placement":"$wide","level":"fix","p":[0.1,0.2,-0.3],"values":{"pan":3}}
"#;

pub fn world(lines: &str) -> World {
    World {
        project: after(lines),
        history: History::default(),
    }
}

impl World {
    pub fn number(&self, n: usize) -> PlacementId {
        *self.project.placements.keys().nth(n).unwrap()
    }

    pub fn wide(&self) -> PlacementId {
        let all = &self.project.entities;
        let mut placed = self.project.placements.values().map(|(_, one)| one);
        let wide = placed.find(|one| all[&one.entity].name == "Camera A");
        wide.unwrap().id
    }

    /// Runs it for the camera.
    pub fn film(&mut self, name: &str, args: &str) {
        let new = OURS.contains(&name) && name != "camera.deleteSpan";
        let new = if new { self.new_ids() } else { String::new() };
        let args = format!(r#"{{"placement":"{}",{args}{new}}}"#, self.wide());
        self.run(name, &args)
            .unwrap_or_else(|why| panic!("{name} {args}: {why:?}"));
    }

    /// For what has no layer yet.
    pub fn new_ids(&self) -> String {
        let n = self.steps().0;
        format!(r#","take":"tk_{n:026}","layer":"ly_{n:026}""#)
    }

    pub fn rig(&self) -> Rig {
        let (scene, _) = self.project.placements[&self.wide()];
        let motion = self.project.motions.get(&(scene, self.wide()));
        let rig = motion.and_then(|motion| kino_evaluate::rig_shown(motion, None));
        rig.and_then(|layer| layer.rig.clone()).unwrap_or_default()
    }

    /// Where it is, and where it looks.
    pub fn eye(&self, t: i64) -> [[f64; 3]; 2] {
        let is = Kept::default().whereabouts(&self.project, self.wide(), Time::from_flicks(t));
        let is = is.unwrap();
        [is.p, is.facing]
    }

    pub fn undo_all(&mut self) {
        while self.steps().0 > 0 {
            self.run("history.undo", "{}").unwrap();
        }
    }
}

pub fn near(a: [f64; 3], b: [f64; 3], far: f64) {
    assert!(length(subtract(a, b)) < far, "{a:?} {b:?}");
}

pub const TIMES: [i64; 5] = [0, SECOND / 3, SECOND, 5 * SECOND / 2, 4 * SECOND];

#[test]
fn what_was_put_right_stays_when_the_path_changes() {
    let (mut world, mut dice) = (world(RIDE), Dice(8));
    let first = world.project.to_files();
    let fix = |world: &World| {
        let mut text = String::new();
        world.rig().fix.write().write_line(&mut text);
        text
    };
    let was = fix(&world);
    assert!(was.contains("0.1"), "{was}");
    let points = |world: &World| -> Vec<String> {
        let (scene, _) = world.project.placements[&world.wide()];
        let layers = world.project.motions[&(scene, world.wide())].layers();
        let path = layers
            .iter()
            .find_map(|layer| layer.position.as_ref()?.path.as_ref());
        path.map_or(Vec::new(), |path| {
            path.points.iter().map(|one| one.id.to_string()).collect()
        })
    };
    for n in 0..100 {
        let (p, t) = (dice.point(), dice.below(96) as i64 * SECOND / 24);
        let all = points(&world);
        let point = &all[dice.below(all.len())];
        match dice.below(7) {
            0 => world.film(
                "motion.setPointAt",
                &format!(
                    r#""t":{t},"p":{p},"point":{},"start":{}"#,
                    dice.id("pt"),
                    dice.id("pt")
                ),
            ),
            1 => world.film(
                "motion.movePoints",
                &format!(r#""points":["{point}"],"by":{p}"#),
            ),
            2 if all.len() > 2 => {
                world.film("motion.deletePoints", &format!(r#""points":["{point}"]"#))
            }
            2 | 3 => world.film("placement.move", &format!(r#""p":{p}"#)),
            4 => world.film(
                "camera.setRig",
                &format!(r#""level":"arm","values":{{"length":{}}}"#, dice.below(9)),
            ),
            5 => world.film(
                "camera.setShake",
                &format!(r#""size":0.0{}"#, dice.below(9)),
            ),
            _ => world.film("camera.setRig", &format!(r#""level":"base","p":{p}"#)),
        }
        assert_eq!(fix(&world), was, "{n}");
        let mut without = World {
            project: world.project.clone(),
            history: History::default(),
        };
        without.film("camera.setRig", r#""level":"fix","on":false"#);
        for t in TIMES {
            near(
                world.eye(t)[0],
                add(without.eye(t)[0], [0.1, 0.2, -0.3]),
                1e-9,
            );
        }
    }
    world.undo_all();
    assert!(world.project.to_files() == first);
}

#[test]
fn every_change_of_a_rig_can_be_taken_back() {
    let (mut world, mut dice) = (World::new(), Dice(21));
    let first = world.project.to_files();
    let (mut done, mut refused) = ([0; 4], 0);
    while done.iter().sum::<usize>() < 1000 {
        let n = dice.below(4);
        let one = about().find(|one| one.name == OURS[n]).unwrap();
        // By chance hardly anything would be about the camera.
        let args = some_args(one, &world.project, &mut dice, 0).unwrap();
        let at = args.find("\"pl_").unwrap() + 1;
        let args = format!("{}{}{}", &args[..at], world.wide(), &args[at + 29..]);
        let args = args.replacen(r#""values":{}"#, r#""values":{"raise":5}"#, 1);
        let before = world.project.clone();
        match world.run(OURS[n], &args) {
            Ok(_) => done[n] += 1,
            Err(why) => {
                assert!(world.project == before && !why.say.is_empty(), "{args}");
                refused += 1;
            }
        }
        if dice.below(50) == 0 {
            let files = world.project.to_files();
            assert!(Project::open(&files).unwrap().0.to_files() == files);
        }
    }
    assert!(
        done.iter().all(|done| *done > 20) && refused > 100,
        "{done:?} {refused}"
    );
    world.undo_all();
    assert!(world.project.to_files() == first);
}

/// A command, the code, and what is said. `$` is the camera, and `$ball` and `$none` are not.
const REFUSED: &str = r##"
setRig "placement":"$ball","level":"arm" | BadValue | not a camera
setRig "placement":"$none","level":"arm" | UnknownId | no placement
setRig "level":"boom" | BadValue | level
setRig "level":"arm","kind":"look" | BadValue | no arm does
setRig "level":"arm","values":{"reach":2} | BadValue | does not read
setRig "level":"arm","values":{"length":"2"} | BadValue | a number for each
setRig "level":"arm","p":[0,0,0] | BadValue | does not read "p"
setRig "level":"arm","span":1 | UnknownId | part 1
setRig "level":"arm","len":9,"always":true | BadValue | always so
setRig "level":"arm","t":0,"len":0 | OutOfRange | len
setRig "level":"arm","blend":-1 | OutOfRange | blend
setRig "level":"head","target":"$" | BadValue | at itself
setRig "level":"head","target":"$none" | UnknownId | no placement
setRig "level":"fix","kind":"add","seed":4 | BadValue | seed
addSpan "level":"head","t":0,"kind":"look" | BadValue | "target" is missing
addSpan "level":"arm" | BadValue | t
deleteSpan "level":"arm","span":3 | UnknownId | part 3
setShake "speed":0 | OutOfRange | speed
setShake "size":-0.1 | OutOfRange | size
setShake "waves":[[1,0]] | OutOfRange | waves
setShake "waves":[[-1,1]] | OutOfRange | waves
setShake "span":2 | UnknownId | part 2
addSpan "level":"arm","t":705600000 | |
setRig "level":"arm","values":{"length":1} | BadValue | 2 parts
"##;

#[test]
fn what_cannot_stand_under_a_camera_is_refused() {
    let mut world = world(RIDE);
    let [wide, ball] = [world.wide(), world.number(2)].map(|id| id.to_string());
    for row in REFUSED.trim().lines() {
        let row: Vec<_> = row.split('|').map(str::trim).collect();
        let (name, args) = row[0].split_once(' ').unwrap();
        let own = if args.contains("placement") {
            ""
        } else {
            r#""placement":"$","#
        };
        let args = format!("{{{own}{args}}}").replace("$ball", &ball);
        let args = args
            .replace("$none", "pl_00000000000000000000000000")
            .replace('$', &wide);
        let before = world.project.clone();
        let done = world.run(&format!("camera.{name}"), &args);
        if row[1].is_empty() {
            done.unwrap();
            continue;
        }
        let why = done.expect_err(&args);
        assert_eq!(format!("{:?}", why.code), row[1], "{args}");
        assert!(
            why.say.contains(row[2]) && world.project == before,
            "{args}: {why:?}"
        );
    }
}

#[test]
fn how_long_two_parts_overlap_is_how_long_they_change_over() {
    let mut world = World::new();
    let ranges = |world: &World| -> Vec<_> {
        let all = world.rig().head;
        let all = all.iter().map(|part| {
            let range = part.range.unwrap();
            let [from, end, blend] =
                [range.from, range.end.unwrap(), part.blend].map(|t| t.flicks() * 10 / SECOND);
            (from, end, blend)
        });
        all.collect()
    };
    let add = |world: &mut World, t: i64, len: i64, more: &str| {
        let (t, len) = (t * SECOND / 10, len * SECOND / 10);
        world.film(
            "camera.addSpan",
            &format!(r#""level":"head","t":{t},"len":{len}{more}"#),
        );
    };
    add(&mut world, 0, 20, "");
    // The one before goes on until this has come in.
    add(&mut world, 20, 20, &format!(r#","blend":{}"#, SECOND / 2));
    assert_eq!(ranges(&world), [(0, 25, 0), (20, 40, 5)]);
    // It was drawn over the one before, and nobody said how long.
    add(&mut world, 32, 20, "");
    assert_eq!(ranges(&world), [(0, 25, 0), (20, 40, 5), (32, 52, 8)]);
    add(&mut world, 60, 10, &format!(r#","blend":{}"#, SECOND / 2));
    assert_eq!(ranges(&world)[2..], [(32, 52, 8), (60, 70, 5)]);
    // Before all the others, and without an end.
    world.film("camera.addSpan", r#""level":"arm","t":0"#);
    assert_eq!(world.rig().arm[0].range, Some(During::default()));
    for _ in 0..4 {
        world.film("camera.deleteSpan", r#""level":"head","span":0"#);
    }
    world.film("camera.deleteSpan", r#""level":"arm","span":0"#);
    // What goes on for longer is there again afterwards.
    add(&mut world, 0, 60, "");
    add(&mut world, 20, 10, &format!(r#","blend":{}"#, SECOND / 2));
    assert_eq!(ranges(&world), [(0, 60, 0), (20, 30, 5)]);
    for _ in 0..2 {
        world.film("camera.deleteSpan", r#""level":"head","span":0"#);
    }
    // Nothing is left, not even the file.
    assert!(world.project.to_files() == World::new().project.to_files());
}

#[test]
fn a_shake_begins_with_what_is_usual_and_every_camera_has_its_own() {
    let mut world = World::new();
    world.film("camera.setShake", r#""speed":2"#);
    let hand = &world.rig().hand[0];
    assert_eq!(
        hand.values.values().copied().collect::<Vec<_>>(),
        [0.3, 0.01, 2.0]
    );
    assert!(hand.seed != 0 && hand.range.is_none());
    let side = world.number(4);
    let args = format!(r#"{{"placement":"{side}"{}}}"#, world.new_ids());
    world.run("camera.setShake", &args).unwrap();
    let motions = world.project.motions.values();
    let seeds = motions.filter_map(|motion| Some(motion.layers()[0].rig.as_ref()?.hand[0].seed));
    let seeds: std::collections::BTreeSet<_> = seeds.collect();
    assert_eq!(seeds.len(), 2);
    world.film("camera.setShake", r#""roll":0"#);
    assert_eq!(world.rig().hand[0].values["speed"], 2.0);
}

/// Whatever says that something shakes, it does, and what is said counts.
#[test]
fn a_part_that_is_to_shake_does_it_as_is_usual() {
    let mut usual = World::new();
    usual.film("camera.setShake", r#""roll":0.3"#);
    let mut world = World::new();
    world.film("camera.setRig", r#""level":"hand","kind":"shake""#);
    assert_eq!(world.rig().hand, usual.rig().hand);
    let mut world = World::new();
    let values = r#""level":"hand","kind":"shake","values":{"size":0.5,"roll":null}"#;
    world.film("camera.setRig", values);
    let hand = &world.rig().hand[0];
    assert_eq!((hand.values["size"], hand.values.len()), (0.5, 1));
}

/// A hand is written as nothing, so that files say only what is not usual.
#[test]
fn how_a_shake_goes_can_be_said() {
    let mut world = World::new();
    world.film("camera.setShake", r#""size":0.01"#);
    assert!(world.rig().hand[0].waves.is_empty());
    assert_eq!(world.rig().hand[0].hand(), RigPart::HAND);
    let road = [[6.0, 1.0], [15.0, 0.5]];
    world.film("camera.setShake", r#""waves":[[6,1],[15,0.5]]"#);
    assert_eq!(world.rig().hand[0].waves, road);
    // Only what is said changes.
    world.film("camera.setShake", r#""size":0.02"#);
    assert_eq!(world.rig().hand[0].hand(), road);
    for again in ["[]", "[[0.4,1],[1.1,0.6],[2.6,0.25],[6,0.08]]"] {
        world.film("camera.setShake", r#""waves":[[6,1]]"#);
        world.film("camera.setShake", &format!(r#""waves":{again}"#));
        assert!(world.rig().hand[0].waves.is_empty());
    }
}

impl World {
    /// "Be here at this moment."
    fn here(&mut self, t: i64, p: [f64; 3], more: &str) -> Result<(), crate::Refusal> {
        let (id, n, new) = (self.wide(), self.steps().0, self.new_ids());
        let new = format!(r#"{new},"point":"pt_{n:025}1","start":"pt_{n:025}2"{more}"#);
        let args = format!(r#"{{"placement":"{id}","t":{t},"p":{p:?}{new}}}"#);
        self.run("motion.setPointAt", &args).map(|_| ())
    }
}

#[test]
fn a_camera_comes_to_where_a_hand_puts_it_whatever_it_stands_on() {
    let arm = r#"camera.setRig {"placement":"$wide","level":"arm","values":{"length":2,"raise":90},"take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001"}
camera.setRig {"placement":"$wide","level":"fix","p":[0.1,0.2,-0.3]}
"#;
    // What stands still stands there all the time, and has no path.
    let mut still = world(arm);
    still.here(0, [3.0, 4.0, 5.0], "").unwrap();
    let at = &still.project.placements[&still.wide()].1.at.p;
    assert_eq!(*at, Value::Fixed([2.9, 1.8, 5.3]));
    let [there, was] = [0, 3 * SECOND].map(|t| still.eye(t)[0]);
    near(there, [3.0, 4.0, 5.0], 1e-9);
    assert_eq!(there, was);
    // Then it goes, and began where it stood.
    still.here(2 * SECOND, [1.0, 6.0, 2.0], "").unwrap();
    near(still.eye(0)[0], there, 1e-9);
    near(still.eye(2 * SECOND)[0], [1.0, 6.0, 2.0], 1e-9);

    // At a point, between two, after the last one, and while it changes over to a stand.
    let mut ride = world(RIDE);
    let mut dice = Dice(17);
    for t in [0, SECOND / 3, 2 * SECOND, 5 * SECOND / 2, 7 * SECOND / 2] {
        let to = [0; 3].map(|_: i32| dice.below(9_000_000) as f64 / 1e6);
        ride.here(t, to, "").unwrap();
        near(ride.eye(t)[0], to, 1e-9);
        // The same once more changes nothing that anybody could see.
        ride.here(t, to, "").unwrap();
        near(ride.eye(t)[0], to, 1e-9);
    }
    // In a layer that is not all there is, below the one with the rig, and in something turned.
    let ball = ride.number(2);
    let turn = format!(r#"{{"placement":"{ball}","q":[0,0.6,0,0.8]}}"#);
    ride.run("placement.rotate", &turn).unwrap();
    ride.film(
        "placement.setParent",
        &format!(r#""parent":"{ball}","t":0"#),
    );
    let layer = ride.project.motions[&(ride.project.placements[&ride.wide()].0, ride.wide())]
        .layers()[0]
        .id;
    let add = r#""layer":"ly_00000000000000000000000077","take":"tk_00000000000000000000000077""#;
    ride.film("layer.add", add);
    let half = r#""layer":"ly_00000000000000000000000077","weight":0.5"#;
    ride.film("layer.set", half);
    for into in ["ly_00000000000000000000000077", &layer.to_string()] {
        let into = format!(r#","into":"{into}""#);
        ride.here(SECOND, [3.0, 1.0, -2.0], &into).unwrap();
        let is = Kept::default()
            .whereabouts(&ride.project, ride.wide(), Time::from_flicks(SECOND))
            .unwrap();
        let p = is.within.unwrap().place([3.0, 1.0, -2.0]);
        near(is.p, p, 1e-9);
    }

    // Nothing is written that nobody would see.
    let before = ride.project.clone();
    let why = ride.here(4 * SECOND, [1.0; 3], "").unwrap_err();
    assert!(why.say.contains("stands on"), "{why:?}");
    let mut off = world(RIDE);
    off.film("camera.setRig", r#""level":"base","on":false"#);
    assert!(off.here(0, [1.0; 3], "").is_err() && ride.project == before);
    // Without a path it is what it stands at that counts.
    let mut off = world(arm);
    off.film("camera.setRig", r#""level":"base","on":false"#);
    off.here(0, [1.0, 6.0, 2.0], "").unwrap();
    near(off.eye(0)[0], [1.0, 6.0, 2.0], 1e-9);
}

/// It looks along its path, and leans so far that it is read the other way around.
#[test]
fn a_camera_on_its_head_comes_to_where_a_hand_puts_it() {
    let mut ride = world(RIDE);
    ride.film("camera.setRig", r#""level":"head","on":false"#);
    ride.film("motion.setFacing", r#""kind":"along""#);
    let points = ride.eye(SECOND)[0];
    let (sin, cos) = 5_f64.to_radians().sin_cos();
    ride.film("placement.rotate", &format!(r#""q":[0,-{sin},{cos},0]"#));
    let of = (ride.project.placements[&ride.wide()].0, ride.wide());
    let facing = ride.project.motions[&of].layers()[0].facing.clone();
    assert!(facing.unwrap().along.unwrap().backwards);
    near(ride.eye(SECOND)[0], points, 1e-9);
    for (t, to) in [(SECOND / 3, [4.0, 1.0, 7.0]), (SECOND, [-2.0, 3.0, 5.0])] {
        ride.here(t, to, "").unwrap();
        near(ride.eye(t)[0], to, 1e-9);
    }
}

#[test]
fn other_commands_take_a_rig_along() {
    let mut world = world(RIDE);
    let (rig, first) = (world.rig(), TIMES.map(|t| world.eye(t)));
    // Somewhere else: all of it goes as far.
    let before = world.eye(0)[0];
    world.film("camera.setRig", r#""level":"head","on":false"#);
    let ways = TIMES.map(|t| world.eye(t));
    let Value::Fixed(from) = world.project.placements[&world.wide()].1.at.p else {
        panic!()
    };
    let to = add(from, [4.0, 1.0, -2.0]);
    world.film("placement.move", &format!(r#""p":{to:?}"#));
    for (t, [p, facing]) in TIMES.into_iter().zip(ways) {
        near(world.eye(t)[0], add(p, [4.0, 1.0, -2.0]), 1e-5);
        near(world.eye(t)[1], facing, 1e-9);
    }
    world.run("history.undo", "{}").unwrap();
    // A quarter around where it stands.
    let half = 0.5_f64.sqrt();
    world.film("placement.rotate", &format!(r#""q":[0,{half},0,{half}]"#));
    let turned = |p: [f64; 3]| [p[2], p[1], -p[0]];
    for (t, [p, _]) in TIMES.into_iter().zip(ways) {
        near(world.eye(t)[0], add(from, turned(subtract(p, from))), 1e-5);
    }
    world.run("history.undo", "{}").unwrap();
    world.run("history.undo", "{}").unwrap();
    assert!(world.eye(0)[0] == before && world.rig() == rig);

    // Into something that is turned and twice as large, and out again. It stays where it is.
    let ball = world.number(2);
    let set = format!(r#"{{"placement":"{ball}","q":[0,0.6,0,0.8]}}"#);
    world.run("placement.rotate", &set).unwrap();
    let set = format!(r#"{{"placement":"{ball}","s":[2,2,2]}}"#);
    world.run("placement.scale", &set).unwrap();
    for parent in [format!("\"{ball}\""), "null".into()] {
        world.film(
            "placement.setParent",
            &format!(r#""parent":{parent},"t":{SECOND}"#),
        );
        for (t, [p, facing]) in TIMES.into_iter().zip(first) {
            near(world.eye(t)[0], p, 1e-5);
            near(world.eye(t)[1], facing, 1e-5);
        }
    }

    // What it looks at goes away, and it looks where that was last.
    let (moving, was) = (world.number(1), world.eye(9 * SECOND));
    world
        .run(
            "placement.delete",
            &format!(r#"{{"placement":"{moving}","t":{SECOND}}}"#),
        )
        .unwrap();
    near(world.eye(9 * SECOND)[1], was[1], 1e-9);
    let at = world.rig().head[0].at.clone().unwrap().target;
    assert!(at.placement == Some(moving) && at.p.is_some());

    // Its path goes, and what it stands on stays.
    let rig = world.rig();
    world.film("motion.clear", r#""p":[0,2,9]"#);
    assert_eq!(world.rig().arm, rig.arm);
    world.film("motion.setFacing", r#""kind":"stand""#);
    assert!(world.rig().hand == rig.hand && world.rig().fix == rig.fix);
}

#[test]
fn a_set_brings_a_camera_with_all_that_it_stands_on() {
    let from = world(RIDE);
    let scene = *from.project.scenes.keys().next().unwrap();
    let set = set_of(&from.project, scene).unwrap();
    let mut world = World::new();
    let args = format!(
        r#"{{"scene":"{scene}","set":{},"seed":"sd_01kdvdna01e008000000000001"}}"#,
        set.text
    );
    world.run("scene.applySet", &args).unwrap();
    let new = world
        .project
        .motions
        .values()
        .filter(|motion| motion.layers().iter().any(|layer| layer.rig.is_some()));
    let [motion] = new.collect::<Vec<_>>()[..] else {
        panic!()
    };
    let rig = motion.layers()[0].rig.as_ref().unwrap();
    let looks = rig.head[0].at.as_ref().unwrap().target.placement.unwrap();
    let old = from.rig();
    assert!(looks != old.head[0].at.as_ref().unwrap().target.placement.unwrap());
    let at = &world.project.placements[&looks].1;
    assert_eq!(world.project.entities[&at.entity].name, "Box");
    assert!(rig.arm == old.arm && rig.hand == old.hand && rig.fix == old.fix);
    let time = Time::from_flicks(SECOND);
    let is = Kept::default()
        .whereabouts(&world.project, motion.placement, time)
        .unwrap();
    near(is.p, from.eye(SECOND)[0], 1e-9);
}

#[test]
fn what_a_camera_of_a_set_stands_on_lies_on_what_is_there() {
    let from = world(RIDE);
    let scene = *from.project.scenes.keys().next().unwrap();
    let set = set_of(&from.project, scene).unwrap().text;
    let mut world = World::new();
    let wide = world.wide();
    let put = |world: &mut World| {
        let args = format!(
            r#"{{"scene":"{scene}","set":{set},"camera":"{wide}","seed":"sd_01kdvdna01e008000000000001"}}"#
        );
        world.run("scene.applySet", &args).map(|_| ())
    };
    // One whose lens changes, and that stands on nothing.
    let key = format!(
        r#"{{"of":"{wide}","field":"body.lens","t":0,"v":50{}}}"#,
        world.new_ids()
    );
    world.run("motion.setValueKey", &key).unwrap();
    put(&mut world).unwrap();
    let rig = world.rig();
    assert!(rig.arm == from.rig().arm && rig.fix == from.rig().fix);
    let layers = world.project.motions[&(scene, wide)].layers();
    assert_eq!((layers.len(), layers[0].channels.len()), (2, 1));
    near(world.eye(SECOND)[0], from.eye(SECOND)[0], 1e-9);
    // One that stands on something stays there.
    world.undo_all();
    world.film("camera.setRig", r#""level":"arm","values":{"length":1}"#);
    let why = put(&mut world).unwrap_err();
    assert!(why.say.contains("or stands on something"), "{why:?}");
}

#[test]
fn a_camera_cannot_look_at_what_goes_along_with_it() {
    let mut world = world("");
    let (wide, ball) = (world.wide(), world.number(2));
    world
        .run(
            "placement.setParent",
            &format!(r#"{{"placement":"{ball}","parent":"{wide}"}}"#),
        )
        .unwrap();
    let new = world.new_ids();
    let look = format!(r#"{{"placement":"{wide}","level":"head","target":"{ball}"{new}}}"#);
    assert_eq!(
        world.run("camera.setRig", &look).unwrap_err().code,
        Code::Cycle
    );
    let on = |on| format!(r#""level":"head","on":{on}"#);
    world.film("camera.setRig", &on(false));
    let off = look.replacen('}', r#","on":false}"#, 1);
    world.run("camera.setRig", &off).unwrap();
    let args = format!(r#"{{"placement":"{wide}",{}}}"#, on(true));
    assert_eq!(
        world.run("camera.setRig", &args).unwrap_err().code,
        Code::Cycle
    );
}

#[test]
fn a_rig_is_taken_back_level_by_level() {
    let mut world = World::new();
    let begin = world.project.to_files();
    let both = [3, 4].map(|n| {
        let (id, new) = (
            world.number(n),
            format!(r#""take":"tk_{n:026}","layer":"ly_{n:026}""#),
        );
        let args = format!(r#"{{"placement":"{id}","level":"arm","values":{{"length":2}},{new}}}"#);
        format!(r#"{{"name":"camera.setRig","args":{args}}}"#)
    });
    world
        .run(
            "batch",
            &format!(r#"{{"name":"Arms","commands":[{}]}}"#, both.join(",")),
        )
        .unwrap();
    world.film("camera.setRig", r#""level":"arm","values":{"raise":9}"#);
    world.film("camera.setRig", r#""level":"fix","values":{"tilt":1}"#);
    world.undo_this(world.wide()).unwrap();
    assert!(world.rig().fix.is_empty() && world.rig().arm[0].values["raise"] == 9.0);
    world.undo_this(world.wide()).unwrap();
    assert!(!world.rig().arm[0].values.contains_key("raise"));
    world.undo_this(world.wide()).unwrap();
    assert_eq!(
        (world.rig(), world.project.motions.len()),
        (Rig::default(), 1)
    );
    assert!(world.project.to_files() == begin);
}

/// A part is seen in as many frames, whichever way its time goes and however fast.
#[test]
fn a_part_lasts_as_long_when_time_runs_back() {
    let frame = SECOND / 24;
    for (rate, frames) in [
        ("1,1", 24),
        ("-1,1", 24),
        ("2,1", 12),
        ("-2,1", 12),
        ("1,2", 48),
        ("-1,2", 48),
    ] {
        let mut world = World::new();
        let wide = world.wide();
        let clock = format!(r#"{{"placement":"{wide}","rate":[{rate}],"shift":7056000000}}"#);
        world.run("clock.set", &clock).unwrap();
        let before: Vec<_> = (0..120).map(|n| world.eye(n * frame)).collect();
        world.film(
            "camera.addSpan",
            &format!(
                r#""level":"arm","t":{SECOND},"len":{SECOND},"blend":0,"values":{{"length":1,"raise":30,"swing":0}}"#
            ),
        );
        let seen = |world: &World| -> Vec<_> {
            let differs = |n: &usize| world.eye(*n as i64 * frame) != before[*n];
            (0..120).filter(differs).collect()
        };
        let all: Vec<_> = (24..24 + frames).collect();
        assert_eq!(seen(&world), all, "{rate}");
        // It is moved, and lasts as long.
        let later = format!(r#""level":"arm","span":0,"t":{}"#, 30 * frame);
        world.film("camera.setRig", &later);
        let all: Vec<_> = (30..30 + frames).collect();
        assert_eq!(seen(&world), all, "{rate}");
    }
}
