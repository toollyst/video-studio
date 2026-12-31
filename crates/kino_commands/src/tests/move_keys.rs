//! Several keys at once.

use kino_document::{Channel, PlacementId};
use kino_evaluate::said;
use kino_math::Time;

use crate::tests::World;
use crate::tests::path::SECOND;
use crate::tests::random::Dice;

const RADIUS: &str = "body.params.radius";
const NEW: &str =
    r#","take":"tk_00000000000000000000000001","layer":"ly_00000000000000000000000001""#;

impl World {
    /// Says what a value is at these moments, in tenths of a second.
    fn keys(&mut self, of: PlacementId, field: &str, all: &[(i64, &str)]) {
        for (t, v) in all {
            let t = t * SECOND / 10;
            let args = format!(r#"{{"of":"{of}","field":"{field}","t":{t},"v":{v}{NEW}}}"#);
            self.run("motion.setValueKey", &args).unwrap();
        }
    }

    /// Does it to the keys of one value at these tenths of a second, or gives the code.
    fn takes(
        &mut self,
        of: PlacementId,
        (field, at): (&str, &[i64]),
        more: &str,
    ) -> Result<(), &'static str> {
        let at: Vec<_> = at.iter().map(|t| (t * SECOND / 10).to_string()).collect();
        let keys = format!(r#"[{{"field":"{field}","at":[{}]}}]"#, at.join(","));
        let args = format!(r#"{{"of":"{of}","keys":{keys},{more}}}"#);
        let did = self.run("motion.moveKeys", &args);
        did.map(|_| ()).map_err(|refusal| refusal.code.as_str())
    }

    /// When the keys of a value are, in thousandths of a second, and what they say.
    fn told(&self, of: PlacementId, field: &str) -> Vec<(i64, String)> {
        let is = said(&self.project, of, field, Time::default(), None, true);
        let keys = is
            .and_then(|is| is.channel)
            .map_or(Vec::new(), |channel: Channel| channel.keys);
        let all = keys.iter().map(|key| {
            let mut v = String::new();
            key.v.write_line(&mut v);
            (key.t.flicks() * 1000 / SECOND, v.trim_end().into())
        });
        all.collect()
    }
}

fn told(all: &[(i64, &str)]) -> Vec<(i64, String)> {
    all.iter().map(|(t, v)| (*t, (*v).into())).collect()
}

#[test]
fn keys_go_together_and_never_past_one_that_stays() {
    let mut world = World::new();
    let ball = world.called("Ball");
    world.keys(ball, RADIUS, &[(0, "1"), (10, "2"), (20, "0.5"), (40, "3")]);
    let half = SECOND / 2;
    world
        .takes(
            ball,
            (RADIUS, &[20, 10]),
            &format!(r#""by":{half},"add":0.1"#),
        )
        .unwrap();
    let is = [(0, "1"), (1500, "2.1"), (2500, "0.6"), (4000, "3")];
    assert_eq!(world.told(ball, RADIUS), told(&is));
    // Twice as far is past the last one. As near as possible is a thousandth before it.
    let far = format!(r#""by":{}"#, 2 * SECOND);
    let both = (RADIUS, &[15, 25][..]);
    assert_eq!(world.takes(ball, both, &far), Err("outOfRange"));
    assert_eq!(world.told(ball, RADIUS), told(&is));
    world
        .takes(ball, both, &format!(r#"{far},"nearest":true"#))
        .unwrap();
    let is = [(0, "1"), (2999, "2.1"), (3999, "0.6"), (4000, "3")];
    assert_eq!(world.told(ball, RADIUS), told(&is));
    // Nothing is smaller than nothing, and all of them go as far as each can.
    let less = r#""add":-1"#;
    let both = (RADIUS, &[0, 40][..]);
    assert_eq!(world.takes(ball, both, r#""add":-2"#), Err("outOfRange"));
    world.takes(ball, both, less).unwrap();
    world
        .takes(ball, both, r#""add":-9,"nearest":true"#)
        .unwrap();
    let is = [(0, "0"), (2999, "2.1"), (3999, "0.6"), (4000, "2")];
    assert_eq!(world.told(ball, RADIUS), told(&is));
    // The motion goes on until its last key.
    world
        .takes(ball, (RADIUS, &[40]), &format!(r#""by":{SECOND}"#))
        .unwrap();
    let range = world.project.motions.values().next_back().unwrap().takes[0].range;
    assert_eq!(range.map(Time::flicks), [0, 5 * SECOND]);
}

#[test]
fn all_that_is_said_at_one_moment_goes_along() {
    let mut world = World::new();
    let ball = world.called("Ball");
    world.keys(ball, RADIUS, &[(0, "1"), (10, "2")]);
    world.keys(ball, "at.s", &[(10, "[2,2,2]"), (30, "[1,1,1]")]);
    world.keys(ball, "turn.y", &[(5, "0"), (10, "90")]);
    let (from, to) = (SECOND, 2 * SECOND);
    world
        .run(
            "motion.moveKeys",
            &format!(r#"{{"of":"{ball}","from":{from},"t":{to}}}"#),
        )
        .unwrap();
    let seen = |field: &str| world.told(ball, field).into_iter().map(|(t, _)| t);
    assert_eq!(seen(RADIUS).collect::<Vec<_>>(), [0, 2000]);
    assert_eq!(seen("at.s").collect::<Vec<_>>(), [2000, 3000]);
    assert_eq!(seen("turn.y").collect::<Vec<_>>(), [500, 2000]);
    // The nearest of all neighbors is in the way of every one.
    world
        .run(
            "motion.moveKeys",
            &format!(
                r#"{{"of":"{ball}","from":{to},"t":{},"nearest":true}}"#,
                9 * SECOND
            ),
        )
        .unwrap();
    let all = [RADIUS, "at.s", "turn.y"].map(|field| world.told(ball, field));
    assert_eq!([all[0][1].0, all[1][0].0, all[2][1].0], [2999; 3]);
    let refused = |world: &mut World, args: &str| {
        let args = format!(r#"{{"of":"{ball}",{args}}}"#);
        let refused = world.run("motion.moveKeys", &args).unwrap_err();
        refused.code.as_str()
    };
    let size = r#""keys":[{"field":"at.s","at":[0]}]"#;
    let color = r#""keys":[{"field":"at.s","att":[0]}],"by":1"#;
    for (args, code) in [
        (r#""from":0"#.to_string(), "badValue"),
        (format!(r#""from":{},"t":0"#, 8 * SECOND), "unknownId"),
        (format!("{size},\"by\":1"), "unknownId"),
        (color.into(), "badValue"),
        (r#""by":5"#.into(), "badValue"),
        (r#""by":5,"from":0,"t":9"#.into(), "badValue"),
        (format!("{size},\"by\":5,\"from\":0"), "badValue"),
    ] {
        assert_eq!(refused(&mut world, &args), code, "{args}");
    }
}

#[test]
fn keys_say_the_same_again_somewhere_else() {
    let mut world = World::new();
    let ball = world.called("Ball");
    world.keys(ball, RADIUS, &[(0, "1"), (10, "2"), (15, "4")]);
    world.keys(ball, "at.s", &[(5, "[2,2,2]")]);
    let others = world.project.placements.keys().filter(|id| **id != ball);
    let others: Vec<_> = others.copied().collect();
    let copy = |world: &mut World, to: PlacementId, t: i64| {
        let keys = format!(
            r#"[{{"field":"{RADIUS}","at":[0,{SECOND}]}},{{"field":"at.s","at":[{}]}}]"#,
            SECOND / 2
        );
        let args = format!(r#"{{"from":"{ball}","keys":{keys},"to":"{to}","t":{t}{NEW}}}"#);
        world.run("motion.copyKeys", &args).unwrap();
    };
    // Half a second later one of them is where another one is already.
    copy(&mut world, ball, SECOND / 2);
    let is = [(0, "1"), (500, "1"), (1000, "2"), (1500, "2")];
    assert_eq!(world.told(ball, RADIUS), told(&is));
    let is = [(500, "[2,2,2]"), (1000, "[2,2,2]")];
    assert_eq!(world.told(ball, "at.s"), told(&is));
    let mut sizes = 0;
    for to in others {
        copy(&mut world, to, 3 * SECOND);
        // Everything has a size, and not all of it a radius.
        sizes += usize::from(world.told(to, "at.s") == told(&[(3500, "[2,2,2]")]));
        assert!([0, 2].contains(&world.told(to, RADIUS).len()));
    }
    assert!(sizes > 0);
}

#[test]
fn what_goes_by_itself_never_goes_beyond_its_neighbors() {
    let mut world = World::new();
    let ball = world.called("Ball");
    let mut dice = Dice(89);
    let all: Vec<(i64, String)> = (0..8)
        .map(|at| (at * 5, dice.below(9).to_string()))
        .collect();
    let all: Vec<(i64, &str)> = all.iter().map(|(t, v)| (*t, &v[..])).collect();
    world.keys(ball, RADIUS, &all);
    for _ in 0..300 {
        let keys = world.told(ball, RADIUS);
        let is = said(&world.project, ball, RADIUS, Time::default(), None, true).unwrap();
        let channel = is.channel.unwrap();
        let key = &channel.keys[dice.below(channel.keys.len())];
        let by = (dice.below(2000) as i64 - 1000) * (SECOND / 1000);
        let add = dice.below(80) as f64 / 10.0 - 4.0;
        let args = format!(
            r#"{{"of":"{ball}","keys":[{{"field":"{RADIUS}","at":[{}]}}],"by":{by},"add":{add},"nearest":true}}"#,
            key.t.flicks()
        );
        world.run("motion.moveKeys", &args).unwrap();
        assert_eq!(world.told(ball, RADIUS).len(), keys.len());
        let at = |t: i64| {
            let t = Time::from_flicks(t);
            let is = said(&world.project, ball, RADIUS, t, None, true).unwrap();
            let x: f64 = is.its.unwrap().to().unwrap();
            (x, is.channel.unwrap())
        };
        let keys = at(0).1.keys;
        for two in keys.windows(2) {
            let [from, to] = [two[0].t.flicks(), two[1].t.flicks()];
            assert!(to - from >= SECOND / 1000);
            let ends = [&two[0], &two[1]].map(|key| key.v.clone().to::<f64>().unwrap());
            for i in 0..=10 {
                let x = at(from + (to - from) * i / 10).0;
                let [low, high] = [ends[0].min(ends[1]), ends[0].max(ends[1])];
                assert!((low..=high).contains(&x), "{x} {ends:?}");
            }
        }
    }
}
