//! What a shot shows is what its pictures show.

use std::collections::{BTreeMap, BTreeSet};

use kino_document::Field;
use kino_math::FrameRate;

use super::choose_tests::{Dice, drop, engine, open, placements};
use super::*;

/// A film of 24 frames a second with one shot of two seconds, through the camera that goes along
/// these places, one after the other.
fn film(way: &[[f64; 3]]) -> String {
    let mut lines = String::from(
        "cam = placement.drop {\"scene\":\"$set\",\"entity\":\"$a\",\"p\":[0,1,9]}\nshot = shot.add {\"film\":\"$film\",\"scene\":\"$set\",\"camera\":\"$cam\",\"length\":1411200000}\n",
    );
    for (n, p) in way.iter().enumerate() {
        let t = n as i64 * 2 * FLICKS_PER_SECOND / (way.len() as i64 - 1).max(1);
        lines += &format!("motion.setPointAt {{\"placement\":\"$cam\",\"t\":{t},\"p\":{p:?}}}\n");
    }
    lines
}

fn ask(engine: &mut Engine, shot: ShotId, n: i64) -> (Vec<PlacementId>, Option<i64>) {
    let said = pollster::block_on(engine.ask_drawn(&format!(
        r#"{{"name":"shot.seen","args":{{"shot":"{shot}","n":{n},"size":[480,270]}}}}"#
    )));
    let said = said.unwrap();
    let is = Json::read(&said, 1).unwrap();
    assert_eq!(is.get("frames"), Some(&48_i64.write()), "{said}");
    (
        placements(&said),
        is.get("next").unwrap().clone().to().unwrap(),
    )
}

fn all(engine: &mut Engine, shot: ShotId) -> (BTreeSet<PlacementId>, usize) {
    let (mut all, mut n, mut goes) = (BTreeSet::new(), 0, 0);
    loop {
        let (these, next) = ask(engine, shot, n);
        all.extend(these);
        goes += 1;
        match next {
            Some(next) => n = next,
            None => return (all, goes),
        }
    }
}

/// How many points each of them has in the frame in which it has the most.
fn truth(engine: &mut Engine, shot: ShotId) -> BTreeMap<PlacementId, usize> {
    let mut all = BTreeMap::new();
    let rate = FrameRate::new(24, 1).unwrap();
    for n in 0..48 {
        let project = engine.project.clone();
        let is = engine.kept.borrow_mut();
        let mut at = { is }
            .evaluate_shot(&project, shot, rate, n, 0.0)
            .unwrap()
            .at;
        engine.ready(&mut at, true);
        let away = engine.away.take().unwrap_or_else(|| engine.drawing());
        let scene = &mut engine.away.insert(away).scene;
        let picture = scene.numbers(
            &engine.gpu,
            [480, 270],
            &at.moment,
            &engine.meshes,
            &engine.album.borrow().on_card,
        );
        let picture = pollster::block_on(picture).unwrap();
        let mut counts = vec![0; at.numbers.len() + 1];
        for number in picture.rgba.as_chunks::<4>().0 {
            counts[u32::from_le_bytes(*number) as usize] += 1;
        }
        for (id, count) in at.numbers.iter().zip(&counts[1..]).filter(|(_, n)| **n > 0) {
            let most = all.entry(*id).or_insert(0);
            *most = (*most).max(*count);
        }
    }
    all
}

fn check(engine: &mut Engine, many: usize) {
    let shot = *engine.project.shots.keys().next().unwrap();
    let (said, _) = all(engine, shot);
    let truth = truth(engine, shot);
    let missing: Vec<_> = truth.iter().filter(|(id, _)| !said.contains(id)).collect();
    assert!(truth.len() > many, "{}", truth.len());
    assert!(said.iter().eq(truth.keys()), "missing {missing:?}");
}

fn crowd(many: usize, wide: f64) -> String {
    let mut dice = Dice(60);
    let names = ["box", "ball", "steps", "post", "roof"];
    let mut lines = drop("floor", [0.0; 3], "");
    for name in names.iter().cycle().take(many) {
        let p = [
            dice.roll(-wide, wide),
            dice.roll(0.0, 1.0),
            dice.roll(-wide, wide),
        ];
        lines += &drop(name, p, "");
    }
    lines
}

#[test]
fn all_that_is_seen_while_the_camera_goes_through_is_said() {
    let Some(mut engine) = engine() else { return };
    let way = film(&[[-8.0, 1.0, 14.0], [0.0, 2.0, 9.0], [9.0, 1.0, 12.0]]);
    open(&mut engine, &(crowd(150, 9.0) + &way));
    check(&mut engine, 60);
    // Most of it is known soon.
    let shot = *engine.project.shots.keys().next().unwrap();
    let many = truth(&mut engine, shot).len();
    let said = pollster::block_on(engine.ask_drawn(&format!(
        r#"{{"name":"shot.seen","args":{{"shot":"{shot}","every":12,"size":[480,270]}}}}"#
    )));
    let said = said.unwrap();
    assert!(said.contains("\"next\":null"), "{said}");
    assert!(placements(&said).len() * 3 > many, "{said}");
}

/// As in the big scenes that it is for: `cargo test --release -- --ignored a_crowd_of`.
#[test]
#[ignore = "it takes a minute"]
#[allow(clippy::disallowed_methods)]
fn a_crowd_of_five_thousand() {
    let Some(mut engine) = engine() else { return };
    let way = film(&[[-40.0, 2.0, 50.0], [0.0, 6.0, 30.0], [45.0, 2.0, 20.0]]);
    open(&mut engine, &(crowd(5000, 60.0) + &way));
    let shot = *engine.project.shots.keys().next().unwrap();
    let begin = std::time::Instant::now();
    let (_, goes) = all(&mut engine, shot);
    println!("{:?} in {goes} goes", begin.elapsed());
    check(&mut engine, 500);
}

/// What stands behind something is not there, and as long as nothing moves one go is enough.
#[test]
fn what_is_behind_or_beside_is_not_there() {
    let Some(mut engine) = engine() else { return };
    let lines = drop("box", [0.0, 0.4, 0.0], r#","s":[3,3,1]"#)
        + &drop("ball", [0.0, 0.4, -3.0], r#","s":[0.5,0.5,0.5]"#)
        + &drop("ball", [40.0, 0.0, 0.0], "")
        + &film(&[[0.0, 1.0, 9.0]]);
    open(&mut engine, &lines);
    let mut row: Vec<_> = engine.project.placements.values().collect();
    row.sort_by(|a, b| a.1.order.cmp(&b.1.order));
    let front = row[0].1.id;
    let shot = *engine.project.shots.keys().next().unwrap();
    let (these, goes) = all(&mut engine, shot);
    assert_eq!(these.into_iter().collect::<Vec<_>>(), [front]);
    assert!(goes <= 2, "{goes}");
    for (args, say) in [
        (format!(r#""shot":"{shot}","n":48"#), "no frame 48"),
        (format!(r#""shot":"{shot}","size":[0,4]"#), "from 1 to"),
        (
            r#""shot":"sh_00000000000000000000000001""#.into(),
            "there is no shot",
        ),
    ] {
        let asked = format!(r#"{{"name":"shot.seen","args":{{{args}}}}}"#);
        let said = pollster::block_on(engine.ask_drawn(&asked)).unwrap();
        assert!(said.contains("refused") && said.contains(say), "{said}");
    }
}
