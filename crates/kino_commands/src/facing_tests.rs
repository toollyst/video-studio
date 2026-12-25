//! Choosing which way something looks, turning it without its path, and what happens when
//! nothing is left to look at.

use kino_document::{PlacementId, Value};
use kino_evaluate::{Whereabouts, whereabouts};
use kino_math::{Time, length, subtract, unit};

use crate::path_tests::{Moving, SECOND, part};
use crate::random::Dice;
use crate::tests::World;
use crate::{Code, looking_at};

/// Half of a right angle to the left, and a right angle.
const SOME: &str = "[0,0.3826834323650898,0,0.9238795325112867]";
const RIGHT: &str = "[0,0.7071067811865476,0,0.7071067811865476]";
const NEW: &str =
    r#""take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001""#;

impl World {
    pub fn called(&self, name: &str) -> PlacementId {
        let mut all = self.project.placements.iter();
        let found = all.find(|(_, (_, one))| self.project.entities[&one.entity].name == name);
        *found.unwrap().0
    }

    fn is(&self, id: PlacementId, t: i64) -> Whereabouts {
        whereabouts(&self.project, id, Time::from_flicks(t)).unwrap()
    }

    fn does(&mut self, id: PlacementId, name: &str, args: &str) -> Result<(), Code> {
        let args = format!(r#"{{"placement":"{id}"{args}}}"#);
        let did = self.run(name, &args);
        did.map(|_| ()).map_err(|refusal| refusal.code)
    }

    fn looks(&mut self, id: PlacementId, args: &str) -> Result<(), Code> {
        self.does(id, "motion.setFacing", &format!(",{NEW},{args}"))
    }
}

#[test]
fn it_goes_along_its_path_as_it_was_turned() {
    let Moving { mut world, id } = Moving::new();
    world
        .does(id, "placement.rotate", &format!(r#","q":{SOME}"#))
        .unwrap();
    let times = (-24..200).map(|n| n * SECOND / 24);
    let before: Vec<_> = times.clone().map(|t| world.is(id, t)).collect();
    world.looks(id, r#""kind":"stand""#).unwrap();
    let still = world.is(id, -SECOND).facing.map(f64::to_bits);
    for (was, t) in before.iter().zip(times) {
        let is = world.is(id, t);
        assert_eq!((is.p, is.speed), (was.p, was.speed));
        assert_eq!(is.facing.map(f64::to_bits), still);
    }
    assert!(length(subtract(before[60].facing, world.is(id, 0).facing)) > 0.1);
    // And back again, with what was said about it, and only that.
    world.looks(id, r#""kind":"along","reach":4"#).unwrap();
    world
        .looks(id, r#""kind":"along","backwards":true"#)
        .unwrap();
    let motion = world.project.motions.values().next().unwrap();
    let along = motion.takes[0].layers[0].facing.clone().unwrap().along;
    let along = along.unwrap();
    assert_eq!(
        (along.reach, along.backwards, along.tilt),
        (4.0, true, true)
    );
}

#[test]
fn only_the_thing_is_turned_or_its_path_too() {
    let mut moving = Moving::new();
    let (id, points) = (moving.id, moving.points());
    moving.world.looks(id, r#""kind":"stand""#).unwrap();
    let (before, was) = (moving.p(SECOND), moving.world.is(id, SECOND).facing);
    let turn = |more: &str| format!(r#","q":{RIGHT}{more}"#);
    moving
        .world
        .does(id, "placement.rotate", &turn(r#","alone":true"#))
        .unwrap();
    assert_eq!(
        (moving.points(), moving.p(SECOND)),
        (points.clone(), before)
    );
    let is = moving.world.is(id, SECOND).facing;
    assert!(
        length(subtract(is, [was[2], was[1], -was[0]])) < 1e-9,
        "{is:?}"
    );
    moving.world.run("history.undo", "{}").unwrap();

    // Without it, or when it says no, the path comes along.
    let [one, other] = ["", r#","alone":false"#].map(|more| {
        moving
            .world
            .does(id, "placement.rotate", &turn(more))
            .unwrap();
        let files = moving.world.project.to_files();
        assert!(moving.points() != points);
        moving.world.run("history.undo", "{}").unwrap();
        files
    });
    assert!(one == other);
}

#[test]
fn what_looks_at_nothing_any_more_looks_where_that_was() {
    let Moving { mut world, id } = Moving::new();
    let (ball, camera) = (world.called("Ball"), world.called("Camera A"));
    world
        .looks(ball, &format!(r#""kind":"at","target":"{id}""#))
        .unwrap();
    world
        .looks(
            camera,
            &format!(r#""kind":"at","target":"{id}","part":"door""#),
        )
        .unwrap();
    assert_eq!(looking_at(&world.project, id), [ball, camera]);
    let last = world.is(ball, 100 * SECOND);
    let before = world.project.to_files();
    world.does(id, "placement.delete", "").unwrap();
    for t in [0, SECOND, 100 * SECOND] {
        let is = world.is(ball, t);
        assert!(
            length(subtract(is.facing, last.facing)) < 1e-9,
            "{is:?} {last:?}"
        );
    }
    world.project.check();
    assert_eq!(world.project.broken.iter().count(), 0);
    world.run("history.undo", "{}").unwrap();
    assert!(world.project.to_files() == before);

    // Nobody turns what is pinned by taking something else away.
    let pinned =
        |world: &mut World, is| world.project.placements.get_mut(&ball).unwrap().1.pinned = is;
    pinned(&mut world, true);
    let before = world.project.to_files();
    assert_eq!(world.does(id, "placement.delete", ""), Err(Code::Pinned));
    assert!(world.project.to_files() == before);
    // One that is where its position cannot be said still goes away.
    pinned(&mut world, false);
    world.project.motions.retain(|(_, of), _| *of != id);
    world.project.placements.get_mut(&id).unwrap().1.at.p = Value::Keys(Default::default());
    world.does(id, "placement.delete", "").unwrap();
}

#[test]
fn without_a_path_it_can_look_and_get_a_path_later() {
    let Moving { mut world, id } = Moving::new();
    let ball = world.called("Ball");
    let begin = world.project.to_files();
    assert_eq!(world.looks(ball, r#""kind":"stand""#), Ok(()));
    assert!(world.project.to_files() == begin);

    let at = format!(r#""kind":"at","target":"{id}""#);
    world.looks(ball, &at).unwrap();
    let toward = |world: &World, t: i64| {
        let (own, other) = (world.is(ball, t), world.is(id, t));
        let way = unit(subtract(other.p, own.p)).unwrap();
        assert!(length(subtract(own.facing, way)) < 1e-9);
        own.facing
    };
    assert_ne!(toward(&world, 0), toward(&world, 2 * SECOND));
    let point = format!(
        r#","t":{},"p":[5,5,5],"point":"pt_00000000000000000000000001","start":"pt_00000000000000000000000002""#,
        2 * SECOND
    );
    world.does(ball, "motion.setPointAt", &point).unwrap();
    assert_eq!(world.is(ball, 2 * SECOND).p, [5.0; 3]);
    toward(&world, SECOND);
    // With a path it stays there when it looks at nothing. Without one nothing is left of it.
    world.looks(ball, r#""kind":"stand""#).unwrap();
    assert_eq!(world.project.motions.len(), 2);
    for _ in 0..2 {
        world.run("history.undo", "{}").unwrap();
    }
    world.looks(ball, r#""kind":"stand""#).unwrap();
    assert!(world.project.to_files() == begin);
}

#[test]
fn what_does_not_fit_is_refused() {
    let Moving { mut world, id } = Moving::new();
    let (ball, none) = (world.called("Ball"), "pl_0000000000000000000000000z");
    world.run("scene.create", r#"{"id":"sc_00000000000000000000000001","name":"B","newLocation":"lo_00000000000000000000000001"}"#).unwrap();
    let entity = world.project.placements[&ball].1.entity;
    let aside = "pl_00000000000000000000000002";
    let drop = format!(
        r#"{{"id":"{aside}","scene":"sc_00000000000000000000000001","entity":"{entity}"}}"#
    );
    world.run("placement.drop", &drop).unwrap();
    let before = world.project.to_files();
    for (args, code) in [
        (r#""kind":"sideways""#.to_string(), Code::BadValue),
        (r#""kind":"at""#.into(), Code::BadValue),
        (r#""kind":"stand","reach":1"#.into(), Code::BadValue),
        (r#""kind":"at","tilt":true"#.into(), Code::BadValue),
        (
            format!(r#""kind":"along","target":"{ball}""#),
            Code::BadValue,
        ),
        (format!(r#""kind":"at","target":"{id}""#), Code::BadValue),
        (format!(r#""kind":"at","target":"{aside}""#), Code::BadValue),
        (format!(r#""kind":"at","target":"{none}""#), Code::UnknownId),
        (r#""kind":"along","reach":-1"#.into(), Code::OutOfRange),
        // No number at all, so it does not come that far.
        (r#""kind":"along","reach":1e999"#.into(), Code::BadValue),
    ] {
        assert_eq!(world.looks(id, &args), Err(code), "{args}");
    }
    let missing = PlacementId::parse(none).unwrap();
    assert_eq!(
        world.looks(missing, r#""kind":"stand""#),
        Err(Code::UnknownId)
    );
    let no_ids = world.does(ball, "motion.setFacing", r#","kind":"along""#);
    assert_eq!(no_ids, Err(Code::BadValue));
    assert!(world.project.to_files() == before);
}

#[test]
fn looking_and_turning_are_taken_back() {
    let Moving { mut world, .. } = Moving::new();
    let ids: Vec<_> = world.project.placements.keys().copied().collect();
    let (begin, mut dice, mut done) = (world.project.to_files(), Dice(37), 0);
    for _ in 0..1000 {
        let [id, target] = [0; 2].map(|_| dice.pick(&ids).unwrap());
        let some = part(&mut dice) - 0.5;
        let did = match dice.below(5) {
            0 => world.looks(id, r#""kind":"stand""#),
            1 => world.looks(
                id,
                &format!(r#""kind":"along","reach":{}"#, some.abs() * 9.0),
            ),
            2 => world.looks(id, &format!(r#""kind":"at","target":"{target}""#)),
            _ => {
                let args = format!(r#","q":[0.1,{some},0.2,0.9],"alone":{}"#, some > 0.0);
                world.does(id, "placement.rotate", &args)
            }
        };
        done += usize::from(did.is_ok());
    }
    let (steps, end) = (world.steps().0, world.project.to_files());
    assert!(done > 800 && steps > 300 && end != begin);
    for (name, files) in [("history.undo", begin), ("history.redo", end)] {
        for _ in 0..steps {
            world.run(name, "{}").unwrap();
        }
        assert!(world.project.to_files() == files, "{name}");
    }
}

#[test]
fn that_it_looks_somewhere_can_be_taken_back_after_it_was_moved() {
    let Moving { mut world, id } = Moving::new();
    let (ball, camera) = (world.called("Ball"), world.called("Camera A"));
    let begin = world.project.to_files();
    let look = |of| {
        let args = format!(r#""placement":"{of}",{NEW},"kind":"at","target":"{id}""#);
        format!(r#"{{"name":"motion.setFacing","args":{{{args}}}}}"#)
    };
    let both = format!(
        r#"{{"name":"Look","commands":[{},{}]}}"#,
        look(ball),
        look(camera)
    );
    world.run("batch", &both).unwrap();
    world
        .does(ball, "placement.move", r#","p":[1,2,3]"#)
        .unwrap();
    let undo = format!(r#"{{"records":["{camera}"]}}"#);
    world.run("history.undoThis", &undo).unwrap();
    assert_eq!(world.project.motions.len(), 1);
    assert_eq!(world.is(ball, 0).p, [1.0, 2.0, 3.0]);
    // Only where it stands is different from the beginning.
    let undo = format!(r#"{{"records":["{ball}"]}}"#);
    world.run("history.undoThis", &undo).unwrap();
    assert!(world.project.to_files() == begin);
}
