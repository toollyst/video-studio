//! The three angles by which something is turned: as somebody gave them, over time, in another
//! order, and on something that is mirrored.

use kino_document::{ANGLES, Facing, Handle, Key, PlacementId, Rule, Turn};
use kino_evaluate::{
    Frame, Kept, Turning, angles_at, angles_of, apart_at_most, end_of, fit, gimbal,
};
use kino_math::{AxisOrder, Quat, Time, atan2, cross, dot, length, subtract};

use crate::commands::set::set_of;
use crate::path_tests::{Moving, SECOND, Three};
use crate::random::Dice;
use crate::tests::World;
use crate::{Code, Refusal};

const NEW: &str =
    r#""take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001""#;

const UPPER: &str = "ly_00000000000000000000000002";

/// In degrees, also when it is very small.
fn between(a: Three, b: Three) -> f64 {
    atan2(length(cross(a, b)), dot(a, b)).to_degrees()
}

fn apart(a: Quat, b: Quat) -> f64 {
    let Quat([x, y, z, w]) = a * b.back();
    (atan2(length([x, y, z]), w.abs()) * 2.0).to_degrees()
}

impl World {
    /// What somebody reads, and what is in the file.
    fn e(&self, id: PlacementId) -> Three {
        let (e, order) = angles_of(&self.project, id, None).unwrap();
        let at = &self.project.placements[&id].1.at;
        if let Some(Turn::Angles(written, is)) = at.q.fixed() {
            assert_eq!((*written, *is), (e, order));
        }
        e
    }

