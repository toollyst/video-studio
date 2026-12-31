//! What every command that gets a moment makes of a thing whose time goes otherwise.

use kino_document::{Clock, Keys, Layer, PlacementId, Project, Value};
use kino_evaluate::{Kept, layers_now, rig_shown, said, whereabouts};
use kino_math::{FLICKS_PER_SECOND, Time, length, subtract};

use crate::Refusal;
use crate::envelope::Code;
use crate::tests::World;
use crate::tests::random::Dice;

const SECOND: i64 = FLICKS_PER_SECOND;
const FRAME: i64 = SECOND / 24;
const NEW: &str =
    r#""take":"tk_00000000000000000000000009","layer":"ly_00000000000000000000000009""#;

impl World {
    /// Does it for one placement.
    fn to(&mut self, id: PlacementId, what: &str) -> Result<(), Refusal> {
        let (name, args) = what.split_once(' ').unwrap();
        let comma = if args.is_empty() { "" } else { "," };
        let args = format!(r#"{{"placement":"{id}"{comma}{args}}}"#);
        self.run(name, &args).map(|_| ())
    }

    fn done(&mut self, id: PlacementId, what: &str) {
        self.to(id, what)
            .unwrap_or_else(|why| panic!("{what}: {why:?}"));
    }

    fn clock(&self, id: PlacementId) -> &Clock {
        &self.project.placements[&id].1.clock
    }

    fn layers(&self, id: PlacementId) -> &[Layer] {
        let scene = self.project.placements[&id].0;
        let motion = self.project.motions.get(&(scene, id));
        motion.map_or(&[], |motion| motion.layers())
    }

    /// How many points and keys there are for it.
    fn count(&self, id: PlacementId) -> usize {
        let paths = self
            .layers(id)
            .iter()
            .filter_map(|layer| layer.position.as_ref()?.path.as_ref());
        let points: usize = paths.map(|path| path.points.len()).sum();
        let channels = self.layers(id).iter().flat_map(|layer| &layer.channels);
        points + channels.map(|one| one.keys.len()).sum::<usize>()
    }
}

/// It holds still from a moment of the scene on, or from a frame of the film.
fn some_clock(world: &mut World, id: PlacementId, dice: &mut Dice, film: bool) {
    let rate = ["[1,2]", "[1,1]", "[2,1]", "[-1,1]", "[3,7]"][dice.below(5)];
    let step = ["[]", r#"[{"every":2}]"#, r#"[{"every":3,"fps":[30,1]}]"#][dice.below(3)];
    let shift = dice.below(4 * SECOND as usize) as i64 - 2 * SECOND;
    let set = format!(r#"clock.set "shift":{shift},"rate":{rate},"hold":[],"step":{step}"#);
    world.done(id, &set);
    for _ in 0..dice.below(4) {
        let hold = if film {
            let (at, half) = (dice.below(90) as i64, 1 + dice.below(40) as i64);
            format!(r#""T":{},"len":{}"#, at * FRAME, half * FRAME / 2)
        } else {
            let [at, len] = [400, 100].map(|most| dice.below(most) as i64 * SECOND / 100);
            format!(r#""t":{at},"len":{}"#, len + SECOND / 100)
        };
        let hold = format!("clock.hold {hold}");
        world.done(id, &hold);
    }
}

/// Whatever the clock is: what is put somewhere at the moment on screen is there at that moment.
#[test]
fn it_is_where_it_was_put_at_the_moment_on_screen() {
    let mut dice = Dice(395);
    for round in 0..200 {
        let mut world = World::new();
        let (ball, wide) = (world.called("Ball"), world.called("Camera A"));
        let id = [ball, wide][round % 2];
        let field = ["body.params.radius", "body.lens"][round % 2];
        match round % 4 {
            2 => {
                let moving = world.called("Box");
                world.done(ball, &format!(r#"placement.setParent "parent":"{moving}""#));
            }
            3 => world.done(
                wide,
                &format!(r#"camera.setRig "level":"arm","values":{{"length":2,"raise":30}},{NEW}"#),
            ),
            _ => {}
        }
        let speed = [(1, 2), (1, 1), (2, 1)][dice.below(3)];
        let shot = *world.project.shots.keys().next().unwrap();
        let time = format!(
            r#"{{"of":"{shot}","path":["time"],"to":[{{"u":0,"t":0,"rate":[{},{}]}}]}}"#,
            speed.0, speed.1
        );
        world.run("value.set", &time).unwrap();
        // What lies within the frame on screen, or within a millisecond, is moved itself, so
        // nothing here does.
        let film = round / 4 % 2 == 0;
        some_clock(&mut world, id, &mut dice, film);
        for _ in 0..10 {
            let frame = dice.below(59) as i64 * FRAME;
            let (t, when) = if film {
                (frame * speed.0 / speed.1, format!(r#""T":{frame}"#))
            } else {
                let t = (2 * dice.below(400) as i64 + 1) * SECOND / 200;
                (t, format!(r#""t":{t}"#))
            };
            for again in 0..2 {
                let to = [0; 3].map(|_| dice.number());
                let (point, v) = (dice.id("pt"), 1.0 + dice.number().abs());
                let ids = format!(r#""point":{point},"start":{},{NEW}"#, dice.id("pt"));
                let at = format!(r#"motion.setPointAt {when},"p":{to:?},{ids}"#);
                let key = format!(r#"{{"of":"{id}","field":"{field}",{when},"v":{v},{NEW}}}"#);
                let count = (again == 1).then(|| world.count(id));
                world.done(id, &at);
                let is = whereabouts(&world.project, id, Time::from_flicks(t)).unwrap();
                // What goes along with another one is put somewhere in that.
                let seen = is.within.map_or(to, |frame| frame.place(to));
                let far = length(subtract(is.p, seen));
                assert!(far < 1e-6, "{round}: {far} at {t}: {:?}", world.clock(id));
                world.run("motion.setValueKey", &key).unwrap();
                let own = world.clock(id).own(Time::from_flicks(t));
                let value = said(&world.project, id, field, own, None, true)
                    .unwrap()
                    .value()
                    .1;
                let value: f64 = value.to().unwrap();
                assert!((value / v - 1.0).abs() < 1e-9, "{round}: {value} {v}");
                assert!(
                    count.is_none_or(|count| count == world.count(id)),
                    "{round}"
                );
            }
        }
    }
}

/// What is asked of a clock, the code, and what is said.
const REFUSED: &str = r#"
clock.set "release":null | badValue | "release" is not known here
clock.set | badValue | "shift", "rate", "hold" or "step" says what to change
clock.set "rate":[1,0] | badValue | "rate" should be
clock.set "hold":[{"at":0,"len":0}] | outOfRange | "len" is how long
clock.set "hold":[{"at":0,"len":5},{"at":0,"len":-5}] | outOfRange | "len" is how long
clock.set "step":[{"every":0}] | outOfRange | "every" is how many
clock.set "step":[{"every":2,"fps":[0,1]}] | badValue | "fps" should be a list of 2
clock.set "step":[{"every":2,"range":[5,5]}] | timeOrder | 
clock.hold "t":0,"len":0 | outOfRange | "len" is how long
clock.hold "len":5 | badValue | "t" is missing
clock.hold "t":0,"T":0,"len":5 | badValue | either "t" or "T"
"#;

/// The same when it never gets on.
const STILL: &str = r#"
clock.hold "t":5,"len":5
motion.setPointAt "t":705600000,"p":[1,2,3],"point":"pt_00000000000000000000000009"
motion.setPointTime "point":"$point","t":70560000
layer.fade "layer":"$layer","t":705600000,"len":70560000
"#;

#[test]
fn what_a_clock_cannot_be_is_refused_and_changes_nothing() {
    let mut world = World::new();
    let id = world.called("Box");
    let refused = |world: &mut World, what: &str| {
        let was = world.project.to_files();
        let why = world.to(id, what).expect_err(what);
        assert!(world.project.to_files() == was, "{what}");
        why
    };
    for line in REFUSED.trim().lines() {
        let [what, code, say] = line.splitn(3, " | ").collect::<Vec<_>>()[..] else {
            panic!("{line}")
        };
        let what = format!("{what} ");
        let why = refused(&mut world, &what);
        assert_eq!(why.code.as_str(), code, "{line}: {why:?}");
        assert!(why.say.starts_with(say), "{line}: {why:?}");
        // Written straight into the file it is refused for the same reason.
        if let Some((_, value)) = what.split_once(r#"clock.set ""#) {
            let (field, to) = value.split_once("\":").unwrap();
            let args = format!(r#"{{"of":"{id}","path":["clock","{field}"],"to":{to}}}"#);
            if ["hold", "step"].contains(&field) {
                assert_eq!(
                    world.run("value.set", &args).unwrap_err().code,
                    why.code,
                    "{line}"
                );
            }
        }
    }
    let layer = world.layers(id)[0].clone();
    let [first, point, ..] = &layer.position.unwrap().path.unwrap().points[..] else {
        panic!()
    };
    // Nothing is at the moment at which it stands.
    let early = format!(
        r#"motion.setPointTime "point":"{}","t":-705600000,"keepRest":true"#,
        first.id
    );
    world.done(id, &early);
    let ball = world.called("Ball");
    for one in [id, ball] {
        world.done(one, r#"clock.set "rate":[0,1]"#);
    }
    for line in STILL.trim().lines() {
        let line = line.replace("$point", &point.id.to_string());
        let line = line.replace("$layer", &layer.id.to_string());
        let why = refused(&mut world, &line);
        assert!(
            why.say.starts_with("its clock stands still"),
            "{line}: {why:?}"
        );
    }
    let key = format!(r#"{{"of":"{id}","field":"at.s","t":5,{NEW}}}"#);
    assert!(world.run("motion.setValueKey", &key).is_err());
    // One without a path can still be put somewhere else, and what has its own moment too.
    world.done(ball, r#"motion.setPointAt "t":705600000,"p":[-9,1,0]"#);
    world.done(
        id,
        &format!(
            r#"motion.setPointTime "point":"{}","own":70560000"#,
            point.id
        ),
    );

    let args = format!(r#"{{"of":"{id}","path":["pinned"],"to":true}}"#);
    world.run("value.set", &args).unwrap();
    for what in [r#"clock.set "shift":5"#, r#"clock.set "rate":[1,1]"#] {
        assert_eq!(refused(&mut world, what).code, Code::Pinned);
    }
}

/// In a time that runs back what comes after is written before.
#[test]
fn before_and_after_are_as_they_are_on_screen() {
    let mut world = World::new();
    let (id, wide) = (world.called("Box"), world.called("Camera A"));
    let new = "ly_00000000000000000000000021";
    world.done(id, r#"clock.set "rate":[-1,1],"shift":2822400000"#);
    let at = |seconds: f64| Time::from_flicks((seconds * SECOND as f64) as i64);
    let weight = |world: &World, t: Time| {
        let all = layers_now(&world.project, id, world.clock(id).own(t));
        let layer = all.into_iter().find(|one| one.layer.id.to_string() == new);
        layer.unwrap().weight.unwrap()
    };
    world.done(
        id,
        &format!(r#"layer.add "layer":"{new}","take":"tk_00000000000000000000000009""#),
    );
    let first = world.project.to_files();
    for (side, [before, after]) in [("after", [1.0, 0.0]), ("before", [0.0, 1.0])] {
        let args =
            format!(r#"layer.fade "layer":"{new}","t":1411200000,"len":352800000,"side":"{side}""#);
        world.done(id, &args);
        let (early, late) = (weight(&world, at(1.0)), weight(&world, at(3.0)));
        assert_eq!([early, late], [before, after], "{side}");
        assert_eq!(weight(&world, at(2.0)), 0.0, "{side}");
        world.run("history.undo", "{}").unwrap();
        assert!(world.project.to_files() == first);
    }
    // The first key of a weight stands where the scene begins.
    world.done(id, r#"clock.set "rate":[1,1],"shift":705600000"#);
    let args = format!(r#"layer.set "layer":"{new}","weight":0.5,"t":1411200000"#);
    world.done(id, &args);
    let layers = world.layers(id);
    let layer = layers
        .iter()
        .find(|layer| layer.id.to_string() == new)
        .unwrap();
    let Value::Keys(Keys { keys, .. }) = &layer.weight else {
        panic!()
    };
    assert_eq!(
        keys.iter().map(|key| key.t.flicks()).collect::<Vec<_>>(),
        [-SECOND, SECOND]
    );

    // What a camera stands on begins at that moment and is there for that long.
    world.done(wide, r#"clock.set "rate":[-1,1],"shift":705600000"#);
    let base = |world: &World, t: i64| {
        let own = world.clock(wide).own(Time::from_flicks(t));
        let scene = world.project.placements[&wide].0;
        let rig = rig_shown(&world.project.motions[&(scene, wide)], None);
        let all = rig.unwrap().rig.as_ref().unwrap().base.clone();
        let on = all.iter().rev().find(|part| {
            part.range
                .is_none_or(|is| is.from <= own && is.end.is_none_or(|end| own < end))
        });
        on.map(|part| part.kind.clone())
    };
    let eye = |world: &World, t: i64| {
        Kept::default()
            .whereabouts(&world.project, wide, Time::from_flicks(t))
            .unwrap()
            .p
    };
    let stay = |t: i64, p: &str, len: i64| {
        format!(r#"camera.addSpan "level":"base","kind":"stay","p":{p},"t":{t},"len":{len},{NEW}"#)
    };
    let was = eye(&world, 0);
    world.done(wide, &stay(2 * SECOND, "[1,3,10]", SECOND));
    assert_eq!(
        [0, 2 * SECOND - FRAME, 3 * SECOND + FRAME].map(|t| base(&world, t)),
        [None, None, None]
    );
    for t in [2 * SECOND, 3 * SECOND - 1] {
        assert_eq!(base(&world, t).as_deref(), Some("stay"));
        assert_eq!(eye(&world, t), [1.0, 3.0, 10.0]);
    }
    assert_eq!(eye(&world, 0), was);
}

/// What stays without a place does so where the camera is seen then, and has no end.
#[test]
fn a_camera_stays_where_its_clock_has_it() {
    for clock in [
        r#""shift":705600000"#,
        r#""rate":[1,2]"#,
        r#""rate":[-1,1],"shift":2822400000"#,
    ] {
        for (name, when) in [("addSpan", "t"), ("setRig", "now")] {
            let mut world = World::new();
            let wide = world.called("Camera A");
            for (n, p) in [(0, "[0,2,14]"), (4, "[8,3,9]")] {
                let ids = format!(r#""point":"pt_{n:026}","start":"pt_{:026}""#, n + 1);
                let t = n * SECOND;
                let point = format!(r#"motion.setPointAt "t":{t},"p":{p},{ids},{NEW}"#);
                world.done(wide, &point);
            }
            world.done(wide, &format!("clock.set {clock}"));
            let eye = |world: &World, t: i64| {
                let is = whereabouts(&world.project, wide, Time::from_flicks(t));
                is.unwrap().p
            };
            let was = eye(&world, 2 * SECOND);
            assert_ne!(was, eye(&world, 3 * SECOND));
            let say = format!(
                r#"camera.{name} "level":"base","kind":"stay","{when}":{},{NEW}"#,
                2 * SECOND
            );
            world.done(wide, &say);
            for t in [2 * SECOND, 5 * SECOND / 2, 3 * SECOND] {
                let far = length(subtract(eye(&world, t), was));
                assert!(far < 1e-6, "{clock} {say} {t}: {far}");
            }
        }
    }
}

/// What was said about a camera in its own time would come at other moments with another clock.
#[test]
fn a_set_with_another_clock_takes_no_camera_that_changes() {
    let mut world = World::new();
    let wide = world.called("Camera A");
    let scene = world.project.placements[&wide].0;
    let key = format!(r#"{{"of":"{wide}","field":"body.lens","t":0,"v":20,{NEW}}}"#);
    let set = |clock: &str| {
        format!(
            r#"{{"scene":"{scene}","seed":"sd_00000000000000000000000001","camera":"{wide}","set":{{"format":"set/24","name":"One","sky":{{"kind":"day"}},"camera":"pl_00000000000000000000000002","entities":[{{"id":"en_00000000000000000000000002","name":"Eye","order":"a1","kind":"camera","category":"camera","body":{{"lens":85}}}}],"placements":[{{"id":"pl_00000000000000000000000002","entity":"en_00000000000000000000000002","order":"a1","clock":{clock}}}],"motions":[]}}}}"#
        )
    };
    world.run("motion.setValueKey", &key).unwrap();
    let was = world.project.to_files();
    let why = world
        .run("scene.applySet", &set(r#"{"shift":5}"#))
        .unwrap_err();
    assert!(why.say.contains("another clock"), "{why:?}");
    assert!(world.project.to_files() == was);
    world.run("scene.applySet", &set("{}")).unwrap();
}

#[test]
fn all_that_was_done_to_clocks_can_be_undone() {
    let mut dice = Dice(1313);
    let (mut holds, mut longer) = (0, 0);
    for _ in 0..10 {
        let mut world = World::new();
        let ids = ["Box", "Ball", "Camera A"].map(|name| world.called(name));
        let first = world.project.to_files();
        for _ in 0..100 {
            let id = ids[dice.below(3)];
            let count = world.clock(id).hold.len();
            if dice.below(2) == 0 {
                some_clock(&mut world, id, &mut dice, false);
                continue;
            }
            let (t, len) = (
                dice.below(4) as i64 * SECOND,
                1 + dice.below(SECOND as usize),
            );
            let pose = whereabouts(&world.project, id, Time::from_flicks(t)).unwrap();
            world.done(id, &format!(r#"clock.hold "t":{t},"len":{len}"#));
            holds += 1;
            longer += usize::from(world.clock(id).hold.len() == count);
            let still = |project: &Project, t: i64| {
                whereabouts(project, id, Time::from_flicks(t)).unwrap().p
            };
            for t in [t, t + len as i64] {
                assert_eq!(still(&world.project, t), pose.p, "{:?}", world.clock(id));
            }
        }
        let files = world.project.to_files();
        world.undo_all();
        assert!(world.project.to_files() == first);
        while world.steps().1 > 0 {
            world.run("history.redo", "{}").unwrap();
        }
        assert!(world.project.to_files() == files);
    }
    assert!(holds > 400 && longer > 10, "{holds} {longer}");
}