    fn angle(&mut self, id: PlacementId, axis: &str, t: f64, v: f64) -> Result<(), Refusal> {
        let t = (t * SECOND as f64) as i64;
        let args = format!(r#"{{"of":"{id}","field":"turn.{axis}","t":{t},"v":{v},{NEW}}}"#);
        self.run("motion.setValueKey", &args).map(|_| ())
    }

    fn frames(&self, id: PlacementId, frames: i64) -> impl Iterator<Item = Frame> {
        let mut kept = Kept::default();
        let at = |n| Time::from_flicks(n * SECOND / 24);
        (0..frames).map(move |n| kept.frame_at(&self.project, id, at(n)).unwrap())
    }

    /// How it is turned at every one of so many frames.
    fn turns(&self, id: PlacementId, frames: i64) -> Vec<Quat> {
        let turn = |is: Frame| Quat::from_axes(is.turn).unwrap();
        self.frames(id, frames).map(turn).collect()
    }
}

fn handle(t: i64, v: f64) -> Handle<f64> {
    let mut handle = Handle::default();
    (handle.t, handle.v) = (Time::from_flicks(t), v);
    handle
}

/// How far two of these are apart at most.
fn most(a: &[Quat], b: &[Quat]) -> f64 {
    assert_eq!(a.len(), b.len());
    let all = a.iter().zip(b).map(|(a, b)| apart(*a, *b));
    all.fold(0.0, f64::max)
}

impl Moving {
    /// One of the fields: the others are what somebody reads there, like the page does it.
    fn types(&mut self, axis: usize, angle: f64) {
        let mut e = self.world.e(self.id);
        e[axis] = angle;
        self.did(&format!(r#"placement.rotate "e":{e:?}"#));
        assert_eq!(self.world.e(self.id), e);
    }

    /// Turned like this and by nothing else.
    fn standing(e: Three) -> Self {
        let mut moving = Self::new();
        moving.did(&format!(r#"setFacing "kind":"stand",{NEW}"#));
        moving.did(&format!(r#"placement.rotate "e":{e:?}"#));
        moving
    }

    /// Something else, of this size and turned like that.
    fn other(&mut self, size: &str, e: &str) -> PlacementId {
        let on = self.world.called("Ball");
        for (name, args) in [
            ("scale", format!("\"s\":{size}")),
            ("rotate", format!("\"e\":{e}")),
        ] {
            let args = format!(r#"{{"placement":"{on}",{args}}}"#);
            self.world.run(&format!("placement.{name}"), &args).unwrap();
        }
        on
    }

    fn key(&mut self, axis: &str, t: f64, v: f64) {
        self.world.angle(self.id, axis, t, v).unwrap();
    }

    /// Takes the key of x at this second away, or all.
    fn forget(&mut self, t: i64, all: bool) {
        let (id, t) = (self.id, t * SECOND);
        let args = format!(r#"{{"of":"{id}","field":"turn.x","t":{t},"all":{all}}}"#);
        self.world.run("motion.deleteKeys", &args).unwrap();
    }

    fn facing_now(&mut self) -> &mut Facing {
        let motion = self.world.project.motions.values_mut().next().unwrap();
        motion.takes[0].layers[0].facing.get_or_insert_default()
    }

    fn looks_back(&mut self) -> bool {
        self.facing_now().along.as_ref().unwrap().backwards
    }

    fn facing(&self, t: i64) -> Three {
        let t = Time::from_flicks(t);
        kino_evaluate::whereabouts(&self.world.project, self.id, t)
            .unwrap()
            .facing
    }
}

#[test]
fn an_angle_stays_what_somebody_typed() {
    let mut moving = Moving::new();
    let points = moving.points();
    let begin = moving.world.e(moving.id);
    let looked: Vec<_> = (0..9).map(|n| moving.facing(n * SECOND / 4)).collect();
    // 100 stays 100, and 0 is the begin again, with what was there around y.
    let steps: [&[(usize, f64)]; 5] = [
        &[(0, 100.0), (2, 20.0), (2, 0.0), (0, 0.0)],
        &[(0, 400.0), (0, 0.0)],
        // Around y and z are the same there, and each keeps its own.
        &[(0, 90.0), (2, 45.0), (2, 0.0), (0, 0.0)],
        &[(0, -90.0), (2, -20.0), (0, 0.0), (2, 0.0)],
        &[(2, 180.0), (0, 10.0), (0, 180.0), (0, 0.0), (2, 0.0)],
    ];
    for side in [begin[1], 135.0] {
        moving.types(1, side);
        let there = moving.points();
        for steps in steps {
            for (axis, angle) in steps {
                moving.types(*axis, *angle);
                assert!(!moving.looks_back(), "{steps:?}");
                assert!(moving.points() == there, "{steps:?}");
            }
            assert_eq!(moving.world.e(moving.id), [0.0, side, 0.0], "{steps:?}");
        }
        moving.types(1, begin[1]);
    }
    for (is, was) in moving.points().iter().zip(&points) {
        assert!(length(subtract(is.p, was.p)) < 1e-5);
    }
    let is = (0..9).map(|n| moving.facing(n * SECOND / 4));
    assert!(is.zip(looked).all(|(is, was)| between(is, was) < 1e-6));

    // The path is turned just as far around y.
    let middle = moving.world.project.placements[&moving.id].1.at.p.fixed();
    let middle = *middle.unwrap();
    let before = moving.points();
    moving.types(1, begin[1] + 30.0);
    let turn = AxisOrder::default().turn([0.0, 30.0, 0.0]);
    for (is, was) in moving.points().iter().zip(&before) {
        let wanted = turn.turn(subtract(was.p, middle));
        assert!(length(subtract(subtract(is.p, middle), wanted)) < 1e-5);
    }
}

#[test]
fn leaning_it_step_by_step_never_turns_it_around() {
    // Upside down, and then over 0: it never looks back, whatever `backwards` says.
    for backwards in [false, true] {
        let mut moving = Moving::new();
        moving.did(&format!(
            r#"setFacing "kind":"along","backwards":{backwards},{NEW}"#
        ));
        // Written as four numbers first, as in every older project.
        let q = AxisOrder::default().turn([-10.0, moving.world.e(moving.id)[1], 180.0]);
        moving.did(&format!(r#"placement.rotate "q":{:?}"#, q.0));
        let (back, mut last) = (moving.looks_back(), moving.facing(SECOND));
        for x in -10..=10 {
            let e = moving.world.e(moving.id);
            let x = f64::from(x);
            // What it read could be the same turn, said otherwise.
            let over = (e[2].abs() - 180.0).abs() < 1.0;
            moving.types(0, if over { x } else { 180.0 - x });
            let is = moving.facing(SECOND);
            assert!(between(is, last) < 2.0, "{x} {backwards}");
            assert_eq!(moving.looks_back(), back);
            last = is;
        }
    }
}

#[test]
fn what_leans_further_than_half_a_turn_gets_its_path_later() {
    let mut moving = Moving::new();
    let (id, points) = (moving.id, moving.points());
    let side = moving.world.e(id)[1];
    moving.did(&format!(r#"placement.rotate "e":[0,{side},0]"#));
    let wanted: Vec<_> = (0..9).map(|n| moving.facing(n * SECOND / 4)).collect();
    // The same path, only that it was leant before it looked along that.
    for lean in [200.0, 100.0, -170.0, 360.0] {
        let mut moving = Moving::new();
        moving.world.project.motions.clear();
        let placements = moving.world.project.placements.values_mut();
        placements.for_each(|(_, placement)| placement.moves = false);
        moving.did(&format!(r#"placement.rotate "e":[{lean},{side},0]"#));
        moving.did(&format!(r#"setFacing "kind":"along",{NEW}"#));
        for point in &points {
            let (t, p) = (point.t.unwrap().flicks(), point.p);
            moving.did(&format!(
                r#"setPointAt "t":{t},"p":{p:?},"point":"{}","start":"pt_00000000000000000000000001",{NEW}"#,
                point.id
            ));
        }
        let leant = moving.world.turns(id, 30);
        let back = AxisOrder::default().turn([-lean, 0.0, 0.0]);
        for (n, wanted) in wanted.iter().enumerate() {
            let is = (leant[n * 6 % 30] * back).turn([0.0, 0.0, 1.0]);
            let wanted = if n * 6 < 30 { *wanted } else { is };
            assert!(dot(is, wanted) > 0.0, "{lean} {n}: {is:?} {wanted:?}");
        }
    }
}

/// Keys at some moments, anywhere within some turns.
fn some_axes(dice: &mut Dice, far: f64) -> kino_document::TurnAxes {
    let mut axes = kino_document::TurnAxes {
        order: AxisOrder::ALL[dice.below(6)].1,
        ..Default::default()
    };
    for axis in axes.all_mut() {
        let mut t = 0;
        for _ in 0..dice.below(4) {
            t += SECOND / 24 * (4 + dice.below(24) as i64);
            axis.keys.push(Key {
                t: Time::from_flicks(t),
                v: (dice.below(20_001) as f64 / 10_000.0 - 1.0) * far,
                shape: ["auto", "line", "step"][dice.below(3)].into(),
                ..Key::default()
            });
        }
    }
    axes
}

#[test]
fn another_order_turns_it_the_same_way() {
    let mut dice = Dice(40);
    let still = Turn::Angles([10.0, 20.0, 30.0], AxisOrder::default());
    let (mut worst, mut keys) = (0.0_f64, 0);
    for round in 0..200 {
        let axes = some_axes(&mut dice, 180.0);
        let (axes, still) = (&axes, &still);
        let was = Turning { axes, still };
        for (name, order) in AxisOrder::ALL {
            let new = Turn::Angles(order.near(Quat(still.q()), still.angles(axes.order)), order);
            let made = fit(was, order, &new, &|q| q).unwrap();
            let (axes, still) = (&made, &new);
            let is = Turning { axes, still };
            let mut off = 0.0_f64;
            for rate in [24, 60] {
                for n in 0..5 * rate {
                    let t = Time::from_flicks(n * SECOND / rate);
                    let turn =
                        |is: Turning| is.axes.order.turn(angles_at(is.axes, is.still, t, false));
                    off = off.max(apart(turn(was), turn(is)));
                }
            }
            let said = apart_at_most(was, is);
            assert!(off < 0.1, "{round} {name}: {off}, {:?}", was.axes);
            assert!(said >= off - 0.01, "{round} {name}: {said} {off}");
            worst = worst.max(off);
            keys = keys.max(made.moments().count());
        }
    }
    println!("{worst} degrees at most, with {keys} keys at most");
}

#[test]
fn how_often_it_goes_around_stays() {
    let mut moving = Moving::new();
    let id = moving.id;
    moving.key("x", 0.0, 0.0);
    moving.key("x", 2.0, 1260.0);
    let before = moving.world.turns(id, 60);
    for (name, order) in AxisOrder::ALL.into_iter().rev() {
        moving.did(&format!(r#"setRotationOrder "order":"{name}""#));
        let axes = moving.facing_now().axes.clone().unwrap();
        assert_eq!(axes.order, order);
        let still = moving.world.project.placements[&id].1.at.q.fixed();
        let [from, to] = [0, 2 * SECOND].map(|t| {
            let t = Time::from_flicks(t);
            angles_at(&axes, still.unwrap(), t, false)[0]
        });
        assert!((to - from - 1260.0).abs() < 1e-3, "{name}: {from} {to}");
        assert!(most(&before, &moving.world.turns(id, 60)) < 0.1, "{name}");
    }
}

#[test]
fn how_much_two_axes_overlap() {
    let much = |x| AxisOrder::default().overlap([x, 30.0, 70.0]);
    let all = [0.0, 45.0, 90.0, 135.0, -90.0].into_iter();
    for (x, wanted) in all.zip([0.0, 50.0, 100.0, 50.0, 100.0]) {
        assert!((much(x) - wanted).abs() < 1e-6, "{x}: {}", much(x));
    }
    let key = |t: i64, v| Key {
        t: Time::from_flicks(t * SECOND),
        v,
        shape: "line".into(),
        ..Key::default()
    };
    let mut axes = kino_document::TurnAxes::default();
    axes.x.keys = vec![key(0, 0.0), key(2, 180.0)];
    let (axes, still) = (&axes, &Turn::default());
    let is = Turning { axes, still };
    let (now, worst, at) = gimbal(is, Time::from_flicks(SECOND / 2));
    assert!((now - 50.0).abs() < 1e-6 && worst > 99.9, "{now} {worst}");
    let off = at.unwrap().flicks() - SECOND;
    assert!(off.abs() <= SECOND / 120, "{off}");
}

#[test]
fn one_angle_has_its_own_keys() {
    let mut moving = Moving::new();
    let id = moving.id;
    moving.did(r#"placement.rotate "e":[5,33.3,-7.7]"#);
    let begin = moving.world.project.to_files();
    let begins = moving.world.steps().0;
    for (t, v) in [(0.0, 5.0), (1.0, 90.0), (2.0, 45.0), (2.0, 60.0)] {
        moving.key("x", t, v);
    }
    let still = *moving.world.project.placements[&id].1.at.q.fixed().unwrap();
    let axes = moving.facing_now().axes.clone().unwrap();
    let at = |t: i64| angles_at(&axes, &still, Time::from_flicks(t), false);
    for n in 0..60 {
        let [x, y, z] = at(n * SECOND / 24);
        assert_eq!([y, z], [33.3, -7.7]);
        assert!((5.0..=91.0).contains(&x), "{x}");
    }
    assert_eq!(at(2 * SECOND)[0], 60.0);
    // It turns like that also when it goes along its path, and `turn.x` is what is said.
    let t = Time::from_flicks(2 * SECOND);
    let said = kino_evaluate::said(&moving.world.project, id, ANGLES[0], t, None, false);
    assert_eq!(said.unwrap().value().1.to::<f64>().unwrap(), 60.0);

    // Nobody saw it as long as it looked where its path goes, so nothing of it stays.
    moving.forget(2, true);
    assert_eq!(moving.facing_now().axes, None);
    assert_eq!(moving.world.e(id), [5.0, 33.3, -7.7]);

    let end = moving.world.project.to_files();
    let steps = moving.world.steps().0 - begins;
    for (name, files) in [("history.undo", begin), ("history.redo", end)] {
        (0..steps).for_each(|_| drop(moving.world.run(name, "{}").unwrap()));
        assert!(moving.world.project.to_files() == files, "{name}");
    }
}

#[test]
fn without_its_last_key_an_angle_stays_as_it_was_seen() {
    // One after the other, or all at once.
    for (first, all) in [(0, false), (2, true)] {
        let mut moving = Moving::standing([5.0, 33.3, -7.7]);
        moving.key("x", 0.0, 20.0);
        moving.key("x", 2.0, 60.0);
        (first..=2).step_by(2).for_each(|t| moving.forget(t, all));
        assert_eq!(moving.world.e(moving.id), [60.0, 33.3, -7.7]);
        assert_eq!(moving.facing_now().axes, None);
    }
    // Another layer that is made by hand goes on, and then it is left to that.
    let mut moving = Moving::standing([5.0, 33.3, -7.7]);
    moving.did(&format!(r#"layer.add "mode":"over","layer":"{UPPER}""#));
    moving.key("x", 2.0, 60.0);
    moving.forget(2, true);
    assert_eq!(moving.world.e(moving.id), [5.0, 33.3, -7.7]);
}

#[test]
fn an_angle_counts_as_long_as_there_is_no_path_to_look_along() {
    let mut world = World::new();
    let ball = world.called("Ball");
    let args = format!(r#"{{"placement":"{ball}","kind":"along",{NEW}}}"#);
    world.run("motion.setFacing", &args).unwrap();
    world.angle(ball, "x", 0.0, 0.0).unwrap();
    world.angle(ball, "x", 2.0, 90.0).unwrap();
    let turns = |world: &World| {
        let all = world.turns(ball, 49);
        apart(all[0], all[48])
    };
    assert!((turns(&world) - 90.0).abs() < 1e-6, "{}", turns(&world));
    // A path that only begins long after that is there all the same.
    let point =
        r#""point":"pt_00000000000000000000000008","start":"pt_00000000000000000000000009""#;
    let t = 9 * SECOND;
    let args = format!(r#"{{"placement":"{ball}","t":{t},"p":[5,0,0],{point},{NEW}}}"#);
    world.run("motion.setPointAt", &args).unwrap();
    let mut motions = world.project.motions.values_mut();
    let motion = motions.find(|one| one.placement == ball).unwrap();
    let position = motion.takes[0].layers[0].position.as_mut().unwrap();
    position.path.as_mut().unwrap().points[0].t = Some(Time::from_flicks(5 * SECOND));
    world.project.check();
    assert!(turns(&world) < 1e-9, "{}", turns(&world));
}

#[test]
fn no_angle_goes_around_more_often_than_anybody_can_count() {
    let mut moving = Moving::standing([0.0, 20.0, 0.0]);
    let id = moving.id;
    moving.key("x", 0.0, 0.0);
    moving.key("x", 2.0, 1e6);
    let files = moving.world.project.to_files();
    // Neither a key nor its handle can go further, and nothing is turned that far with the rest.
    for (axis, v) in [("x", 1_000_001.0), ("y", 1e12), ("z", -1e12)] {
        for t in [1.0, 2.0] {
            let refused = moving.world.angle(id, axis, t, v).unwrap_err();
            assert_eq!(refused.code, Code::BadNumber, "{axis} {v}");
        }
    }
    let out = r#""shape":"free","out":{"t":9,"v":1e12}"#;
    let args = format!(r#"{{"of":"{id}","field":"turn.x","t":0,{out}}}"#);
    let refused = moving.world.run("motion.setKeyShape", &args);
    assert_eq!(refused.unwrap_err().code, Code::BadNumber);
    let refused = moving.does(r#"placement.rotate "e":[90,20,0]"#);
    assert_eq!(refused.unwrap_err().code, Code::BadNumber);
    assert!(moving.world.project.to_files() == files);
    // That much can be counted.
    let before = moving.world.turns(id, 60);
    moving.did(r#"setRotationOrder "order":"ZYX""#);
    assert!(most(&before, &moving.world.turns(id, 60)) < 0.1);
    // So can what takes a hundred years.
    let mut moving = Moving::new();
    moving.key("x", 0.0, 0.0);
    moving.key("x", 3e9, 900.0);
    moving.did(r#"setRotationOrder "order":"XYZ""#);
    // A handle can lead beyond that in between. There it can be forgotten all the same.
    let mut moving = Moving::standing([0.0; 3]);
    moving.key("x", 0.0, 1e6);
    moving.key("x", 2.0, 1e6);
    let key = &mut moving.facing_now().axes.as_mut().unwrap().x.keys[0];
    key.shape = "free".into();
    key.out = Some(handle(SECOND, 1e6));
    moving.forget(1, true);
    assert!((0.1..360.0).contains(&moving.world.e(id)[0]));

    // A file can say anything. It says so, and nothing begins to count.
    for v in [2e6, 1e12, -1e300, f64::INFINITY] {
        for leads in [false, true] {
            let mut moving = Moving::standing([0.0; 3]);
            moving.key("x", 0.0, 0.0);
            moving.key("x", 2.0, 90.0);
            let on = moving.other("[1,1,1]", "[10,20,30]");
            let key = &mut moving.facing_now().axes.as_mut().unwrap().x.keys[0];
            if leads {
                key.out = Some(handle(9, v));
            } else {
                key.v = v;
            }
            moving.world.project.check();
            let broken = moving.world.project.broken().iter().map(|one| one.rule);
            assert_eq!(broken.collect::<Vec<_>>(), [Rule::Numbers]);
            for what in [
                r#"setRotationOrder "order":"ZYX""#.to_string(),
                format!(r#"placement.setParent "parent":"{on}""#),
            ] {
                let refused = moving.does(&what).unwrap_err();
                assert!(moving.world.project.broken().len() == 1, "{v} {refused:?}");
            }
            moving.forget(0, true);
            assert!(moving.world.project.broken().is_empty());
        }
    }
}

#[test]
fn what_only_adds_keeps_its_own_order() {
    let mut moving = Moving::standing([0.0; 3]);
    let id = moving.id;
    moving.key("x", 0.0, 10.0);
    moving.key("x", 2.0, 70.0);
    moving.did(&format!(r#"layer.add "mode":"add","layer":"{UPPER}""#));
    moving.key("z", 1.0, 30.0);
    let before = moving.world.turns(id, 60);
    moving.did(r#"setRotationOrder "order":"ZXY""#);
    assert!(most(&before, &moving.world.turns(id, 60)) < 0.1);
    let orders = |moving: &Moving| {
        let motion = moving.world.project.motions.values().next().unwrap();
        let all = motion.layers().iter().filter_map(|layer| layer.turning());
        all.map(|axes| axes.order.name()).collect::<Vec<_>>()
    };
    assert_eq!(orders(&moving), ["ZXY", "YXZ"]);
    // It is turned like before, whatever that one says.
    let before = moving.world.turns(id, 60);
    moving.did(r#"placement.rotate "e":[0,0,30]"#);
    let aside = AxisOrder::named("ZXY").unwrap().turn([0.0, 0.0, 30.0]);
    let wanted: Vec<_> = before.iter().map(|q| aside * *q).collect();
    assert!(most(&wanted, &moving.world.turns(id, 60)) < 1e-6);
    // Once it covers, both have to be in one order, and that is how to get there.
    moving.did(&format!(r#"layer.set "layer":"{UPPER}","mode":"over""#));
    let refused = moving.does(r#"placement.rotate "e":[0,0,0]"#);
    assert_eq!(refused.unwrap_err().code, Code::BadValue);
    moving.did(r#"setRotationOrder "order":"ZXY""#);
    assert_eq!(orders(&moving), ["ZXY", "ZXY"]);
    moving.did(r#"placement.rotate "e":[0,0,0]"#);
}

/// Box and camera along a path, on something that is mirrored. What is seen of a box, and which
/// way a camera looks, stays at every moment. Not so what has its front between two axes: there
/// no size below 0 in one direction leaves it both upright and in front.
#[test]
fn nothing_looks_back_on_something_mirrored() {
    let mut worst = 0.0_f64;
    for size in ["[1,1,1]", "[-1,1,1]", "[1,-1,1]", "[1,1,-1]", "[-2,2,2]"] {
        for (axis, to) in [(2, 1.0), (0, 1.0), (2, -1.0), (0, -1.0)] {
            for what in ["box", "alone", "camera"] {
                let mut front = [0.0; 3];
                front[axis] = to;
                let mut moving = Moving::new();
                let id = moving.id;
                // What is up stays up: on something that leans a path leads another way.
                let on = moving.other(size, "[0,50,0]");
                let is = moving.world.project.placements[&id].1.entity;
                if what == "camera" {
                    let camera = moving.world.called("Camera A");
                    let camera = moving.world.project.placements[&camera].1.entity;
                    let camera = moving.world.project.entities[&camera].clone();
                    front = camera.forward;
                    let entity = moving.world.project.entities.get_mut(&is).unwrap();
                    (entity.kind, entity.body) = (camera.kind, camera.body);
                }
                moving.world.project.entities.get_mut(&is).unwrap().forward = front;
                moving.did(r#"placement.rotate "e":[15,40,5]"#);
                moving.did(&format!(r#"setFacing "kind":"along",{NEW}"#));
                let seen = |moving: &Moving| {
                    [0.0, 0.4, 1.1, 1.9].map(|t| {
                        let t = Time::from_flicks((t * SECOND as f64) as i64);
                        let project = &moving.world.project;
                        let is = Kept::default().frame_at(project, id, t);
                        // The size of a camera is only for what goes along with it.
                        let is = is.unwrap();
                        let axes = if what == "camera" { is.turn } else { is.axes() };
                        let drawn: Three = std::array::from_fn(|i| {
                            (0..3).map(|axis| axes[axis][i] * front[axis]).sum()
                        });
                        (drawn, moving.facing(t.flicks()), axes)
                    })
                };
                let before = seen(&moving);
                let inherits = what != "alone";
                moving.did(&format!(
                    r#"placement.setParent "parent":"{on}","inheritScale":{inherits},"t":0"#
                ));
                let after = seen(&moving);
                for ((drawn, facing, _), (is, says, _)) in before.iter().zip(&after) {
                    let off = between(*drawn, *is).max(between(*facing, *says));
                    assert!(off < 1.0, "{size} {front:?} {what}: {off}");
                    worst = worst.max(off);
                }
                let [was, is] = [&before, &after].map(|all| all[0].2);
                for (was, is) in was.as_flattened().iter().zip(is.as_flattened()) {
                    assert!((was - is).abs() < 1e-6, "{size} {front:?} {what}");
                }
            }
        }
    }
    println!("{worst} degrees at most");
}

#[test]
fn what_turns_over_time_turns_with_everything_else() {
    let mut moving = Moving::standing([0.0; 3]);
    let id = moving.id;
    moving.key("x", 0.0, 0.0);
    moving.key("x", 2.0, 400.0);
    moving.key("y", 0.5, 10.0);
    moving.key("y", 1.5, 80.0);
    moving.key("z", 1.0, 30.0);
    let before = moving.world.turns(id, 60);
    let files = moving.world.project.to_files();

    // All of it comes along when it is turned to the side.
    moving.did(r#"placement.rotate "e":[0,25,0]"#);
    let aside = AxisOrder::default().turn([0.0, 25.0, 0.0]);
    let wanted: Vec<_> = before.iter().map(|q| aside * *q).collect();
    assert!(most(&wanted, &moving.world.turns(id, 60)) < 1e-6);
    // The angles of it do not mean anything in another order.
    let refused = moving.does(r#"placement.rotate "e":[0,0,0],"order":"XYZ""#);
    assert_eq!(refused.unwrap_err().code, Code::BadValue);
    moving.world.run("history.undo", "{}").unwrap();
    assert!(moving.world.project.to_files() == files);

    // It goes along with something that is turned and larger, or mirrored, and by itself again.
    for size in ["[2,2,2]", "[-1,1,1]"] {
        let on = moving.other(size, "[20,50,-10]");
        for parent in [format!("\"{on}\""), "null".into()] {
            moving.did(&format!(r#"placement.setParent "parent":{parent}"#));
            // What is drawn is the same, mirrored or not.
            for (n, (is, was)) in moving.world.frames(id, 60).zip(&before).enumerate() {
                let all = is.axes().into_iter().zip(was.to_axes().unwrap());
                let off = all.map(|(is, was)| between(is, was)).fold(0.0, f64::max);
                assert!(off < 0.1, "{size} {parent} {n}: {off}");
            }
        }
    }
}

#[test]
fn a_set_brings_the_angles_of_its_camera() {
    let mut world = World::new();
    let camera = world.called("Camera A");
    world.angle(camera, "y", 0.0, 0.0).unwrap();
    world.angle(camera, "y", 2.0, 400.0).unwrap();
    let turns = world.turns(camera, 60);
    let scene = world.project.placements[&camera].0;
    let set = set_of(&world.project, scene).unwrap().text;
    let set = set.replace('\n', " ");
    let seed = r#""seed":"sd_01kdvdna01e008000000000001""#;
    let alone = format!(r#"{{"scene":"{scene}","set":{set},{seed}}}"#);
    let onto = alone.replace(seed, &format!(r#"{seed},"camera":"{camera}""#));
    let files = world.project.to_files();
    // One that turns over time is somebody's work, even when it goes nowhere.
    let refused = world.run("scene.applySet", &onto).unwrap_err();
    assert_eq!(refused.code, Code::BadValue);
    assert!(world.project.to_files() == files);

    // One that stands still turns like that of the set, also when its lens changes with time, or
    // it looks along a path that it does not have.
    let lens = format!(r#"{{"of":"{camera}","field":"body.lens","t":9,"v":50,{NEW}}}"#);
    let along = format!(r#"{{"placement":"{camera}","kind":"along",{NEW}}}"#);
    let has = [
        None,
        Some(("motion.setValueKey", lens)),
        Some(("motion.setFacing", along)),
    ];
    for (has, channels) in has.iter().zip([0, 1, 0]) {
        let mut world = World::new();
        if let Some((name, args)) = has {
            world.run(name, args).unwrap();
        }
        world.run("scene.applySet", &onto).unwrap();
        assert!(most(&turns, &world.turns(camera, 60)) < 1e-9, "{has:?}");
        let layer = &world.project.motions[&(scene, camera)].layers()[0];
        assert_eq!(layer.channels.len(), channels);
    }
    // And dropped with a camera of its own, that one turns.
    let mut world = World::new();
    let before: Vec<_> = world.project.placements.keys().copied().collect();
    world.run("scene.applySet", &alone).unwrap();
    let motions = world.project.motions.values();
    let mut new = motions.filter(|one| !before.contains(&one.placement));
    let new = new.find(|one| one.layers().iter().any(|layer| layer.turning().is_some()));
    let new = new.unwrap().placement;
    assert!(most(&turns, &world.turns(new, 60)) < 1e-9);
}

#[test]
fn what_does_not_say_how_it_is_turned_is_refused() {
    let mut moving = Moving::new();
    let files = moving.world.project.to_files();
    for (args, code) in [
        (r#""q":[0,0,0,1],"e":[0,0,0]"#, Code::BadValue),
        (r#""alone":true"#, Code::BadValue),
        (r#""q":[0,0,0,1],"order":"XYZ""#, Code::BadValue),
        (r#""e":[0,0,0],"order":"XXZ""#, Code::BadValue),
        (r#""e":[0,1000001,0]"#, Code::OutOfRange),
    ] {
        let refused = moving.does(&format!("placement.rotate {args}"));
        assert_eq!(refused.unwrap_err().code, code, "{args}");
    }
    let order = moving.does(r#"setRotationOrder "order":"ABC""#);
    assert_eq!(order.unwrap_err().code, Code::BadValue);
    assert!(moving.world.project.to_files() == files);
    // A scene goes on until the last key of an angle.
    let scene = moving.world.project.placements[&moving.id].0;
    let ends = |world: &World| end_of(&world.project, scene);
    let before = ends(&moving.world);
    moving.world.angle(moving.id, "z", 50.0, 10.0).unwrap();
    assert!(ends(&moving.world) != before);
}
